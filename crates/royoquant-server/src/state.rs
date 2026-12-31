use crate::data::{latest_prices_map, load_live_or_reference_dataset};
use chrono::Utc;
use royoquant_core::{
    costs::fee_model_by_id, run_counterfactual_suite, run_research_cycle, AssetSeries, AuditLedger,
    BacktestConfig, CounterfactualSuite, LedgerEventType, ManualFill, MarketDataset,
    PortfolioConfig, Recommendation, RecommendationStatus, ReplaySession, ResearchExperimentRecord,
    RiskFirewall, TradeLeg,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::sync::RwLock;
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedState {
    pub portfolio: PortfolioConfig,
    pub dataset: MarketDataset,
    pub asset_series: Vec<AssetSeries>,
    pub suite: CounterfactualSuite,
    pub experiments: Vec<ResearchExperimentRecord>,
    pub recommendations: Vec<Recommendation>,
    pub manual_fills: Vec<ManualFill>,
    pub risk_firewall: RiskFirewall,
    pub ledger: AuditLedger,
    pub operating_cost_usd_month: f64,
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub repo_root: PathBuf,
    pub allow_live_data: bool,
    pub inner: RwLock<PersistedState>,
    pub replay_sessions: RwLock<HashMap<Uuid, ReplaySession>>,
}

impl AppState {
    pub fn state_file(&self) -> PathBuf {
        self.data_dir.join("royoquant_state.json")
    }

    pub fn ledger_jsonl_file(&self) -> PathBuf {
        self.data_dir.join("audit_ledger.jsonl")
    }

    pub async fn save(&self, guard: &PersistedState) -> Result<(), String> {
        tokio::fs::create_dir_all(&self.data_dir)
            .await
            .map_err(|e| format!("Failed creating data dir: {e}"))?;

        let tmp = self.data_dir.join("royoquant_state.json.tmp");
        let content = serde_json::to_string_pretty(guard)
            .map_err(|e| format!("Serialize state failed: {e}"))?;
        tokio::fs::write(&tmp, content)
            .await
            .map_err(|e| format!("Write tmp state failed: {e}"))?;
        tokio::fs::rename(&tmp, self.state_file())
            .await
            .map_err(|e| format!("Atomic rename state failed: {e}"))?;

        // Write human-auditable JSONL ledger snapshot
        let mut lines = String::new();
        for e in &guard.ledger.entries {
            if let Ok(line) = serde_json::to_string(e) {
                lines.push_str(&line);
                lines.push('\n');
            }
        }
        tokio::fs::write(self.ledger_jsonl_file(), lines)
            .await
            .map_err(|e| format!("Write ledger jsonl failed: {e}"))?;
        Ok(())
    }

    pub async fn load_or_init(data_dir: PathBuf, allow_live_data: bool) -> Self {
        let repo_root = std::env::var("ROYOQUANT_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let state_path = data_dir.join("royoquant_state.json");
        if Path::new(&state_path).exists() {
            if let Ok(raw) = tokio::fs::read_to_string(&state_path).await {
                if let Ok(parsed) = serde_json::from_str::<PersistedState>(&raw) {
                    info!("Loaded persisted RoyoQuant state from {}", state_path.display());
                    return Self {
                        data_dir,
                        repo_root,
                        allow_live_data,
                        inner: RwLock::new(parsed),
                        replay_sessions: RwLock::new(HashMap::new()),
                    };
                } else {
                    warn!("Persisted state corrupted or outdated schema; reinitializing.");
                }
            }
        }

        let (dataset, asset_series) = load_live_or_reference_dataset("2y", allow_live_data).await;
        let n = dataset.symbols.len();
        let initial_weights = vec![1.0 / n.max(1) as f64; n];

        let portfolio = PortfolioConfig {
            id: Uuid::new_v4(),
            name: "RoyoQuant Lab Core (XTB Chile)".to_string(),
            initial_capital_usd: 10_000.0,
            base_currency: "USD".to_string(),
            symbols: dataset.symbols.clone(),
            initial_weights: initial_weights.clone(),
            fee_model: "xtb_chile".to_string(),
            created_at: Utc::now(),
        };

        let bt_cfg = BacktestConfig {
            initial_capital_usd: portfolio.initial_capital_usd,
            initial_weights: portfolio.initial_weights.clone(),
            fee_model_id: portfolio.fee_model.clone(),
            is_fx_conversion: true,
            oos_fraction: 0.30,
            execution_lag: 1,
        };
        let suite = run_counterfactual_suite(&dataset, &bt_cfg);
        let experiments = run_research_cycle(&suite);
        let risk_firewall = RiskFirewall::default();
        let recommendations = build_recommendations(&portfolio, &dataset, &suite, &risk_firewall);

        let mut ledger = AuditLedger::default();
        ledger.append(
            LedgerEventType::SystemBoot,
            "RoyoQuant autonomous research lab initialized",
            json!({
                "version": "0.1.0",
                "mode": "simulation_and_manual_xtb",
                "provenance": dataset.provenance_note,
                "assets": dataset.symbols,
            }),
        );
        ledger.append(
            LedgerEventType::PortfolioCreated,
            format!("Created virtual portfolio '{}'", portfolio.name),
            json!({
                "portfolio_id": portfolio.id,
                "initial_capital_usd": portfolio.initial_capital_usd,
                "fee_model": portfolio.fee_model,
            }),
        );
        for exp in &experiments {
            ledger.append(
                LedgerEventType::ExperimentRecorded,
                format!("Experiment {} -> {:?}", exp.strategy_id, exp.verdict),
                json!({
                    "strategy_id": exp.strategy_id,
                    "oos_sharpe": exp.oos_sharpe,
                    "dsr": exp.dsr,
                    "pbo": exp.pbo,
                    "verdict": exp.verdict,
                }),
            );
        }
        for rec in &recommendations {
            ledger.append(
                LedgerEventType::RecommendationIssued,
                format!("Recommendation from {} ({} legs)", rec.strategy_name, rec.legs.len()),
                json!({
                    "recommendation_id": rec.id,
                    "strategy_id": rec.strategy_id,
                    "risk_approved": rec.risk_approved,
                    "estimated_fee_usd": rec.total_estimated_fee_usd,
                }),
            );
        }

        let persisted = PersistedState {
            portfolio,
            dataset,
            asset_series,
            suite,
            experiments,
            recommendations,
            manual_fills: vec![],
            risk_firewall,
            ledger,
            operating_cost_usd_month: 0.0, // Local open-source execution, zero mandatory API spend
        };

        let app_state = Self {
            data_dir,
            repo_root,
            allow_live_data,
            inner: RwLock::new(persisted),
            replay_sessions: RwLock::new(HashMap::new()),
        };
        let guard = app_state.inner.read().await;
        if let Err(e) = app_state.save(&guard).await {
            warn!("Could not persist initial state: {e}");
        }
        drop(guard);
        app_state
    }
}

pub fn build_recommendations(
    portfolio: &PortfolioConfig,
    dataset: &MarketDataset,
    suite: &CounterfactualSuite,
    firewall: &RiskFirewall,
) -> Vec<Recommendation> {
    let prices = latest_prices_map(dataset);
    let fee_model = fee_model_by_id(&portfolio.fee_model);
    let current_w = &portfolio.initial_weights;
    let capital = portfolio.initial_capital_usd;

    // Pick top 2 distinct strategies (prefer Cover Universal + best OOS strategy)
    let mut candidate_ids = vec!["cover_universal".to_string(), "regime_adaptive".to_string()];
    if let Some(best) = suite
        .backtests
        .iter()
        .filter(|b| b.strategy_id != "buy_and_hold")
        .max_by(|a, b| a.oos_sharpe.partial_cmp(&b.oos_sharpe).unwrap_or(std::cmp::Ordering::Equal))
    {
        if !candidate_ids.contains(&best.strategy_id) {
            candidate_ids.push(best.strategy_id.clone());
        }
    }

    let mut recs = Vec::new();
    for sid in candidate_ids {
        let Some(bt) = suite.backtests.iter().find(|b| b.strategy_id == sid) else {
            continue;
        };
        let target_w: Vec<f64> = bt.latest_weights.iter().map(|(_, w)| *w).collect();
        let data_age_hours = (Utc::now() - dataset.updated_at).num_hours().max(0);
        let risk = firewall.check_proposal(
            &dataset.symbols,
            &target_w,
            bt.metrics.max_drawdown,
            data_age_hours,
        );

        let mut legs = Vec::new();
        let mut total_fee = 0.0;
        let mut one_way = 0.0;
        for (i, sym) in dataset.symbols.iter().enumerate() {
            let cw = current_w.get(i).copied().unwrap_or(0.0);
            let tw = target_w.get(i).copied().unwrap_or(0.0);
            let diff = tw - cw;
            one_way += diff.abs() * 0.5;
            let delta_usd = diff * capital;
            let price = prices.get(sym).copied().unwrap_or(100.0).max(1e-6);
            let est_fee = fee_model.estimate_trade_cost_usd(delta_usd.abs(), 0.0, true);
            if diff.abs() > 0.01 {
                total_fee += est_fee;
                legs.push(TradeLeg {
                    symbol: sym.clone(),
                    action: if delta_usd > 0.0 { "BUY" } else { "SELL" }.to_string(),
                    current_weight: cw,
                    target_weight: tw,
                    delta_usd,
                    estimated_shares: delta_usd.abs() / price,
                    estimated_fee_usd: est_fee,
                });
            }
        }

        let mut risk_notes = risk.violations.clone();
        risk_notes.extend(risk.warnings.clone());

        recs.push(Recommendation {
            id: Uuid::new_v4(),
            created_at: Utc::now(),
            strategy_id: bt.strategy_id.clone(),
            strategy_name: bt.strategy_name.clone(),
            rationale: format!(
                "{} | OOS Sharpe {:.2}, Total Return {:+.2}%, Excess vs S&P 500 {:+.2}%, DSR {:.1}%.",
                bt.verdict_reason,
                bt.oos_sharpe,
                bt.metrics.total_return * 100.0,
                bt.metrics.excess_return_vs_bench * 100.0,
                bt.metrics.deflated_sharpe_ratio * 100.0
            ),
            uncertainty_note: format!(
                "Backtest PBO across {} strategies is {:.1}%. Past performance does not guarantee future results. Manual XTB review required.",
                suite.num_trials,
                suite.pbo_across_strategies * 100.0
            ),
            expected_turnover: one_way,
            total_estimated_fee_usd: total_fee,
            risk_approved: risk.approved,
            risk_notes,
            status: RecommendationStatus::Pending,
            decided_at: None,
            owner_note: None,
            legs,
            counterfactual_delta_if_rejected: Some(
                bt.metrics.final_equity_usd
                    - suite
                        .backtests
                        .iter()
                        .find(|b| b.strategy_id == "buy_and_hold")
                        .map(|b| b.metrics.final_equity_usd)
                        .unwrap_or(capital),
            ),
        });
    }
    recs
}
