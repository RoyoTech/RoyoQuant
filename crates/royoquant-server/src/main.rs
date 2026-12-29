mod data;
mod state;

use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use data::{fetch_polymarket_markets, load_live_or_reference_dataset};
use royoquant_core::{
    run_autonomous_discovery, run_counterfactual_suite, run_crypto_breakout_lab,
    run_market_making_sim, run_research_cycle, BacktestConfig, CryptoLabConfig, LedgerEventType,
    ManualFill, MmSimConfig, RecommendationStatus, RiskLimits,
};
use serde::Deserialize;
use serde_json::json;
use state::{build_recommendations, AppState};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tracing::info;
use uuid::Uuid;

type SharedState = Arc<AppState>;

async fn health(State(st): State<SharedState>) -> impl IntoResponse {
    let g = st.inner.read().await;
    let verification = g.ledger.verify_chain();
    Json(json!({
        "service": "RoyoQuant",
        "version": "0.1.0",
        "motto": "Investigar, aprender y demostrar.",
        "mode": "simulation_and_manual_xtb",
        "live_trading_enabled": false,
        "ledger_valid": verification.valid,
        "ledger_entries": verification.total_entries,
        "provenance": g.dataset.provenance_note,
        "updated_at": g.dataset.updated_at,
    }))
}

async fn get_overview(State(st): State<SharedState>) -> impl IntoResponse {
    let g = st.inner.read().await;
    let verification = g.ledger.verify_chain();
    let latest_prices: Vec<_> = g
        .dataset
        .symbols
        .iter()
        .enumerate()
        .map(|(i, sym)| {
            let p = g.dataset.prices.last().and_then(|r| r.get(i)).copied().unwrap_or(0.0);
            let prev = g
                .dataset
                .prices
                .get(g.dataset.prices.len().saturating_sub(2))
                .and_then(|r| r.get(i))
                .copied()
                .unwrap_or(p);
            let chg = if prev > 1e-9 { (p - prev) / prev } else { 0.0 };
            json!({ "symbol": sym, "price_usd": p, "daily_change": chg })
        })
        .collect();

    Json(json!({
        "portfolio": g.portfolio,
        "dataset_meta": {
            "symbols": g.dataset.symbols,
            "benchmark_symbol": g.dataset.benchmark_symbol,
            "num_days": g.dataset.dates.len(),
            "start_date": g.dataset.dates.first(),
            "end_date": g.dataset.dates.last(),
            "start_usd_clp": g.dataset.usd_clp.first(),
            "end_usd_clp": g.dataset.usd_clp.last(),
            "provenance_note": g.dataset.provenance_note,
            "updated_at": g.dataset.updated_at,
        },
        "latest_prices": latest_prices,
        "suite": g.suite,
        "experiments_count": g.experiments.len(),
        "recommendations_pending": g.recommendations.iter().filter(|r| matches!(r.status, RecommendationStatus::Pending)).count(),
        "manual_fills_count": g.manual_fills.len(),
        "risk_limits": g.risk_firewall.limits,
        "ledger_verification": verification,
        "operating_cost_usd_month": g.operating_cost_usd_month,
    }))
}

async fn get_experiments(State(st): State<SharedState>) -> impl IntoResponse {
    let g = st.inner.read().await;
    Json(json!({
        "experiments": g.experiments,
        "pbo_across_strategies": g.suite.pbo_across_strategies,
        "honest_summary": g.suite.honest_summary,
    }))
}

async fn get_recommendations(State(st): State<SharedState>) -> impl IntoResponse {
    let g = st.inner.read().await;
    Json(json!({
        "recommendations": g.recommendations,
        "manual_fills": g.manual_fills,
    }))
}

async fn get_ledger(State(st): State<SharedState>) -> impl IntoResponse {
    let g = st.inner.read().await;
    let verification = g.ledger.verify_chain();
    Json(json!({
        "verification": verification,
        "entries": g.ledger.entries.iter().rev().take(100).cloned().collect::<Vec<_>>(),
    }))
}

#[derive(Deserialize)]
struct UpdatePortfolioReq {
    name: Option<String>,
    initial_capital_usd: f64,
    fee_model: Option<String>,
    initial_weights: Option<Vec<f64>>,
}

async fn update_portfolio(
    State(st): State<SharedState>,
    Json(req): Json<UpdatePortfolioReq>,
) -> impl IntoResponse {
    if !req.initial_capital_usd.is_finite() || req.initial_capital_usd < 100.0 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "initial_capital_usd must be >= 100"})),
        );
    }
    let mut g = st.inner.write().await;
    if let Some(name) = req.name {
        if !name.trim().is_empty() {
            g.portfolio.name = name.trim().to_string();
        }
    }
    g.portfolio.initial_capital_usd = req.initial_capital_usd;
    if let Some(fm) = req.fee_model {
        g.portfolio.fee_model = fm;
    }
    if let Some(w) = req.initial_weights {
        if w.len() == g.dataset.symbols.len() {
            let sum: f64 = w.iter().map(|x| x.max(0.0)).sum();
            if sum > 1e-6 {
                g.portfolio.initial_weights = w.into_iter().map(|x| x.max(0.0) / sum).collect();
            }
        }
    }

    let bt_cfg = BacktestConfig {
        initial_capital_usd: g.portfolio.initial_capital_usd,
        initial_weights: g.portfolio.initial_weights.clone(),
        fee_model_id: g.portfolio.fee_model.clone(),
        is_fx_conversion: g.portfolio.fee_model == "xtb_chile",
        oos_fraction: 0.30,
    };
    g.suite = run_counterfactual_suite(&g.dataset, &bt_cfg);
    g.recommendations = build_recommendations(&g.portfolio, &g.dataset, &g.suite, &g.risk_firewall);
    let summary = format!("Updated portfolio '{}' (${:.2})", g.portfolio.name, g.portfolio.initial_capital_usd);
    let payload = json!({
        "capital_usd": g.portfolio.initial_capital_usd,
        "fee_model": g.portfolio.fee_model,
        "weights": g.portfolio.initial_weights,
    });
    g.ledger.append(LedgerEventType::PortfolioCreated, summary, payload);
    if let Err(e) = st.save(&g).await {
        tracing::error!("Persistence failure on update_portfolio: {e}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("Persistence failed: {e}") })),
        );
    }
    (StatusCode::OK, Json(json!({ "ok": true, "portfolio": g.portfolio, "suite": g.suite })))
}

async fn run_research_endpoint(State(st): State<SharedState>) -> impl IntoResponse {
    let mut g = st.inner.write().await;
    let bt_cfg = BacktestConfig {
        initial_capital_usd: g.portfolio.initial_capital_usd,
        initial_weights: g.portfolio.initial_weights.clone(),
        fee_model_id: g.portfolio.fee_model.clone(),
        is_fx_conversion: g.portfolio.fee_model == "xtb_chile",
        oos_fraction: 0.30,
    };
    g.suite = run_counterfactual_suite(&g.dataset, &bt_cfg);
    let new_exps = run_research_cycle(&g.suite);
    for exp in &new_exps {
        g.ledger.append(
            LedgerEventType::ExperimentRecorded,
            format!("Research cycle: {} -> {:?}", exp.strategy_id, exp.verdict),
            json!({
                "id": exp.id,
                "strategy_id": exp.strategy_id,
                "oos_sharpe": exp.oos_sharpe,
                "dsr": exp.dsr,
                "pbo": exp.pbo,
                "verdict": exp.verdict,
            }),
        );
    }
    g.experiments.extend(new_exps.clone());
    g.recommendations = build_recommendations(&g.portfolio, &g.dataset, &g.suite, &g.risk_firewall);
    if let Err(e) = st.save(&g).await {
        tracing::error!("Persistence failure on run_research_endpoint: {e}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("Persistence failed: {e}") })),
        );
    }
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "new_experiments": new_exps.len(),
            "honest_summary": g.suite.honest_summary,
            "pbo_across_strategies": g.suite.pbo_across_strategies,
        })),
    )
}

async fn run_discovery_endpoint(State(st): State<SharedState>) -> impl IntoResponse {
    let mut g = st.inner.write().await;
    let bt_cfg = BacktestConfig {
        initial_capital_usd: g.portfolio.initial_capital_usd,
        initial_weights: g.portfolio.initial_weights.clone(),
        fee_model_id: g.portfolio.fee_model.clone(),
        is_fx_conversion: g.portfolio.fee_model == "xtb_chile",
        oos_fraction: 0.30,
    };
    let prior_trials = g.suite.num_trials + g.experiments.len();
    let report = run_autonomous_discovery(&g.dataset, &bt_cfg, prior_trials);
    for c in &report.candidates {
        g.ledger.append(
            LedgerEventType::ExperimentRecorded,
            format!(
                "Discovery [{}]: {} -> {:?} (refuted={})",
                c.candidate_id, c.candidate_name, c.verdict, c.refuted
            ),
            json!({
                "id": c.id,
                "candidate_id": c.candidate_id,
                "oos_sharpe": c.oos_sharpe,
                "dsr": c.dsr,
                "pbo": c.pbo,
                "stress_2x_fee_return": c.stress_2x_fee_return,
                "refuted": c.refuted,
                "failed_checks": c.refutation_checks_failed,
                "verdict": c.verdict,
            }),
        );
    }
    if let Err(e) = st.save(&g).await {
        tracing::error!("Persistence failure after discovery cycle: {e}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("Persistence failed: {e}") })),
        );
    }
    (StatusCode::OK, Json(json!(report)))
}

async fn refresh_data_endpoint(State(st): State<SharedState>) -> impl IntoResponse {
    let (dataset, series) = load_live_or_reference_dataset("2y", st.allow_live_data).await;
    let mut g = st.inner.write().await;
    g.dataset = dataset;
    g.asset_series = series;
    if g.portfolio.initial_weights.len() != g.dataset.symbols.len() {
        let n = g.dataset.symbols.len().max(1);
        g.portfolio.symbols = g.dataset.symbols.clone();
        g.portfolio.initial_weights = vec![1.0 / n as f64; n];
    }
    let bt_cfg = BacktestConfig {
        initial_capital_usd: g.portfolio.initial_capital_usd,
        initial_weights: g.portfolio.initial_weights.clone(),
        fee_model_id: g.portfolio.fee_model.clone(),
        is_fx_conversion: g.portfolio.fee_model == "xtb_chile",
        oos_fraction: 0.30,
    };
    g.suite = run_counterfactual_suite(&g.dataset, &bt_cfg);
    g.recommendations = build_recommendations(&g.portfolio, &g.dataset, &g.suite, &g.risk_firewall);
    let summary = format!("Refreshed market dataset: {}", g.dataset.provenance_note);
    let payload = json!({
        "symbols": g.dataset.symbols,
        "num_days": g.dataset.dates.len(),
        "provenance": g.dataset.provenance_note,
    });
    g.ledger.append(LedgerEventType::DataRefreshed, summary, payload);
    if let Err(e) = st.save(&g).await {
        tracing::error!("Persistence failure on refresh_data_endpoint: {e}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("Persistence failed: {e}") })),
        );
    }
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "provenance": g.dataset.provenance,
            "provenance_note": g.dataset.provenance_note,
            "benchmark_is_sp500": g.dataset.benchmark_is_sp500,
            "symbols": g.dataset.symbols,
            "num_days": g.dataset.dates.len(),
        })),
    )
}

#[derive(Deserialize)]
struct DecideReq {
    status: String,
    owner_note: Option<String>,
}

async fn decide_recommendation(
    State(st): State<SharedState>,
    AxumPath(id): AxumPath<Uuid>,
    Json(req): Json<DecideReq>,
) -> impl IntoResponse {
    let mut g = st.inner.write().await;
    let new_status = match req.status.to_lowercase().as_str() {
        "accepted" | "accept" => RecommendationStatus::Accepted,
        "rejected" | "reject" => RecommendationStatus::Rejected,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": "status must be 'accepted' or 'rejected'"})),
            )
        }
    };

    let Some(rec) = g.recommendations.iter_mut().find(|r| r.id == id) else {
        return (StatusCode::NOT_FOUND, Json(json!({"error": "recommendation not found"})));
    };
    rec.status = new_status.clone();
    rec.decided_at = Some(Utc::now());
    rec.owner_note = req.owner_note.clone();
    let sname = rec.strategy_name.clone();
    let rec_clone = rec.clone();

    g.ledger.append(
        LedgerEventType::RecommendationDecided,
        format!("Owner marked '{}' recommendation as {:?}", sname, new_status),
        json!({
            "recommendation_id": id,
            "status": new_status,
            "owner_note": req.owner_note,
        }),
    );
    if let Err(e) = st.save(&g).await {
        tracing::error!("Persistence failure on decide_recommendation: {e}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("Persistence failed: {e}") })),
        );
    }
    (StatusCode::OK, Json(json!({ "ok": true, "recommendation": rec_clone })))
}

#[derive(Deserialize)]
struct ManualFillReq {
    broker: Option<String>,
    symbol: String,
    side: String,
    shares: f64,
    price_usd: f64,
    fee_usd: Option<f64>,
    note: Option<String>,
}

async fn record_manual_fill(
    State(st): State<SharedState>,
    Json(req): Json<ManualFillReq>,
) -> impl IntoResponse {
    if req.shares <= 0.0 || req.price_usd <= 0.0 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "shares and price_usd must be > 0"})),
        );
    }
    let mut g = st.inner.write().await;
    let fx = g.dataset.usd_clp.last().copied().unwrap_or(950.0);
    let fill = ManualFill {
        id: Uuid::new_v4(),
        executed_at: Utc::now(),
        broker: req.broker.unwrap_or_else(|| "XTB Chile".to_string()),
        symbol: req.symbol.trim().to_uppercase(),
        side: req.side.trim().to_uppercase(),
        shares: req.shares,
        price_usd: req.price_usd,
        fee_usd: req.fee_usd.unwrap_or(0.0),
        fx_rate_clp: fx,
        note: req.note.unwrap_or_default(),
    };
    g.ledger.append(
        LedgerEventType::ManualFillRecorded,
        format!(
            "Manual {} fill: {} {} @ ${:.2} ({})",
            fill.broker, fill.side, fill.symbol, fill.price_usd, fill.shares
        ),
        json!(fill),
    );
    g.manual_fills.push(fill.clone());
    if let Err(e) = st.save(&g).await {
        tracing::error!("Persistence failure on record_manual_fill: {e}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("Persistence failed: {e}") })),
        );
    }
    (StatusCode::OK, Json(json!({ "ok": true, "fill": fill })))
}

async fn update_risk_limits(
    State(st): State<SharedState>,
    Json(mut limits): Json<RiskLimits>,
) -> impl IntoResponse {
    // Hard safety invariant: v0.1 never enables live trading through the HTTP API.
    limits.live_trading_enabled = false;
    limits.max_single_position_weight = limits.max_single_position_weight.clamp(0.10, 1.0);
    limits.max_drawdown_breaker = limits.max_drawdown_breaker.clamp(-0.60, -0.05);
    limits.max_leverage = limits.max_leverage.clamp(1.0, 1.0);

    let mut g = st.inner.write().await;
    g.risk_firewall.limits = limits.clone();
    g.ledger.append(
        LedgerEventType::RiskLimitUpdated,
        format!(
            "Risk limits updated (kill_switch={}, max_pos={:.0}%, mdd_breaker={:.0}%)",
            limits.kill_switch_active,
            limits.max_single_position_weight * 100.0,
            limits.max_drawdown_breaker * 100.0
        ),
        json!(limits),
    );
    if let Err(e) = st.save(&g).await {
        tracing::error!("Persistence failure on update_risk_limits: {e}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("Persistence failed: {e}") })),
        );
    }
    (StatusCode::OK, Json(json!({ "ok": true, "limits": limits })))
}

async fn get_polymarket() -> impl IntoResponse {
    match fetch_polymarket_markets(12).await {
        Ok(markets) => Json(json!({
            "live": true,
            "source": "Polymarket Gamma API (read-only)",
            "markets": markets,
        })),
        Err(e) => Json(json!({
            "live": false,
            "error": e,
            "source": "Polymarket Gamma API (unavailable)",
            "markets": [],
        })),
    }
}

async fn get_crypto_lab() -> impl IntoResponse {
    let report = run_crypto_breakout_lab(&CryptoLabConfig::default());
    Json(report)
}

async fn get_mm_sim() -> impl IntoResponse {
    let report = run_market_making_sim(&MmSimConfig::default());
    Json(report)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "royoquant_server=info,tower_http=warn".into()),
        )
        .init();

    let bind: SocketAddr = std::env::var("ROYOQUANT_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8787".to_string())
        .parse()
        .expect("Invalid ROYOQUANT_BIND");
    let data_dir = PathBuf::from(
        std::env::var("ROYOQUANT_DATA_DIR").unwrap_or_else(|_| "./data".to_string()),
    );
    let web_dir = PathBuf::from(
        std::env::var("ROYOQUANT_WEB_DIR").unwrap_or_else(|_| "./web/dist".to_string()),
    );
    let allow_live = std::env::var("ROYOQUANT_LIVE_DATA")
        .map(|v| v != "false" && v != "0")
        .unwrap_or(true);

    info!("Initializing RoyoQuant (data_dir={}, live_data={})...", data_dir.display(), allow_live);
    let state = Arc::new(AppState::load_or_init(data_dir, allow_live).await);

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let spa_index = web_dir.join("index.html");
    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/overview", get(get_overview))
        .route("/api/experiments", get(get_experiments))
        .route("/api/recommendations", get(get_recommendations))
        .route("/api/recommendations/:id/decide", post(decide_recommendation))
        .route("/api/manual-fills", post(record_manual_fill))
        .route("/api/portfolio", post(update_portfolio))
        .route("/api/research/run", post(run_research_endpoint))
        .route("/api/research/discover", post(run_discovery_endpoint))
        .route("/api/data/refresh", post(refresh_data_endpoint))
        .route("/api/risk-limits", post(update_risk_limits))
        .route("/api/ledger", get(get_ledger))
        .route("/api/polymarket", get(get_polymarket))
        .route("/api/labs/crypto-breakout", get(get_crypto_lab))
        .route("/api/labs/market-making", get(get_mm_sim))
        .with_state(state)
        .layer(cors)
        .fallback_service(ServeDir::new(&web_dir).fallback(ServeFile::new(spa_index)));

    info!("RoyoQuant listening on http://{}", bind);
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .expect("Failed to bind TCP listener");
    axum::serve(listener, app).await.expect("Server error");
}
