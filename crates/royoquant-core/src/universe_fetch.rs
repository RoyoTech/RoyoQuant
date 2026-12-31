//! Descarga explícita y acotada de series faltantes del universo de una ficha.
//!
//! Reglas invariantes (docs/designs/v020.md, revisión 2):
//! * La descarga es **explícitamente habilitable** (`--fetch-missing`), nunca implícita.
//! * Es **íntegra o error**: si un solo símbolo falla, se aborta. No se evalúa con
//!   datos parciales presentados como completos.
//! * **No se mezclan** series sintéticas con series reales: un dataset base sintético
//!   se rechaza en lugar de ampliarse.
//! * **No se imputa** nada: la ventana del dataset extendido es la intersección
//!   estricta de fechas presentes en todas las series. Sin forward-fill, sin futuro.
//! * **No se modifica** el dataset original: el resultado es un `MarketDataset`
//!   nuevo en memoria. Este módulo no escribe en disco.

use crate::types::{DataProvenance, MarketDataset};
use chrono::{NaiveDate, TimeZone, Utc};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// Endpoint público de la chart API de Yahoo Finance (sin autenticación).
pub const YAHOO_CHART_ENDPOINT: &str = "https://query1.finance.yahoo.com/v8/finance/chart/";

/// Rango por defecto solicitado a Yahoo cuando la CLI no indica otro.
pub const DEFAULT_FETCH_RANGE: &str = "5y";

/// Barras mínimas que debe traer una serie descargada para ser aceptada.
pub const MIN_SERIES_BARS: usize = 30;

/// Días comunes mínimos entre el dataset base y las series descargadas.
pub const MIN_COMMON_DAYS: usize = 60;

/// Porcentaje mínimo de fechas del dataset base que debe cubrir cada serie nueva.
pub const MIN_COVERAGE_PCT: usize = 50;

#[derive(Debug, thiserror::Error)]
pub enum UniverseFetchError {
    #[error("dataset base sin fechas: no hay ventana contra la que alinear")]
    EmptyBaseDataset,
    #[error(
        "dataset base sintético ({note}): --fetch-missing se niega a mezclar series sintéticas con Yahoo real"
    )]
    SyntheticBaseDataset { note: String },
    #[error("no se pudo construir el cliente HTTP de Yahoo Finance: {0}")]
    HttpClient(String),
    #[error("fallo de red al descargar {symbol} de Yahoo Finance: {detail}")]
    Http { symbol: String, detail: String },
    #[error("respuesta inválida de Yahoo Finance para {symbol}: {detail}")]
    Parse { symbol: String, detail: String },
    #[error("serie de Yahoo insuficiente para {symbol}: {bars} barras (mínimo {min})")]
    InsufficientSeries {
        symbol: String,
        bars: usize,
        min: usize,
    },
    #[error("descarga incompleta del universo; símbolos fallidos: {0}")]
    IncompleteUniverse(String),
    #[error(
        "cobertura insuficiente de {symbol}: {present}/{base} fechas del dataset base (mínimo {min_pct}%)"
    )]
    InsufficientCoverage {
        symbol: String,
        present: usize,
        base: usize,
        min_pct: usize,
    },
    #[error("ventana común insuficiente: {common} días comunes (mínimo {min})")]
    InsufficientWindow { common: usize, min: usize },
}

/// Serie diaria de un símbolo, ya validada y ordenada por fecha.
#[derive(Debug, Clone, PartialEq)]
pub struct FetchedSeries {
    pub symbol: String,
    /// Cierre ajustado (o cierre si Yahoo no publica ajustado), estrictamente > 0.
    pub adj_close: BTreeMap<NaiveDate, f64>,
    /// Barras descartadas por valor nulo o no positivo (nunca se imputan).
    pub skipped_bars: usize,
}

impl FetchedSeries {
    pub fn first_date(&self) -> Option<NaiveDate> {
        self.adj_close.keys().next().copied()
    }

    pub fn last_date(&self) -> Option<NaiveDate> {
        self.adj_close.keys().next_back().copied()
    }
}

/// Fuente de series. Las pruebas inyectan implementaciones offline.
pub trait SeriesSource {
    fn fetch_series(&self, symbol: &str) -> Result<FetchedSeries, UniverseFetchError>;
}

/// Informe auditable de la extensión aplicada.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtensionReport {
    /// Símbolos realmente descargados (en el orden solicitado).
    pub fetched_symbols: Vec<String>,
    /// Símbolos que ya estaban en el dataset base y no se descargaron.
    pub already_present: Vec<String>,
    pub base_days: usize,
    /// Días de la intersección estricta usada para todas las series.
    pub common_days: usize,
    pub window_start: NaiveDate,
    pub window_end: NaiveDate,
    /// Barras descartadas por nulos/no positivas (no imputadas).
    pub skipped_bars: usize,
}

#[derive(Debug, Clone)]
pub struct ExtendedDataset {
    pub dataset: MarketDataset,
    pub report: ExtensionReport,
}

/// Normaliza símbolos: recorta, mayúsculas, sin vacíos ni duplicados (orden estable).
pub fn normalize_symbols(required: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in required {
        let sym = raw.trim().to_ascii_uppercase();
        if sym.is_empty() {
            continue;
        }
        if seen.insert(sym.clone()) {
            out.push(sym);
        }
    }
    out
}

/// Símbolos del universo requerido que no están en el dataset base (sin distinguir caja).
pub fn missing_symbols(dataset: &MarketDataset, required: &[String]) -> Vec<String> {
    let present: BTreeSet<String> = dataset
        .symbols
        .iter()
        .map(|s| s.trim().to_ascii_uppercase())
        .collect();
    normalize_symbols(required)
        .into_iter()
        .filter(|sym| !present.contains(sym))
        .collect()
}

fn parse_err(symbol: &str, detail: impl Into<String>) -> UniverseFetchError {
    UniverseFetchError::Parse {
        symbol: symbol.to_string(),
        detail: detail.into(),
    }
}

/// Parsea una respuesta de `v8/finance/chart` y valida su contenido.
///
/// Rechaza: errores declarados por Yahoo, `result` vacío, longitudes incoherentes,
/// timestamps no numéricos, fechas duplicadas y series demasiado cortas.
/// Descarta barras nulas o no positivas (contadas en `skipped_bars`); nunca imputa.
pub fn parse_yahoo_chart(symbol: &str, raw: &str) -> Result<FetchedSeries, UniverseFetchError> {
    let json: Value =
        serde_json::from_str(raw).map_err(|e| parse_err(symbol, format!("JSON inválido: {e}")))?;

    if let Some(err) = json.pointer("/chart/error") {
        if !err.is_null() {
            let code = err
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("desconocido");
            let desc = err
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("sin descripción");
            return Err(parse_err(
                symbol,
                format!("Yahoo devolvió error {code}: {desc}"),
            ));
        }
    }

    let result = json
        .pointer("/chart/result/0")
        .ok_or_else(|| parse_err(symbol, "falta chart/result[0]"))?;

    let timestamps = result
        .get("timestamp")
        .and_then(|v| v.as_array())
        .ok_or_else(|| parse_err(symbol, "falta timestamp[]"))?;

    let adjusted = result
        .pointer("/indicators/adjclose/0/adjclose")
        .and_then(|v| v.as_array());
    let closes = result
        .pointer("/indicators/quote/0/close")
        .and_then(|v| v.as_array());
    let values = adjusted.or(closes).ok_or_else(|| {
        parse_err(
            symbol,
            "falta indicators/adjclose[0].adjclose y indicators/quote[0].close",
        )
    })?;

    if timestamps.is_empty() {
        return Err(parse_err(symbol, "timestamp[] vacío"));
    }
    if timestamps.len() != values.len() {
        return Err(parse_err(
            symbol,
            format!(
                "longitudes incoherentes: {} timestamps vs {} valores",
                timestamps.len(),
                values.len()
            ),
        ));
    }

    let mut adj_close = BTreeMap::new();
    let mut skipped_bars = 0usize;
    for (ts, val) in timestamps.iter().zip(values.iter()) {
        let ts = ts
            .as_i64()
            .ok_or_else(|| parse_err(symbol, "timestamp no numérico"))?;
        let date = Utc
            .timestamp_opt(ts, 0)
            .single()
            .map(|dt| dt.date_naive())
            .ok_or_else(|| parse_err(symbol, format!("timestamp fuera de rango: {ts}")))?;
        let price = match val.as_f64() {
            Some(p) if p.is_finite() && p > 0.0 => p,
            _ => {
                skipped_bars += 1;
                continue;
            }
        };
        if adj_close.insert(date, price).is_some() {
            return Err(parse_err(
                symbol,
                format!("fecha duplicada en la respuesta: {date}"),
            ));
        }
    }

    if adj_close.len() < MIN_SERIES_BARS {
        return Err(UniverseFetchError::InsufficientSeries {
            symbol: symbol.to_string(),
            bars: adj_close.len(),
            min: MIN_SERIES_BARS,
        });
    }

    Ok(FetchedSeries {
        symbol: symbol.to_string(),
        adj_close,
        skipped_bars,
    })
}

/// Codifica el símbolo para la ruta de la chart API (`^`, `=` y similares).
fn encode_symbol(symbol: &str) -> String {
    symbol.replace('^', "%5E").replace('=', "%3D")
}

/// Fuente HTTP real contra Yahoo Finance (bloqueante, sólo para la CLI).
pub struct HttpYahooSource {
    client: reqwest::blocking::Client,
    range: String,
}

impl HttpYahooSource {
    pub fn new(range: impl Into<String>) -> Result<Self, UniverseFetchError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent("RoyoQuant/0.1 (Open Quantitative Research Lab; CLI --fetch-missing)")
            .build()
            .map_err(|e| UniverseFetchError::HttpClient(e.to_string()))?;
        Ok(Self {
            client,
            range: range.into(),
        })
    }

    pub fn url_for(symbol: &str, range: &str) -> String {
        format!(
            "{}{}?range={}&interval=1d&events=div,split",
            YAHOO_CHART_ENDPOINT,
            encode_symbol(symbol),
            range
        )
    }
}

impl SeriesSource for HttpYahooSource {
    fn fetch_series(&self, symbol: &str) -> Result<FetchedSeries, UniverseFetchError> {
        let url = Self::url_for(symbol, &self.range);
        let resp = self
            .client
            .get(&url)
            .send()
            .map_err(|e| UniverseFetchError::Http {
                symbol: symbol.to_string(),
                detail: e.to_string(),
            })?;
        let status = resp.status();
        if !status.is_success() {
            return Err(UniverseFetchError::Http {
                symbol: symbol.to_string(),
                detail: format!("HTTP {status}"),
            });
        }
        let body = resp.text().map_err(|e| UniverseFetchError::Http {
            symbol: symbol.to_string(),
            detail: e.to_string(),
        })?;
        parse_yahoo_chart(symbol, &body)
    }
}

/// Extiende `base` con los símbolos requeridos que falten, descargándolos de `source`.
///
/// * Dataset base sintético y símbolos faltantes → error (nunca mezcla).
/// * Cualquier símbolo que falle → error con la lista completa de fallos.
/// * Ventana resultante = intersección estricta de fechas; si es demasiado corta → error.
/// * `base` no se muta: se devuelve un dataset nuevo.
pub fn extend_with_missing_symbols<S: SeriesSource + ?Sized>(
    base: &MarketDataset,
    required: &[String],
    source: &S,
) -> Result<ExtendedDataset, UniverseFetchError> {
    if base.dates.is_empty() {
        return Err(UniverseFetchError::EmptyBaseDataset);
    }

    let missing = missing_symbols(base, required);
    let already_present: Vec<String> = normalize_symbols(required)
        .into_iter()
        .filter(|sym| !missing.contains(sym))
        .collect();

    if missing.is_empty() {
        return Ok(ExtendedDataset {
            dataset: base.clone(),
            report: ExtensionReport {
                fetched_symbols: Vec::new(),
                already_present,
                base_days: base.dates.len(),
                common_days: base.dates.len(),
                window_start: base.dates[0],
                window_end: base.dates[base.dates.len() - 1],
                skipped_bars: 0,
            },
        });
    }

    if matches!(base.provenance, DataProvenance::SyntheticReference) {
        return Err(UniverseFetchError::SyntheticBaseDataset {
            note: base.provenance_note.clone(),
        });
    }

    // Descarga íntegra: se intentan todos y se acumulan fallos.
    let mut fetched: Vec<FetchedSeries> = Vec::with_capacity(missing.len());
    let mut failures: Vec<String> = Vec::new();
    for sym in &missing {
        match source.fetch_series(sym) {
            Ok(series) => fetched.push(series),
            Err(e) => failures.push(format!("{sym} ({e})")),
        }
    }
    if !failures.is_empty() {
        return Err(UniverseFetchError::IncompleteUniverse(failures.join("; ")));
    }

    // Cobertura mínima por serie (no se acepta una serie que recorte la ventana a la mitad).
    let base_dates: BTreeSet<NaiveDate> = base.dates.iter().copied().collect();
    let max_allowed_missing = base.dates.len().saturating_mul(MIN_COVERAGE_PCT) / 100;
    for series in &fetched {
        let present = series
            .adj_close
            .keys()
            .filter(|d| base_dates.contains(d))
            .count();
        let absent = base.dates.len().saturating_sub(present);
        if absent > max_allowed_missing {
            return Err(UniverseFetchError::InsufficientCoverage {
                symbol: series.symbol.clone(),
                present,
                base: base.dates.len(),
                min_pct: MIN_COVERAGE_PCT,
            });
        }
    }

    // Intersección estricta: la fecha sólo se conserva si todas las series la tienen.
    let common_dates: Vec<NaiveDate> = base
        .dates
        .iter()
        .copied()
        .filter(|d| fetched.iter().all(|s| s.adj_close.contains_key(d)))
        .collect();

    if common_dates.len() < MIN_COMMON_DAYS {
        return Err(UniverseFetchError::InsufficientWindow {
            common: common_dates.len(),
            min: MIN_COMMON_DAYS,
        });
    }

    let keep: BTreeSet<NaiveDate> = common_dates.iter().copied().collect();
    let mut dates = Vec::with_capacity(common_dates.len());
    let mut prices = Vec::with_capacity(common_dates.len());
    let mut usd_clp = Vec::with_capacity(common_dates.len());
    let new_columns: Vec<&FetchedSeries> = fetched.iter().collect();

    for (idx, date) in base.dates.iter().enumerate() {
        if !keep.contains(date) {
            continue;
        }
        let mut row = base.prices[idx].clone();
        for series in &new_columns {
            // Garantizado por la intersección; el acceso directo evita imputar nada.
            row.push(series.adj_close[date]);
        }
        dates.push(*date);
        prices.push(row);
        usd_clp.push(base.usd_clp[idx]);
    }

    let mut symbols = base.symbols.clone();
    let mut fetched_symbols = Vec::with_capacity(fetched.len());
    for series in &fetched {
        if !symbols
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&series.symbol))
        {
            symbols.push(series.symbol.clone());
        }
        fetched_symbols.push(series.symbol.clone());
    }

    let skipped_bars: usize = fetched.iter().map(|s| s.skipped_bars).sum();
    let window_start = dates[0];
    let window_end = dates[dates.len() - 1];

    let note = format!(
        "{} + Yahoo LIVE extendido ({} símbolo(s): {}; ventana común {}..{}; {} de {} días base; {} barra(s) nula(s) descartada(s); efímero, no persistido)",
        base.provenance_note,
        fetched_symbols.len(),
        fetched_symbols.join(","),
        window_start,
        window_end,
        dates.len(),
        base.dates.len(),
        skipped_bars
    );

    let dataset = MarketDataset {
        dates,
        symbols,
        prices,
        usd_clp,
        benchmark_symbol: base.benchmark_symbol.clone(),
        benchmark_is_sp500: base.benchmark_is_sp500,
        provenance: DataProvenance::YahooFinanceLive,
        provenance_note: note,
        updated_at: Utc::now(),
    };

    Ok(ExtendedDataset {
        report: ExtensionReport {
            fetched_symbols,
            already_present,
            base_days: base.dates.len(),
            common_days: dataset.dates.len(),
            window_start,
            window_end,
            skipped_bars,
        },
        dataset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::MarketDataset;
    use std::cell::RefCell;

    fn epoch(date: NaiveDate) -> i64 {
        date.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp()
    }

    /// Construye una respuesta de Yahoo con `n` barras diarias desde 2025-01-01.
    fn yahoo_payload(n: usize, base_price: f64) -> String {
        let mut stamps = Vec::new();
        let mut closes = Vec::new();
        let mut adj = Vec::new();
        let start = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
        for i in 0..n {
            let d = start + chrono::Duration::days(i as i64);
            stamps.push(epoch(d));
            closes.push(base_price + i as f64);
            adj.push(base_price + i as f64);
        }
        let stamps_json: Vec<String> = stamps.iter().map(|v| v.to_string()).collect();
        let closes_json: Vec<String> = closes.iter().map(|v| format!("{v}")).collect();
        let adj_json: Vec<String> = adj.iter().map(|v| format!("{v}")).collect();
        format!(
            r#"{{"chart":{{"result":[{{"meta":{{"currency":"USD","symbol":"TEST"}},
                "timestamp":[{}],
                "indicators":{{"quote":[{{"close":[{}]}}],"adjclose":[{{"adjclose":[{}]}}]}}}}],"error":null}}}}"#,
            stamps_json.join(","),
            closes_json.join(","),
            adj_json.join(",")
        )
    }

    fn dataset(symbols: &[&str], days: usize, provenance: DataProvenance) -> MarketDataset {
        let start = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
        let dates: Vec<NaiveDate> = (0..days)
            .map(|i| start + chrono::Duration::days(i as i64))
            .collect();
        let prices = dates
            .iter()
            .map(|_| symbols.iter().map(|_| 100.0).collect::<Vec<f64>>())
            .collect::<Vec<_>>();
        MarketDataset {
            dates,
            symbols: symbols.iter().map(|s| s.to_string()).collect(),
            prices,
            usd_clp: vec![950.0; days],
            benchmark_symbol: symbols.first().copied().unwrap_or("SPY").to_string(),
            benchmark_is_sp500: true,
            provenance,
            provenance_note: "test-base".to_string(),
            updated_at: Utc::now(),
        }
    }

    /// Fuente falsa: responde con series sintéticas del tamaño pedido y cuenta las llamadas.
    struct FakeSource {
        days: usize,
        fail_on: Vec<String>,
        calls: RefCell<Vec<String>>,
    }

    impl FakeSource {
        fn new(days: usize) -> Self {
            Self {
                days,
                fail_on: Vec::new(),
                calls: RefCell::new(Vec::new()),
            }
        }
        fn failing(days: usize, fail_on: &[&str]) -> Self {
            Self {
                days,
                fail_on: fail_on.iter().map(|s| s.to_string()).collect(),
                calls: RefCell::new(Vec::new()),
            }
        }
        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
    }

    impl SeriesSource for FakeSource {
        fn fetch_series(&self, symbol: &str) -> Result<FetchedSeries, UniverseFetchError> {
            self.calls.borrow_mut().push(symbol.to_string());
            if self.fail_on.iter().any(|s| s == symbol) {
                return Err(UniverseFetchError::Http {
                    symbol: symbol.to_string(),
                    detail: "404 simulado".to_string(),
                });
            }
            let json = yahoo_payload(self.days, 200.0);
            parse_yahoo_chart(symbol, &json)
        }
    }

    fn universe(syms: &[&str]) -> Vec<String> {
        syms.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_adjusted_close_and_orders_by_date() {
        let series = parse_yahoo_chart("EFA", &yahoo_payload(40, 50.0)).unwrap();
        assert_eq!(series.adj_close.len(), 40);
        assert_eq!(series.skipped_bars, 0);
        assert!(series.first_date() <= series.last_date());
    }

    #[test]
    fn rejects_yahoo_declared_error() {
        let raw = r#"{"chart":{"result":null,"error":{"code":"Not Found","description":"No data found, symbol may be delisted"}}}"#;
        let err = parse_yahoo_chart("NOPE", raw).unwrap_err();
        assert!(matches!(err, UniverseFetchError::Parse { .. }));
        assert!(err.to_string().contains("Not Found"));
    }

    #[test]
    fn rejects_length_mismatch() {
        let raw = r#"{"chart":{"result":[{"timestamp":[1,2,3],"indicators":{"adjclose":[{"adjclose":[1.0,2.0]}]}}],"error":null}}"#;
        let err = parse_yahoo_chart("BAD", raw).unwrap_err();
        assert!(err.to_string().contains("longitudes incoherentes"));
    }

    #[test]
    fn rejects_duplicate_dates() {
        let stamp = Utc
            .with_ymd_and_hms(2025, 1, 2, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp();
        let raw = format!(
            r#"{{"chart":{{"result":[{{"timestamp":[{0},{0},{1}],"indicators":{{"adjclose":[{{"adjclose":[1.0,1.0,1.0]}}]}}}}],"error":null}}}}"#,
            stamp,
            stamp + 86_400
        );
        let err = parse_yahoo_chart("DUP", &raw).unwrap_err();
        assert!(err.to_string().contains("duplicada"));
    }

    #[test]
    fn rejects_series_too_short_and_non_positive_prices_are_counted_not_imputed() {
        let raw = r#"{"chart":{"result":[{"timestamp":[1735689600,1735776000],"indicators":{"adjclose":[{"adjclose":[null,-3.0]}]}}],"error":null}}"#;
        let err = parse_yahoo_chart("SHORT", raw).unwrap_err();
        assert!(matches!(
            err,
            UniverseFetchError::InsufficientSeries { bars: 0, .. }
        ));
    }

    #[test]
    fn refused_to_extend_synthetic_base() {
        let base = dataset(&["SPY"], 80, DataProvenance::SyntheticReference);
        let source = FakeSource::new(80);
        let err = extend_with_missing_symbols(&base, &universe(&["EFA"]), &source).unwrap_err();
        assert!(matches!(
            err,
            UniverseFetchError::SyntheticBaseDataset { .. }
        ));
        assert!(source.calls().is_empty(), "no se debe descargar nada");
    }

    #[test]
    fn nothing_missing_means_no_network_and_no_mutation() {
        let base = dataset(&["SPY", "EFA"], 200, DataProvenance::YahooFinanceLive);
        let source = FakeSource::new(200);
        let ext = extend_with_missing_symbols(&base, &universe(&["spy", "EFA"]), &source).unwrap();
        assert!(source.calls().is_empty());
        assert!(ext.report.fetched_symbols.is_empty());
        assert_eq!(ext.dataset.symbols, base.symbols);
        assert_eq!(ext.dataset.dates, base.dates);
        assert!(matches!(
            ext.dataset.provenance,
            DataProvenance::YahooFinanceLive
        ));
    }

    #[test]
    fn extends_full_universe_and_keeps_base_untouched() {
        let base = dataset(&["SPY", "GLD"], 200, DataProvenance::YahooFinanceCached);
        let snapshot = base.clone();
        let source = FakeSource::new(200);
        let ext =
            extend_with_missing_symbols(&base, &universe(&["SPY", "IEF", "EFA", "DBC"]), &source)
                .unwrap();

        assert_eq!(source.calls(), vec!["IEF", "EFA", "DBC"]);
        assert_eq!(ext.report.fetched_symbols, vec!["IEF", "EFA", "DBC"]);
        assert_eq!(ext.report.already_present, vec!["SPY"]);
        assert_eq!(ext.dataset.symbols, vec!["SPY", "GLD", "IEF", "EFA", "DBC"]);
        assert_eq!(ext.dataset.dates.len(), 200);
        assert_eq!(ext.dataset.prices[0].len(), 5);
        // base intacta (Clone igual) y columnas originales conservadas
        assert_eq!(base.symbols, snapshot.symbols);
        assert_eq!(base.dates, snapshot.dates);
        assert_eq!(base.prices, snapshot.prices);
        assert_eq!(base.provenance_note, snapshot.provenance_note);
        assert!(ext.dataset.provenance_note.contains("no persistido"));
        assert!(matches!(
            ext.dataset.provenance,
            DataProvenance::YahooFinanceLive
        ));
    }

    #[test]
    fn one_failed_symbol_aborts_the_whole_universe() {
        let base = dataset(&["SPY"], 200, DataProvenance::YahooFinanceLive);
        let source = FakeSource::failing(200, &["EFA"]);
        let err =
            extend_with_missing_symbols(&base, &universe(&["EFA", "DBC"]), &source).unwrap_err();
        let msg = err.to_string();
        assert!(matches!(err, UniverseFetchError::IncompleteUniverse(_)));
        assert!(msg.contains("EFA"));
        assert!(msg.contains("descarga incompleta"));
    }

    #[test]
    fn strict_intersection_drops_days_missing_in_any_series() {
        let base = dataset(&["SPY"], 200, DataProvenance::YahooFinanceLive);
        // serie que empieza 20 días tarde: se recorta la ventana, sin forward-fill
        struct LateSource;
        impl SeriesSource for LateSource {
            fn fetch_series(&self, symbol: &str) -> Result<FetchedSeries, UniverseFetchError> {
                let mut map = BTreeMap::new();
                for i in 20..200 {
                    let d = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap()
                        + chrono::Duration::days(i as i64);
                    map.insert(d, 10.0 + i as f64);
                }
                Ok(FetchedSeries {
                    symbol: symbol.to_string(),
                    adj_close: map,
                    skipped_bars: 0,
                })
            }
        }
        let ext = extend_with_missing_symbols(&base, &universe(&["EFA"]), &LateSource).unwrap();
        assert_eq!(ext.dataset.dates.len(), 180);
        assert_eq!(ext.dataset.dates[0], base.dates[20]);
        assert_eq!(ext.dataset.usd_clp.len(), 180);
        assert_eq!(ext.dataset.prices.len(), 180);
    }

    #[test]
    fn rejects_symbol_with_insufficient_coverage() {
        let base = dataset(&["SPY"], 200, DataProvenance::YahooFinanceLive);
        struct TinySource;
        impl SeriesSource for TinySource {
            fn fetch_series(&self, symbol: &str) -> Result<FetchedSeries, UniverseFetchError> {
                let mut map = BTreeMap::new();
                for i in 0..40 {
                    let d = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap()
                        + chrono::Duration::days(i as i64);
                    map.insert(d, 10.0 + i as f64);
                }
                Ok(FetchedSeries {
                    symbol: symbol.to_string(),
                    adj_close: map,
                    skipped_bars: 0,
                })
            }
        }
        let err = extend_with_missing_symbols(&base, &universe(&["EFA"]), &TinySource).unwrap_err();
        assert!(matches!(
            err,
            UniverseFetchError::InsufficientCoverage { .. }
        ));
    }

    #[test]
    fn empty_base_is_rejected() {
        let base = dataset(&["SPY"], 0, DataProvenance::YahooFinanceLive);
        let err = extend_with_missing_symbols(&base, &universe(&["EFA"]), &FakeSource::new(100))
            .unwrap_err();
        assert!(matches!(err, UniverseFetchError::EmptyBaseDataset));
    }

    #[test]
    fn normalizes_and_deduplicates_symbols() {
        assert_eq!(
            normalize_symbols(&[" efa ".into(), "EFA".into(), "".into(), "dbC".into()]),
            vec!["EFA", "DBC"]
        );
        let base = dataset(&["SPY"], 10, DataProvenance::YahooFinanceLive);
        assert_eq!(
            missing_symbols(&base, &["spy".into(), "EFA".into()]),
            vec!["EFA"]
        );
    }

    #[test]
    fn url_encodes_reserved_characters() {
        assert!(HttpYahooSource::url_for("^GSPC", "5y").contains("%5EGSPC"));
        assert!(HttpYahooSource::url_for("CLP=X", "5y").contains("CLP%3DX"));
        assert!(HttpYahooSource::url_for("SPY", "5y").starts_with(YAHOO_CHART_ENDPOINT));
    }
}
