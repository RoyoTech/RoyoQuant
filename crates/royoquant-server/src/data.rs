use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use reqwest::Client;
use royoquant_core::{AssetSeries, DataProvenance, MarketDataset, OhlcvBar, PredictionMarketItem};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;
use tracing::{info, warn};

pub fn default_universe() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("SPY", "SPDR S&P 500 ETF Trust", "Equity Index ETF"),
        ("QQQ", "Invesco QQQ Trust (Nasdaq-100)", "Equity Index ETF"),
        ("TLT", "iShares 20+ Year Treasury Bond ETF", "Long Bonds ETF"),
        ("GLD", "SPDR Gold Shares", "Commodities ETF"),
        ("VT", "Vanguard Total World Stock ETF", "Global Equity ETF"),
        ("BTC-USD", "Bitcoin USD", "Cryptocurrency"),
    ]
}

fn build_http_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("RoyoQuant/0.1 (Open Quantitative Research Lab)")
        .build()
        .unwrap_or_else(|_| Client::new())
}

/// Fetch real daily historical OHLCV bars from Yahoo Finance public chart API (no auth required).
pub async fn fetch_yahoo_series(
    client: &Client,
    symbol: &str,
    name: &str,
    asset_class: &str,
    range: &str,
) -> Result<AssetSeries, String> {
    let encoded = symbol.replace('^', "%5E").replace('=', "%3D");
    let url = format!(
        "https://query1.finance.yahoo.com/v8/finance/chart/{}?range={}&interval=1d&events=div,split",
        encoded, range
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Network error fetching {symbol}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} for {symbol}", resp.status()));
    }
    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("JSON parse error for {symbol}: {e}"))?;

    let result = json
        .pointer("/chart/result/0")
        .ok_or_else(|| format!("Missing chart/result[0] for {symbol}"))?;
    let timestamps = result
        .get("timestamp")
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("Missing timestamps for {symbol}"))?;
    let quote = result
        .pointer("/indicators/quote/0")
        .ok_or_else(|| format!("Missing indicators/quote[0] for {symbol}"))?;

    let opens = quote.get("open").and_then(|v| v.as_array());
    let highs = quote.get("high").and_then(|v| v.as_array());
    let lows = quote.get("low").and_then(|v| v.as_array());
    let closes = quote.get("close").and_then(|v| v.as_array());
    let volumes = quote.get("volume").and_then(|v| v.as_array());
    let adj_closes = result
        .pointer("/indicators/adjclose/0/adjclose")
        .and_then(|v| v.as_array());

    let mut bars = Vec::with_capacity(timestamps.len());
    for (i, ts_val) in timestamps.iter().enumerate() {
        let Some(ts) = ts_val.as_i64() else { continue };
        let Some(dt): Option<DateTime<Utc>> = Utc.timestamp_opt(ts, 0).single() else {
            continue;
        };
        let close = closes
            .and_then(|a| a.get(i))
            .and_then(|v| v.as_f64())
            .unwrap_or(f64::NAN);
        if !close.is_finite() || close <= 0.0 {
            continue;
        }
        let adj_close = adj_closes
            .and_then(|a| a.get(i))
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(close);
        let open = opens
            .and_then(|a| a.get(i))
            .and_then(|v| v.as_f64())
            .unwrap_or(close);
        let high = highs
            .and_then(|a| a.get(i))
            .and_then(|v| v.as_f64())
            .unwrap_or(close);
        let low = lows
            .and_then(|a| a.get(i))
            .and_then(|v| v.as_f64())
            .unwrap_or(close);
        let volume = volumes
            .and_then(|a| a.get(i))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);

        bars.push(OhlcvBar {
            date: dt.date_naive(),
            open,
            high,
            low,
            close,
            adj_close,
            volume,
        });
    }

    if bars.len() < 30 {
        return Err(format!("Insufficient bars ({}) for {symbol}", bars.len()));
    }

    Ok(AssetSeries {
        symbol: symbol.to_string(),
        name: name.to_string(),
        asset_class: asset_class.to_string(),
        currency: "USD".to_string(),
        provenance: DataProvenance::YahooFinanceLive,
        fetched_at: Utc::now(),
        bars,
    })
}

/// Align multiple asset series + USD/CLP FX onto a common trading date grid (forward-filled only, zero lookahead).
pub fn align_dataset(
    series_list: &[AssetSeries],
    fx_series: Option<&AssetSeries>,
    benchmark_symbol: &str,
    benchmark_is_sp500: bool,
    provenance: DataProvenance,
    provenance_note: String,
) -> Result<MarketDataset, String> {
    if series_list.is_empty() {
        return Err("No asset series available".to_string());
    }

    let symbols: Vec<String> = series_list.iter().map(|s| s.symbol.clone()).collect();
    let mut maps: Vec<BTreeMap<NaiveDate, f64>> = Vec::with_capacity(series_list.len());
    for s in series_list {
        let mut m = BTreeMap::new();
        for b in &s.bars {
            m.insert(b.date, b.adj_close);
        }
        maps.push(m);
    }

    // Use benchmark trading calendar (or first symbol)
    let bench_idx = symbols
        .iter()
        .position(|s| s.eq_ignore_ascii_case(benchmark_symbol))
        .unwrap_or(0);
    let calendar: Vec<NaiveDate> = maps[bench_idx].keys().copied().collect();

    let fx_map: BTreeMap<NaiveDate, f64> = fx_series
        .map(|f| f.bars.iter().map(|b| (b.date, b.close)).collect())
        .unwrap_or_default();

    let mut dates = Vec::new();
    let mut prices = Vec::new();
    let mut usd_clp = Vec::new();

    let mut last_prices = vec![0.0; series_list.len()];
    let mut last_fx = 940.0;

    for d in calendar {
        let mut ready = true;
        let mut row = Vec::with_capacity(series_list.len());
        for j in 0..series_list.len() {
            if let Some(&p) = maps[j].get(&d) {
                last_prices[j] = p;
            }
            if last_prices[j] <= 0.0 {
                ready = false;
            }
            row.push(last_prices[j]);
        }
        if let Some(&fx) = fx_map.get(&d) {
            if fx > 100.0 && fx < 5000.0 {
                last_fx = fx;
            }
        }
        if ready {
            dates.push(d);
            prices.push(row);
            usd_clp.push(last_fx);
        }
    }

    if dates.len() < 40 {
        return Err(format!("Insufficient aligned dates ({})", dates.len()));
    }

    Ok(MarketDataset {
        dates,
        symbols,
        prices,
        usd_clp,
        benchmark_symbol: benchmark_symbol.to_string(),
        benchmark_is_sp500,
        provenance,
        provenance_note,
        updated_at: Utc::now(),
    })
}

/// Fetch live public universe + USD/CLP FX from Yahoo Finance.
/// Falls back transparently to explicitly tagged synthetic reference data only if offline.
pub async fn load_live_or_reference_dataset(range: &str, allow_live: bool) -> (MarketDataset, Vec<AssetSeries>) {
    if allow_live {
        let client = build_http_client();
        let universe = default_universe();
        let mut fetched = Vec::new();
        for (sym, name, cls) in &universe {
            match fetch_yahoo_series(&client, sym, name, cls, range).await {
                Ok(s) => {
                    info!("Fetched {} ({} bars) from Yahoo Finance", sym, s.bars.len());
                    fetched.push(s);
                }
                Err(e) => warn!("Live fetch skipped for {}: {}", sym, e),
            }
        }
        let fx = fetch_yahoo_series(&client, "CLP=X", "USD/CLP Exchange Rate", "FX", range)
            .await
            .ok();

        if fetched.len() >= 4 {
            let has_spy = fetched.iter().any(|s| s.symbol.eq_ignore_ascii_case("SPY"));
            let bench = if has_spy { "SPY" } else { &fetched[0].symbol };
            let note = format!(
                "Yahoo Finance LIVE public daily adjusted close ({} assets, FX={}, benchmark={}{})",
                fetched.len(),
                if fx.is_some() { "CLP=X live" } else { "940 CLP fallback" },
                bench,
                if has_spy { " [S&P 500]" } else { " [FALLBACK - NOT S&P 500]" }
            );
            if let Ok(ds) = align_dataset(
                &fetched,
                fx.as_ref(),
                bench,
                has_spy,
                DataProvenance::YahooFinanceLive,
                note,
            ) {
                return (ds, fetched);
            }
        }
    }

    let ref_series = generate_reference_series();
    let ds = align_dataset(
        &ref_series,
        None,
        "SPY",
        false,
        DataProvenance::SyntheticReference,
        "OFFLINE SYNTHETIC REFERENCE DATA (Yahoo Finance unavailable or disabled; do NOT treat as live market returns)".to_string(),
    )
    .expect("reference dataset must align");
    (ds, ref_series)
}

/// Deterministic synthetic reference dataset used ONLY when offline mode is active.
pub fn generate_reference_series() -> Vec<AssetSeries> {
    let specs: Vec<(&str, &str, &str, f64, f64, f64, u64)> = vec![
        ("SPY", "SPDR S&P 500 ETF Trust", "Equity Index ETF", 450.0, 0.00045, 0.010, 101),
        ("QQQ", "Invesco QQQ Trust (Nasdaq-100)", "Equity Index ETF", 380.0, 0.00058, 0.014, 202),
        ("TLT", "iShares 20+ Year Treasury Bond ETF", "Long Bonds ETF", 98.0, 0.00008, 0.009, 303),
        ("GLD", "SPDR Gold Shares", "Commodities ETF", 185.0, 0.00038, 0.0085, 404),
        ("VT", "Vanguard Total World Stock ETF", "Global Equity ETF", 102.0, 0.00036, 0.0095, 505),
        ("BTC-USD", "Bitcoin USD", "Cryptocurrency", 42000.0, 0.00080, 0.031, 606),
    ];

    let start = NaiveDate::from_ymd_opt(2024, 1, 2).unwrap();
    let mut dates = Vec::new();
    let mut d = start;
    while dates.len() < 504 {
        let wd = d.weekday().num_days_from_monday();
        if wd < 5 {
            dates.push(d);
        }
        d = d.succ_opt().unwrap();
    }

    specs
        .into_iter()
        .map(|(sym, name, cls, start_p, drift, vol, seed0)| {
            let mut seed = seed0.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut next_u = || -> f64 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((seed >> 33) as f64) / ((1u64 << 31) as f64)
            };
            let mut price = start_p;
            let mut bars = Vec::with_capacity(dates.len());
            for &dt in &dates {
                let z = (next_u() + next_u() + next_u() + next_u() - 2.0) * 1.732;
                let r = drift + z * vol;
                let open = price;
                price = (price * (1.0 + r)).max(1.0);
                bars.push(OhlcvBar {
                    date: dt,
                    open,
                    high: open.max(price) * 1.004,
                    low: open.min(price) * 0.996,
                    close: price,
                    adj_close: price,
                    volume: 1_000_000.0,
                });
            }
            AssetSeries {
                symbol: sym.to_string(),
                name: name.to_string(),
                asset_class: cls.to_string(),
                currency: "USD".to_string(),
                provenance: DataProvenance::SyntheticReference,
                fetched_at: Utc::now(),
                bars,
            }
        })
        .collect()
}

/// Fetch live read-only prediction market probabilities from Polymarket Gamma API (no auth).
pub async fn fetch_polymarket_markets(limit: usize) -> Result<Vec<PredictionMarketItem>, String> {
    let client = build_http_client();
    let url = format!(
        "https://gamma-api.polymarket.com/markets?active=true&closed=false&limit={}&order=volume24hr&ascending=false",
        limit.min(30)
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Polymarket network error: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Polymarket HTTP {}", resp.status()));
    }
    let arr: Vec<Value> = resp
        .json()
        .await
        .map_err(|e| format!("Polymarket JSON error: {e}"))?;

    let mut out = Vec::new();
    for item in arr {
        let question = item
            .get("question")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if question.is_empty() {
            continue;
        }
        let id = item
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let slug = item
            .get("slug")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        // `outcomePrices` is typically a JSON-encoded array string like "[\"0.63\", \"0.37\"]"
        let yes_prob = item
            .get("outcomePrices")
            .and_then(|v| v.as_str())
            .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
            .and_then(|prices| prices.first().cloned())
            .and_then(|p| p.parse::<f64>().ok())
            .filter(|p| *p >= 0.0 && *p <= 1.0);

        let volume_usd = item
            .get("volumeNum")
            .and_then(|v| v.as_f64())
            .or_else(|| item.get("volume").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()))
            .unwrap_or(0.0);
        let liquidity_usd = item
            .get("liquidityNum")
            .and_then(|v| v.as_f64())
            .or_else(|| item.get("liquidity").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()))
            .unwrap_or(0.0);
        let end_date = item.get("endDate").and_then(|v| v.as_str()).map(|s| s.to_string());

        out.push(PredictionMarketItem {
            id,
            question,
            yes_probability: yes_prob,
            volume_usd,
            liquidity_usd,
            end_date,
            source: "Polymarket Gamma API (read-only)".to_string(),
            url: if slug.is_empty() {
                "https://polymarket.com".to_string()
            } else {
                format!("https://polymarket.com/event/{slug}")
            },
        });
    }
    Ok(out)
}

pub fn latest_prices_map(dataset: &MarketDataset) -> HashMap<String, f64> {
    let mut map = HashMap::new();
    if let Some(last) = dataset.prices.last() {
        for (sym, &p) in dataset.symbols.iter().zip(last.iter()) {
            map.insert(sym.clone(), p);
        }
    }
    map
}

use chrono::Datelike;
