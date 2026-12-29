use crate::backtest::{run_backtest, BacktestConfig};
use crate::costs::fee_model_by_id;
use crate::stats::{daily_sharpe, mean, probability_of_backtest_overfitting};
use crate::strategies::{
    project_simplex, MeanReversion, MomentumTrend, RiskParity, Strategy, StrategyContext,
    UniversalPortfolioCover,
};
use crate::types::{MarketDataset, ResearchVerdict};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Parameterized Momentum strategy for autonomous discovery.
pub struct ParamMomentum {
    pub id_str: &'static str,
    pub label: &'static str,
    pub lookback: usize,
    pub rebal_days: usize,
}

impl Strategy for ParamMomentum {
    fn id(&self) -> &'static str {
        self.id_str
    }
    fn name(&self) -> &'static str {
        self.label
    }
    fn family(&self) -> &'static str {
        "Discovered · Momentum"
    }
    fn description(&self) -> &'static str {
        "Autonomously parameterized volatility-scaled momentum candidate."
    }
    fn warmup(&self) -> usize {
        self.lookback.min(63).max(20)
    }
    fn rebalance_every(&self) -> usize {
        self.rebal_days
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        let mut scores = vec![0.0; n];
        for j in 0..n {
            let start = ctx.history_returns.len().saturating_sub(self.lookback);
            let col: Vec<f64> = ctx.history_returns[start..].iter().map(|r| r[j]).collect();
            let cum = col.iter().fold(1.0, |acc, r| acc * (1.0 + r)) - 1.0;
            let vol = crate::stats::std_dev(&col).max(1e-4);
            scores[j] = (cum / vol).max(0.0);
        }
        let s: f64 = scores.iter().sum();
        if s > 1e-9 {
            scores.into_iter().map(|x| x / s).collect()
        } else {
            RiskParity.target_weights(ctx)
        }
    }
}

/// Hybrid Blend strategy combining two complementary families (e.g., Cover Universal + Risk Parity).
pub struct HybridBlend {
    pub id_str: &'static str,
    pub label: &'static str,
    pub w_cover: f64,
    pub w_rp: f64,
    pub w_mom: f64,
    pub w_mr: f64,
}

impl Strategy for HybridBlend {
    fn id(&self) -> &'static str {
        self.id_str
    }
    fn name(&self) -> &'static str {
        self.label
    }
    fn family(&self) -> &'static str {
        "Discovered · Hybrid Ensemble"
    }
    fn description(&self) -> &'static str {
        "Autonomously generated convex blend of orthogonal strategy families."
    }
    fn warmup(&self) -> usize {
        63
    }
    fn rebalance_every(&self) -> usize {
        21
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        let wc = UniversalPortfolioCover { num_samples: 60 }.target_weights(ctx);
        let wr = RiskParity.target_weights(ctx);
        let wm = MomentumTrend.target_weights(ctx);
        let wmr = MeanReversion.target_weights(ctx);
        let mut out = vec![0.0; n];
        for j in 0..n {
            out[j] = self.w_cover * wc[j] + self.w_rp * wr[j] + self.w_mom * wm[j] + self.w_mr * wmr[j];
        }
        project_simplex(&out)
    }
}

/// Thomas Cover Universal Portfolio applied across *sub-strategies* (meta-allocation).
pub struct CoverStrategyMeta;

impl Strategy for CoverStrategyMeta {
    fn id(&self) -> &'static str {
        "cover_meta_strategies"
    }
    fn name(&self) -> &'static str {
        "Cover Universal Meta-Portfolio (Strategies)"
    }
    fn family(&self) -> &'static str {
        "Discovered · Meta-Cover"
    }
    fn description(&self) -> &'static str {
        "Applies Cover (1991) wealth-weighted online allocation across orthogonal strategies (Risk Parity, Momentum, Mean Reversion) rather than directly on raw assets."
    }
    fn warmup(&self) -> usize {
        63
    }
    fn rebalance_every(&self) -> usize {
        15
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        let t = ctx.history_returns.len();
        if t < 30 {
            return vec![1.0 / n.max(1) as f64; n];
        }
        // Compute causal trailing 20-day realized wealth of each base sub-strategy
        let sub_weights = [
            RiskParity.target_weights(ctx),
            MomentumTrend.target_weights(ctx),
            MeanReversion.target_weights(ctx),
        ];
        let start = t.saturating_sub(42);
        let mut log_w = [0.0f64; 3];
        for k in 0..3 {
            for day in &ctx.history_returns[start..] {
                let r: f64 = sub_weights[k].iter().zip(day.iter()).map(|(wj, rj)| wj * rj).sum();
                log_w[k] += (1.0 + r).max(1e-6).ln();
            }
        }
        let max_lw = log_w.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let exps: Vec<f64> = log_w.iter().map(|lw| (lw - max_lw).exp()).collect();
        let sum_e: f64 = exps.iter().sum::<f64>().max(1e-12);
        let meta: Vec<f64> = exps.iter().map(|e| e / sum_e).collect();

        let mut out = vec![0.0; n];
        for k in 0..3 {
            for j in 0..n {
                out[j] += meta[k] * sub_weights[k][j];
            }
        }
        project_simplex(&out)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredHypothesis {
    pub id: Uuid,
    pub discovered_at: DateTime<Utc>,
    pub candidate_id: String,
    pub candidate_name: String,
    pub family: String,
    pub hypothesis: String,
    pub is_sharpe: f64,
    pub oos_sharpe: f64,
    pub total_return: f64,
    pub excess_vs_bench: f64,
    pub max_drawdown: f64,
    pub dsr: f64,
    pub pbo: f64,
    pub stress_2x_fee_return: f64,
    pub refuted: bool,
    pub refutation_checks_failed: Vec<String>,
    pub verdict: ResearchVerdict,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryReport {
    pub generated_at: DateTime<Utc>,
    pub total_candidates_tested: usize,
    pub cumulative_trials_used: usize,
    pub pbo_across_candidates: f64,
    pub promoted_count: usize,
    pub refuted_count: usize,
    pub candidates: Vec<DiscoveredHypothesis>,
    pub next_research_suggestion: String,
}

fn candidate_library() -> Vec<Box<dyn Strategy>> {
    vec![
        Box::new(ParamMomentum {
            id_str: "disc_mom_42d",
            label: "Momentum (42d Fast)",
            lookback: 42,
            rebal_days: 10,
        }),
        Box::new(ParamMomentum {
            id_str: "disc_mom_63d",
            label: "Momentum (63d Quarterly)",
            lookback: 63,
            rebal_days: 15,
        }),
        Box::new(ParamMomentum {
            id_str: "disc_mom_189d",
            label: "Momentum (189d Slow)",
            lookback: 189,
            rebal_days: 21,
        }),
        Box::new(HybridBlend {
            id_str: "disc_blend_cover_rp",
            label: "Hybrid: 50% Cover + 50% Risk Parity",
            w_cover: 0.50,
            w_rp: 0.50,
            w_mom: 0.0,
            w_mr: 0.0,
        }),
        Box::new(HybridBlend {
            id_str: "disc_blend_rp_mom",
            label: "Hybrid: 60% Risk Parity + 40% Momentum",
            w_cover: 0.0,
            w_rp: 0.60,
            w_mom: 0.40,
            w_mr: 0.0,
        }),
        Box::new(HybridBlend {
            id_str: "disc_blend_all_weather",
            label: "Hybrid: All-Weather (30/30/30/10)",
            w_cover: 0.30,
            w_rp: 0.30,
            w_mom: 0.30,
            w_mr: 0.10,
        }),
        Box::new(CoverStrategyMeta),
    ]
}

/// Wrapper FeeModel that doubles trading cost for adversarial refutation stress-testing.
struct DoubleFeeModel {
    inner: Box<dyn crate::costs::FeeModel>,
}

impl crate::costs::FeeModel for DoubleFeeModel {
    fn id(&self) -> &'static str {
        "stress_2x_fee"
    }
    fn name(&self) -> &'static str {
        "Adversarial 2x Fee Stress Model"
    }
    fn estimate_trade_cost_usd(&self, notional_usd: f64, monthly_turnover_usd: f64, is_fx_conversion: bool) -> f64 {
        2.0 * self.inner.estimate_trade_cost_usd(notional_usd, monthly_turnover_usd, is_fx_conversion)
    }
}

/// Execute an autonomous hypothesis discovery + adversarial refutation cycle.
pub fn run_autonomous_discovery(
    dataset: &MarketDataset,
    config: &BacktestConfig,
    prior_trials: usize,
) -> DiscoveryReport {
    let candidates = candidate_library();
    let fee_model = fee_model_by_id(&config.fee_model_id);
    let stress_fee = DoubleFeeModel {
        inner: fee_model_by_id(&config.fee_model_id),
    };

    // Pass 1: collect daily returns across discovered candidates for CSCV PBO & DSR variance
    let mut mat = Vec::with_capacity(candidates.len());
    let mut sr_daily = Vec::with_capacity(candidates.len());
    for c in &candidates {
        let bt = run_backtest(dataset, c.as_ref(), fee_model.as_ref(), config, 1, 0.0, 0.0);
        let rets: Vec<f64> = bt.equity_curve.iter().skip(1).map(|p| p.daily_return).collect();
        sr_daily.push(daily_sharpe(&rets));
        mat.push(rets);
    }

    let pbo = probability_of_backtest_overfitting(&mat, 8);
    let m_sr = mean(&sr_daily);
    let sr_var = if sr_daily.len() > 1 {
        sr_daily.iter().map(|x| (x - m_sr).powi(2)).sum::<f64>() / (sr_daily.len() - 1) as f64
    } else {
        0.0
    };
    let cumulative_trials = prior_trials + candidates.len();

    // Pass 2: evaluate + adversarially attempt to refute every candidate
    let mut results = Vec::with_capacity(candidates.len());
    let mut promoted_count = 0usize;
    let mut refuted_count = 0usize;

    for c in &candidates {
        let bt = run_backtest(
            dataset,
            c.as_ref(),
            fee_model.as_ref(),
            config,
            cumulative_trials,
            sr_var,
            pbo,
        );
        let stress_bt = run_backtest(
            dataset,
            c.as_ref(),
            &stress_fee,
            config,
            cumulative_trials,
            sr_var,
            pbo,
        );

        let mut failed = Vec::new();
        if bt.metrics.excess_return_vs_bench <= 0.0 {
            failed.push(format!(
                "Underperformed benchmark ({:+.2}% excess return)",
                bt.metrics.excess_return_vs_bench * 100.0
            ));
        }
        if bt.oos_sharpe <= 0.30 {
            failed.push(format!("Weak OOS Sharpe ({:.2} <= 0.30)", bt.oos_sharpe));
        }
        if bt.metrics.deflated_sharpe_ratio < 0.70 {
            failed.push(format!(
                "Insufficient DSR adjusted for {} trials ({:.1}% < 70%)",
                cumulative_trials,
                bt.metrics.deflated_sharpe_ratio * 100.0
            ));
        }
        if pbo > 0.45 {
            failed.push(format!("High overfitting probability (PBO {:.1}% > 45%)", pbo * 100.0));
        }
        if stress_bt.metrics.total_return < 0.0 {
            failed.push(format!(
                "Failed 2x-fee stress test ({:+.2}%)",
                stress_bt.metrics.total_return * 100.0
            ));
        }

        let refuted = !failed.is_empty();
        let verdict = if !refuted {
            promoted_count += 1;
            ResearchVerdict::Promoted
        } else {
            refuted_count += 1;
            if pbo > 0.50 && bt.metrics.deflated_sharpe_ratio < 0.50 {
                ResearchVerdict::RejectedOverfit
            } else if bt.metrics.excess_return_vs_bench < 0.0 {
                ResearchVerdict::InferiorToBenchmark
            } else {
                ResearchVerdict::Watch
            }
        };

        results.push(DiscoveredHypothesis {
            id: Uuid::new_v4(),
            discovered_at: Utc::now(),
            candidate_id: c.id().to_string(),
            candidate_name: c.name().to_string(),
            family: c.family().to_string(),
            hypothesis: format!(
                "{} delivers positive risk-adjusted excess return over {} net of costs and survives 2x-fee stress.",
                c.name(),
                dataset.benchmark_symbol
            ),
            is_sharpe: bt.is_sharpe,
            oos_sharpe: bt.oos_sharpe,
            total_return: bt.metrics.total_return,
            excess_vs_bench: bt.metrics.excess_return_vs_bench,
            max_drawdown: bt.metrics.max_drawdown,
            dsr: bt.metrics.deflated_sharpe_ratio,
            pbo,
            stress_2x_fee_return: stress_bt.metrics.total_return,
            refuted,
            refutation_checks_failed: failed,
            verdict,
        });
    }

    let next_research_suggestion = if promoted_count == 0 {
        "All generated price-based candidates were refuted against the passive benchmark under strict DSR/PBO/2x-fee checks. Next highest-value direction: incorporate orthogonal non-price signals (FRED macro regimes, fundamental valuation, or longer out-of-sample windows) rather than tuning price lookbacks."
            .to_string()
    } else {
        format!(
            "{promoted_count} candidate(s) survived adversarial refutation. Next step: track prospectively in live paper-trading simulation for >= 90 days before any capital allocation consideration."
        )
    };

    DiscoveryReport {
        generated_at: Utc::now(),
        total_candidates_tested: candidates.len(),
        cumulative_trials_used: cumulative_trials,
        pbo_across_candidates: pbo,
        promoted_count,
        refuted_count,
        candidates: results,
        next_research_suggestion,
    }
}
