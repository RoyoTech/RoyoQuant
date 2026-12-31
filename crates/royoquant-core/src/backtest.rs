use crate::costs::{fee_model_by_id, FeeModel};
use crate::stats::{annualized_sharpe, compute_metrics, daily_sharpe, mean, probability_of_backtest_overfitting};
use crate::strategies::{all_strategies, project_simplex, Strategy, StrategyContext};
use crate::types::{
    BacktestResult, CounterfactualRow, CounterfactualSuite, EquityPoint, MarketDataset,
    ResearchExperimentRecord, ResearchVerdict,
};
use chrono::Utc;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BacktestConfig {
    pub initial_capital_usd: f64,
    pub initial_weights: Vec<f64>,
    pub fee_model_id: String,
    pub is_fx_conversion: bool,
    pub oos_fraction: f64,
    /// Trading days between information cutoff and execution close.
    /// `0` = signal at close `t` executes at close `t` (legacy/theoretical).
    /// `1` = signal at close `t` executes at close `t+1` (realistic manual execution).
    pub execution_lag: usize,
}

impl Default for BacktestConfig {
    fn default() -> Self {
        Self {
            initial_capital_usd: 10_000.0,
            initial_weights: vec![],
            fee_model_id: "xtb_chile".to_string(),
            is_fx_conversion: true,
            oos_fraction: 0.30,
            execution_lag: 0,
        }
    }
}

fn daily_returns_matrix(prices: &[Vec<f64>]) -> Vec<Vec<f64>> {
    if prices.len() < 2 {
        return vec![];
    }
    let n = prices[0].len();
    let mut rets = Vec::with_capacity(prices.len() - 1);
    for t in 1..prices.len() {
        let mut row = Vec::with_capacity(n);
        for j in 0..n {
            let p0 = prices[t - 1][j];
            let p1 = prices[t][j];
            if p0 > 1e-12 && p1.is_finite() {
                row.push((p1 / p0) - 1.0);
            } else {
                row.push(0.0);
            }
        }
        rets.push(row);
    }
    rets
}

fn benchmark_returns_and_equity(
    dataset: &MarketDataset,
    initial_capital_usd: f64,
) -> (Vec<f64>, Vec<f64>) {
    let bench_idx = dataset
        .symbols
        .iter()
        .position(|s| s.eq_ignore_ascii_case(&dataset.benchmark_symbol))
        .unwrap_or(0);
    let mut rets = Vec::with_capacity(dataset.prices.len().saturating_sub(1));
    let mut eq = vec![initial_capital_usd];
    let mut val = initial_capital_usd;
    for t in 1..dataset.prices.len() {
        let p0 = dataset.prices[t - 1][bench_idx];
        let p1 = dataset.prices[t][bench_idx];
        let r = if p0 > 1e-12 { p1 / p0 - 1.0 } else { 0.0 };
        rets.push(r);
        val *= 1.0 + r;
        eq.push(val);
    }
    (rets, eq)
}

/// Strictly causal backtest: at step `t`, strategy only observes returns `[0..t]`.
pub fn run_backtest(
    dataset: &MarketDataset,
    strategy: &dyn Strategy,
    fee_model: &dyn FeeModel,
    config: &BacktestConfig,
    num_trials: usize,
    trial_sr_var_daily: f64,
    pbo_estimate: f64,
) -> BacktestResult {
    let n = dataset.symbols.len();
    let all_rets = daily_returns_matrix(&dataset.prices);
    let (bench_rets, bench_eq) = benchmark_returns_and_equity(dataset, config.initial_capital_usd);

    let init_w = if config.initial_weights.len() == n {
        project_simplex(&config.initial_weights)
    } else {
        vec![1.0 / n.max(1) as f64; n]
    };

    let mut weights = init_w.clone();
    let mut equity = config.initial_capital_usd;
    let mut total_fees = 0.0;
    let mut total_turnover = 0.0;
    let mut monthly_turnover = 0.0;
    let mut current_month = dataset.dates.first().map(|d| (d.year_ce(), d.month()));

    let mut strat_rets = Vec::with_capacity(all_rets.len());
    let mut equity_usd_series = Vec::with_capacity(dataset.dates.len());
    let mut equity_curve = Vec::with_capacity(dataset.dates.len());
    let mut peak = equity;

    if let Some(d0) = dataset.dates.first() {
        let fx0 = dataset.usd_clp.first().copied().unwrap_or(950.0);
        equity_usd_series.push(equity);
        equity_curve.push(EquityPoint {
            date: *d0,
            equity_usd: equity,
            equity_clp: equity * fx0,
            drawdown: 0.0,
            benchmark_equity_usd: bench_eq[0],
            daily_return: 0.0,
            weights: weights.clone(),
        });
    }

    for (idx, day_ret) in all_rets.iter().enumerate() {
        let t = idx + 1; // index into dataset.dates / prices
        let date = dataset.dates[t];
        let fx = dataset.usd_clp.get(t).copied().unwrap_or(950.0);

        let ym = (date.year_ce(), date.month());
        if Some(ym) != current_month {
            current_month = Some(ym);
            monthly_turnover = 0.0;
        }

        // 1. Causal rebalance using strictly past returns `[0..info_end]`.
        // When `execution_lag == 1`, info ends at close `idx - 1` and trades execute at close `idx`.
        let lag = config.execution_lag;
        let info_end = idx.saturating_sub(lag);
        let rebal = strategy.rebalance_every();
        if rebal > 0 && idx >= lag + strategy.warmup() && (idx - (lag + strategy.warmup())) % rebal == 0 {
            let as_of = dataset.dates.get(info_end).copied();
            let ctx = StrategyContext {
                history_returns: &all_rets[..info_end],
                num_assets: n,
                initial_weights: &init_w,
                current_weights: &weights,
                symbols: &dataset.symbols,
                as_of,
                execution_lag: lag,
            };
            let raw_target = strategy.target_weights(&ctx);
            let target = if strategy.allows_cash() {
                let mut clean: Vec<f64> = raw_target
                    .into_iter()
                    .map(|x| if x.is_finite() { x.max(0.0) } else { 0.0 })
                    .collect();
                let s: f64 = clean.iter().sum();
                if s > 1.0 && s > 1e-12 {
                    for x in &mut clean {
                        *x /= s;
                    }
                }
                clean
            } else {
                project_simplex(&raw_target)
            };
            let prev_sum: f64 = weights.iter().sum();
            let next_sum: f64 = target.iter().sum();
            let mut abs_diff: f64 = weights
                .iter()
                .zip(target.iter())
                .map(|(wc, wt)| (wt - wc).abs())
                .sum();
            abs_diff += (next_sum - prev_sum).abs();
            let one_way_turnover = abs_diff * 0.5;
            if one_way_turnover > 0.005 {
                let trade_notional = one_way_turnover * 2.0 * equity;
                let fee = fee_model.estimate_trade_cost_usd(
                    trade_notional,
                    monthly_turnover,
                    config.is_fx_conversion,
                );
                equity = (equity - fee).max(0.0);
                total_fees += fee;
                total_turnover += one_way_turnover * 2.0;
                monthly_turnover += trade_notional;
                weights = target;
            }
        }

        // 2. Apply day's realized return (uninvested cash earns 0%)
        let gross_r: f64 = weights
            .iter()
            .zip(day_ret.iter())
            .map(|(w, r)| w * r)
            .sum();
        let prev_equity = equity.max(1e-9);
        equity = (equity * (1.0 + gross_r)).max(0.0);

        // Drift weights with asset performance (cash drifts at 0% return automatically)
        let denom = (1.0 + gross_r).max(1e-6);
        for j in 0..n {
            weights[j] = (weights[j] * (1.0 + day_ret[j]) / denom).max(0.0);
        }
        if !strategy.allows_cash() {
            weights = project_simplex(&weights);
        }

        let realized_r = equity / prev_equity - 1.0;
        strat_rets.push(realized_r);
        equity_usd_series.push(equity);
        if equity > peak {
            peak = equity;
        }
        let dd = if peak > 0.0 { (equity - peak) / peak } else { 0.0 };

        equity_curve.push(EquityPoint {
            date,
            equity_usd: equity,
            equity_clp: equity * fx,
            drawdown: dd,
            benchmark_equity_usd: bench_eq[t],
            daily_return: realized_r,
            weights: weights.clone(),
        });
    }

    let years = (all_rets.len() as f64 / 252.0).max(1.0 / 252.0);
    let start_fx = dataset.usd_clp.first().copied().unwrap_or(950.0);
    let end_fx = dataset.usd_clp.last().copied().unwrap_or(950.0);

    let metrics = compute_metrics(
        &strat_rets,
        &bench_rets,
        &equity_usd_series,
        start_fx,
        end_fx,
        total_turnover / years,
        total_fees,
        num_trials,
        trial_sr_var_daily,
    );

    // Split IS / OOS temporally (zero lookahead)
    let split = ((strat_rets.len() as f64) * (1.0 - config.oos_fraction)).floor() as usize;
    let split = split.clamp(10, strat_rets.len().saturating_sub(5).max(10));
    let (is_rets, oos_rets) = if split < strat_rets.len() {
        (&strat_rets[..split], &strat_rets[split..])
    } else {
        (&strat_rets[..], &strat_rets[..])
    };
    let is_sharpe = annualized_sharpe(is_rets);
    let oos_sharpe = annualized_sharpe(oos_rets);
    let oos_return = oos_rets.iter().fold(1.0, |acc, r| acc * (1.0 + r)) - 1.0;

    // Honest scientific verdict
    let (verdict, verdict_reason) = if strategy.id() == "buy_and_hold" && n == 1 {
        (
            ResearchVerdict::Benchmark,
            "Reference passive single-asset benchmark.".to_string(),
        )
    } else if pbo_estimate > 0.55 && metrics.deflated_sharpe_ratio < 0.50 {
        (
            ResearchVerdict::RejectedOverfit,
            format!(
                "Rejected: elevated overfitting risk (PBO {:.1}%, DSR {:.1}%).",
                pbo_estimate * 100.0,
                metrics.deflated_sharpe_ratio * 100.0
            ),
        )
    } else if metrics.excess_return_vs_bench < -0.02 && oos_sharpe < annualized_sharpe(&bench_rets[split.min(bench_rets.len())..]) {
        (
            ResearchVerdict::InferiorToBenchmark,
            format!(
                "Underperformed S&P 500 net of costs by {:.2}% (OOS Sharpe {:.2}). Passive benchmark is currently superior.",
                metrics.excess_return_vs_bench * 100.0,
                oos_sharpe
            ),
        )
    } else if metrics.deflated_sharpe_ratio >= 0.70 && oos_sharpe > 0.5 && metrics.excess_return_vs_bench >= 0.0 {
        (
            ResearchVerdict::Promoted,
            format!(
                "Passed walk-forward OOS check (OOS Sharpe {:.2}, DSR {:.1}%, excess return {:+.2}%).",
                oos_sharpe,
                metrics.deflated_sharpe_ratio * 100.0,
                metrics.excess_return_vs_bench * 100.0
            ),
        )
    } else {
        (
            ResearchVerdict::Watch,
            format!(
                "Inconclusive edge (DSR {:.1}%, excess return {:+.2}%, OOS Sharpe {:.2}). Keep in paper simulation.",
                metrics.deflated_sharpe_ratio * 100.0,
                metrics.excess_return_vs_bench * 100.0,
                oos_sharpe
            ),
        )
    };

    let latest_weights = dataset
        .symbols
        .iter()
        .cloned()
        .zip(weights.into_iter())
        .collect();

    BacktestResult {
        strategy_id: strategy.id().to_string(),
        strategy_name: strategy.name().to_string(),
        family: strategy.family().to_string(),
        fee_model: fee_model.name().to_string(),
        description: strategy.description().to_string(),
        metrics,
        oos_sharpe,
        oos_return,
        is_sharpe,
        pbo_estimate,
        verdict,
        verdict_reason,
        equity_curve,
        latest_weights,
    }
}

/// Run a complete counterfactual suite comparing S&P 500, Original Portfolio,
/// Thomas Cover Universal Portfolio, and all registered strategies on identical data & capital.
pub fn run_counterfactual_suite(
    dataset: &MarketDataset,
    config: &BacktestConfig,
) -> CounterfactualSuite {
    let strategies = all_strategies();
    let fee_model = fee_model_by_id(&config.fee_model_id);
    let zero_fee = fee_model_by_id("zero_fee");

    // Pass 1: collect daily returns matrix across strategies for CSCV PBO & DSR trial variance.
    let mut trial_daily_returns: Vec<Vec<f64>> = Vec::with_capacity(strategies.len());
    let mut trial_daily_sharpes: Vec<f64> = Vec::with_capacity(strategies.len());

    let mut prelim_results = Vec::with_capacity(strategies.len());
    for s in &strategies {
        let res = run_backtest(dataset, s.as_ref(), fee_model.as_ref(), config, 1, 0.0, 0.0);
        let rets: Vec<f64> = res.equity_curve.iter().skip(1).map(|p| p.daily_return).collect();
        trial_daily_sharpes.push(daily_sharpe(&rets));
        trial_daily_returns.push(rets);
        prelim_results.push(res);
    }

    let pbo = probability_of_backtest_overfitting(&trial_daily_returns, 8);
    let m_sr = mean(&trial_daily_sharpes);
    let trial_sr_var = if trial_daily_sharpes.len() > 1 {
        trial_daily_sharpes
            .iter()
            .map(|x| (x - m_sr).powi(2))
            .sum::<f64>()
            / (trial_daily_sharpes.len() - 1) as f64
    } else {
        0.0
    };

    // Pass 2: rerun with true num_trials, trial_sr_var, and CSCV PBO.
    let num_trials = strategies.len();
    let mut backtests = Vec::with_capacity(num_trials);
    for s in &strategies {
        let res = run_backtest(
            dataset,
            s.as_ref(),
            fee_model.as_ref(),
            config,
            num_trials,
            trial_sr_var,
            pbo,
        );
        backtests.push(res);
    }

    // S&P 500 pure benchmark (zero-fee theoretical TR)
    let bench_idx = dataset
        .symbols
        .iter()
        .position(|s| s.eq_ignore_ascii_case(&dataset.benchmark_symbol))
        .unwrap_or(0);
    let mut sp_weights = vec![0.0; dataset.symbols.len()];
    if !sp_weights.is_empty() {
        sp_weights[bench_idx] = 1.0;
    }
    let sp_cfg = BacktestConfig {
        initial_weights: sp_weights,
        fee_model_id: "zero_fee".to_string(),
        is_fx_conversion: false,
        ..config.clone()
    };
    let sp_result = run_backtest(
        dataset,
        &crate::strategies::BuyAndHold,
        zero_fee.as_ref(),
        &sp_cfg,
        1,
        0.0,
        0.0,
    );
    let sp500_final = sp_result.metrics.final_equity_usd;
    let orig_final = backtests
        .iter()
        .find(|b| b.strategy_id == "buy_and_hold")
        .map(|b| b.metrics.final_equity_usd)
        .unwrap_or(config.initial_capital_usd);

    let mut rows = Vec::with_capacity(backtests.len() + 1);
    let bench_label = if dataset.benchmark_is_sp500 {
        format!("S&P 500 TR ({})", dataset.benchmark_symbol)
    } else {
        format!("Reference Benchmark ({}) — NOT S&P 500", dataset.benchmark_symbol)
    };
    let bench_purpose = if dataset.benchmark_is_sp500 {
        "Permanent zero-fee market reference".to_string()
    } else {
        format!("Fallback zero-fee reference (SPY unavailable; using {})", dataset.benchmark_symbol)
    };
    rows.push(CounterfactualRow {
        id: "sp500_benchmark".to_string(),
        label: bench_label,
        purpose: bench_purpose,
        family: "Benchmark".to_string(),
        final_equity_usd: sp_result.metrics.final_equity_usd,
        final_equity_clp: sp_result.metrics.final_equity_clp,
        total_return: sp_result.metrics.total_return,
        cagr: sp_result.metrics.cagr,
        sharpe: sp_result.metrics.sharpe,
        max_drawdown: sp_result.metrics.max_drawdown,
        total_fees_usd: 0.0,
        delta_vs_sp500_usd: 0.0,
        delta_vs_original_usd: sp500_final - orig_final,
        verdict: ResearchVerdict::Benchmark,
    });

    for b in &backtests {
        let purpose = match b.strategy_id.as_str() {
            "buy_and_hold" => "Original portfolio with no discretionary changes",
            "crp_equal" => "Measure periodic equal-weight rebalancing effect",
            "cover_universal" => "Evaluate Thomas Cover (1991) Universal Portfolios",
            "exponentiated_gradient" => "Online multiplicative universal portfolio",
            "markowitz_min_var" => "Modern Portfolio Theory minimum variance",
            "risk_parity" => "Balanced inverse-volatility risk contribution",
            "momentum_trend" => "Cross-asset time-series momentum",
            "mean_reversion" => "Short-horizon statistical contrarian",
            "regime_adaptive" => "Multidisciplinary regime-switching ensemble",
            _ => "Experimental strategy",
        };
        rows.push(CounterfactualRow {
            id: b.strategy_id.clone(),
            label: b.strategy_name.clone(),
            purpose: purpose.to_string(),
            family: b.family.clone(),
            final_equity_usd: b.metrics.final_equity_usd,
            final_equity_clp: b.metrics.final_equity_clp,
            total_return: b.metrics.total_return,
            cagr: b.metrics.cagr,
            sharpe: b.metrics.sharpe,
            max_drawdown: b.metrics.max_drawdown,
            total_fees_usd: b.metrics.total_fees_usd,
            delta_vs_sp500_usd: b.metrics.final_equity_usd - sp500_final,
            delta_vs_original_usd: b.metrics.final_equity_usd - orig_final,
            verdict: b.verdict.clone(),
        });
    }

    // Honest scientific summary
    let best_active = backtests
        .iter()
        .filter(|b| b.strategy_id != "buy_and_hold")
        .max_by(|a, b| a.oos_sharpe.partial_cmp(&b.oos_sharpe).unwrap_or(std::cmp::Ordering::Equal));

    let honest_summary = match best_active {
        Some(best) if best.metrics.final_equity_usd > sp500_final => format!(
            "Best OOS strategy is {} (OOS Sharpe {:.2}, {:+.2}% total vs {:+.2}% S&P 500, DSR {:.1}%, PBO {:.1}%). Verify robustness before increasing allocation.",
            best.strategy_name,
            best.oos_sharpe,
            best.metrics.total_return * 100.0,
            sp_result.metrics.total_return * 100.0,
            best.metrics.deflated_sharpe_ratio * 100.0,
            pbo * 100.0
        ),
        Some(best) => format!(
            "Honest verdict: passive S&P 500 ({:+.2}%) outperformed all active strategies net of costs. Closest was {} ({:+.2}%, OOS Sharpe {:.2}, DSR {:.1}%, PBO {:.1}%). No strategy is promoted over passive indexing.",
            sp_result.metrics.total_return * 100.0,
            best.strategy_name,
            best.metrics.total_return * 100.0,
            best.oos_sharpe,
            best.metrics.deflated_sharpe_ratio * 100.0,
            pbo * 100.0
        ),
        None => "Insufficient strategy results for comparison.".to_string(),
    };

    CounterfactualSuite {
        generated_at: Utc::now(),
        initial_capital_usd: config.initial_capital_usd,
        start_date: dataset.dates.first().copied().unwrap_or_else(|| Utc::now().date_naive()),
        end_date: dataset.dates.last().copied().unwrap_or_else(|| Utc::now().date_naive()),
        start_usd_clp: dataset.usd_clp.first().copied().unwrap_or(950.0),
        end_usd_clp: dataset.usd_clp.last().copied().unwrap_or(950.0),
        pbo_across_strategies: pbo,
        num_trials,
        rows,
        backtests,
        honest_summary,
    }
}

/// Convert a counterfactual suite into structured research experiment records (including rejections).
pub fn run_research_cycle(suite: &CounterfactualSuite) -> Vec<ResearchExperimentRecord> {
    suite
        .backtests
        .iter()
        .map(|b| ResearchExperimentRecord {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            hypothesis: format!(
                "{} generates positive risk-adjusted excess return net of {} fees out-of-sample.",
                b.strategy_name, b.fee_model
            ),
            strategy_id: b.strategy_id.clone(),
            is_sharpe: b.is_sharpe,
            oos_sharpe: b.oos_sharpe,
            dsr: b.metrics.deflated_sharpe_ratio,
            pbo: b.pbo_estimate,
            excess_return_vs_bench: b.metrics.excess_return_vs_bench,
            verdict: b.verdict.clone(),
            conclusion: b.verdict_reason.clone(),
        })
        .collect()
}

use chrono::Datelike;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::costs::XtbChileFeeModel;
    use crate::types::DataProvenance;
    use chrono::NaiveDate;

    fn sample_dataset(symbols: Vec<&str>, benchmark: &str, is_sp500: bool) -> MarketDataset {
        let mut dates = Vec::new();
        let mut prices = Vec::new();
        let mut usd_clp = Vec::new();
        let mut d = NaiveDate::from_ymd_opt(2025, 1, 2).unwrap();
        let mut cur = vec![100.0; symbols.len()];
        for i in 0..220 {
            dates.push(d);
            for (j, p) in cur.iter_mut().enumerate() {
                let r = 0.0005 + ((i * (j + 2)) as f64 * 0.37).sin() * 0.012;
                *p = (*p * (1.0 + r)).max(1.0);
            }
            prices.push(cur.clone());
            usd_clp.push(950.0 + (i as f64) * 0.1);
            d = d.succ_opt().unwrap();
        }
        MarketDataset {
            dates,
            symbols: symbols.into_iter().map(String::from).collect(),
            prices,
            usd_clp,
            benchmark_symbol: benchmark.to_string(),
            benchmark_is_sp500: is_sp500,
            provenance: DataProvenance::SyntheticReference,
            provenance_note: "unit-test synthetic".to_string(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn non_sp500_benchmark_is_never_mislabeled_as_sp500() {
        let ds = sample_dataset(vec!["QQQ", "TLT", "GLD"], "QQQ", false);
        let suite = run_counterfactual_suite(&ds, &BacktestConfig::default());
        let row = suite.rows.iter().find(|r| r.id == "sp500_benchmark").unwrap();
        assert!(!row.label.starts_with("S&P 500 TR"));
        assert!(row.label.contains("NOT S&P 500"));
    }

    #[test]
    fn all_strategies_respect_strict_causality_and_simplex() {
        let ds_a = sample_dataset(vec!["SPY", "QQQ", "TLT", "GLD"], "SPY", true);
        let mut ds_b = ds_a.clone();
        // Perturb ONLY the last 40 days of ds_b drastically
        for t in 180..ds_b.prices.len() {
            for j in 0..ds_b.prices[t].len() {
                ds_b.prices[t][j] *= if j % 2 == 0 { 3.5 } else { 0.25 };
            }
        }
        let cfg = BacktestConfig {
            initial_capital_usd: 10_000.0,
            initial_weights: vec![0.25; 4],
            fee_model_id: "xtb_chile".to_string(),
            is_fx_conversion: true,
            oos_fraction: 0.30,
            execution_lag: 0,
        };
        let fee = XtbChileFeeModel::default();
        for s in all_strategies() {
            let ra = run_backtest(&ds_a, s.as_ref(), &fee, &cfg, 1, 0.0, 0.0);
            let rb = run_backtest(&ds_b, s.as_ref(), &fee, &cfg, 1, 0.0, 0.0);
            // Every equity point up to day 179 must be IDENTICAL (zero lookahead!)
            for t in 0..180 {
                let ea = ra.equity_curve[t].equity_usd;
                let eb = rb.equity_curve[t].equity_usd;
                assert!(
                    (ea - eb).abs() < 1e-9,
                    "Lookahead leak detected in {} at t={t}: {ea} vs {eb}",
                    s.id()
                );
                let w_sum: f64 = ra.equity_curve[t].weights.iter().sum();
                assert!((w_sum - 1.0).abs() < 1e-6, "Simplex sum violation in {}", s.id());
            }
        }
    }

    #[test]
    fn xtb_chile_fee_model_tier_boundary() {
        let fm = XtbChileFeeModel::default();
        // Under €100k (~$108k): 0% commission + 0.5% FX + 3 bps slippage
        let low = fm.estimate_trade_cost_usd(1_000.0, 0.0, true);
        assert!((low - 5.3).abs() < 1e-6, "expected 5.30, got {low}");
        // Over €100k cap: adds 0.2% (min €10 = $10.80)
        let high = fm.estimate_trade_cost_usd(1_000.0, 120_000.0, false);
        assert!((high - 11.1).abs() < 1e-6, "expected 11.10, got {high}");
    }

    #[test]
    fn autonomous_discovery_runs_and_accounts_for_cumulative_trials() {
        let ds = sample_dataset(vec!["SPY", "QQQ", "TLT", "GLD"], "SPY", true);
        let report = crate::discovery::run_autonomous_discovery(&ds, &BacktestConfig::default(), 9);
        assert_eq!(report.total_candidates_tested, 7);
        assert_eq!(report.cumulative_trials_used, 16);
        assert_eq!(report.promoted_count + report.refuted_count, 7);
    }

    #[test]
    fn new_aca_strategies_are_causal_and_support_execution_lag_1() {
        let ds_a = sample_dataset(vec!["SPY", "EFA", "IEF", "VNQ", "DBC"], "SPY", true);
        let mut ds_b = ds_a.clone();
        for t in 180..ds_b.prices.len() {
            for j in 0..ds_b.prices[t].len() {
                ds_b.prices[t][j] *= if j % 2 == 0 { 2.8 } else { 0.35 };
            }
        }
        let cfg = BacktestConfig {
            initial_capital_usd: 10_000.0,
            initial_weights: vec![0.2; 5],
            fee_model_id: "xtb_chile".to_string(),
            is_fx_conversion: true,
            oos_fraction: 0.30,
            execution_lag: 1,
        };
        let fee = XtbChileFeeModel::default();
        let specs = [
            ("fixed_mix", serde_json::json!({"weights": {"SPY": 0.6, "IEF": 0.4}})),
            ("sma_trend_filter", serde_json::json!({"sma_days": 60})),
            ("dual_momentum", serde_json::json!({"lookback_days": 63, "risk_assets": ["SPY", "EFA"], "safe_asset": "IEF"})),
            ("volatility_target", serde_json::json!({"asset": "SPY", "target_vol": 0.12, "vol_lookback_days": 21})),
            ("tsmom_vol_scaled", serde_json::json!({"lookback_days": 63, "vol_lookback_days": 21, "target_vol_per_asset": 0.10, "max_gross": 1.0})),
            ("seasonal_halloween", serde_json::json!({"risk_asset": "SPY", "safe_asset": "IEF"})),
            ("turn_of_month", serde_json::json!({"asset": "SPY", "days_before": 1, "days_after": 3})),
        ];
        for (id, params) in specs {
            let strat = crate::strategies::build_strategy(id, &params).unwrap();
            let ra = run_backtest(&ds_a, strat.as_ref(), &fee, &cfg, 1, 0.0, 0.0);
            let rb = run_backtest(&ds_b, strat.as_ref(), &fee, &cfg, 1, 0.0, 0.0);
            for t in 0..180 {
                assert!(
                    (ra.equity_curve[t].equity_usd - rb.equity_curve[t].equity_usd).abs() < 1e-9,
                    "Lookahead leak in {id} at t={t}"
                );
                let w_sum: f64 = ra.equity_curve[t].weights.iter().sum();
                assert!(w_sum <= 1.0 + 1e-6 && w_sum >= -1e-6, "Weight bound violation in {id}: {w_sum}");
            }
        }
    }
}
