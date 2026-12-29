use crate::types::PerformanceMetrics;
use std::f64::consts::PI;

const EULER_MASCHERONI: f64 = 0.577_215_664_901_532_9;
const TRADING_DAYS_PER_YEAR: f64 = 252.0;

/// Standard normal CDF via Abramowitz & Stegun approximation (max error < 7.5e-8).
pub fn norm_cdf(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { 1.0 } else { 0.0 };
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let a1 = 0.254_829_592;
    let a2 = -0.284_496_736;
    let a3 = 1.421_413_741;
    let a4 = -1.453_152_027;
    let a5 = 1.061_405_429;
    let poly = ((((a5 * t + a4) * t + a3) * t + a2) * t + a1) * t;
    let erf = sign * (1.0 - poly * (-z * z).exp());
    0.5 * (1.0 + erf)
}

/// Inverse standard normal CDF (Peter Acklam's rational approximation).
pub fn norm_inv(p: f64) -> f64 {
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    let a = [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_690e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239,
    ];
    let b = [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
    ];
    let c = [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838,
        -2.549_732_539_343_734,
        4.374_664_141_464_968,
        2.938_163_982_698_783,
    ];
    let d = [
        7.784_695_709_041_462e-3,
        3.224_671_290_700_398e-1,
        2.445_134_137_142_996,
        3.754_408_661_907_416,
    ];
    let p_low = 0.02425;
    let p_high = 1.0 - p_low;

    if p < p_low {
        let q = (-2.0 * p.ln()).sqrt();
        (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    } else if p <= p_high {
        let q = p - 0.5;
        let r = q * q;
        (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q
            / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    }
}

pub fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    xs.iter().sum::<f64>() / xs.len() as f64
}

pub fn std_dev(xs: &[f64]) -> f64 {
    if xs.len() < 2 {
        return 0.0;
    }
    let m = mean(xs);
    let var = xs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (xs.len() - 1) as f64;
    var.max(0.0).sqrt()
}

pub fn skewness_and_kurtosis(xs: &[f64]) -> (f64, f64) {
    let n = xs.len();
    if n < 4 {
        return (0.0, 3.0);
    }
    let m = mean(xs);
    let s = std_dev(xs);
    if s < 1e-12 {
        return (0.0, 3.0);
    }
    let m3 = xs.iter().map(|x| ((x - m) / s).powi(3)).sum::<f64>() / n as f64;
    let m4 = xs.iter().map(|x| ((x - m) / s).powi(4)).sum::<f64>() / n as f64;
    (m3, m4)
}

pub fn daily_sharpe(returns: &[f64]) -> f64 {
    let s = std_dev(returns);
    if s < 1e-12 {
        0.0
    } else {
        mean(returns) / s
    }
}

pub fn annualized_sharpe(returns: &[f64]) -> f64 {
    daily_sharpe(returns) * TRADING_DAYS_PER_YEAR.sqrt()
}

/// Deflated Sharpe Ratio (Bailey & López de Prado, 2014).
/// Returns probability in [0, 1] that the true Sharpe exceeds the expected maximum
/// Sharpe produced purely by selection bias across `num_trials` strategies.
pub fn deflated_sharpe_ratio(
    returns: &[f64],
    num_trials: usize,
    trial_sharpe_variance_daily: f64,
) -> f64 {
    let t = returns.len();
    if t < 10 {
        return 0.0;
    }
    let sr_hat = daily_sharpe(returns);
    let (skew, kurt) = skewness_and_kurtosis(returns);

    let sr_0 = if num_trials <= 1 || trial_sharpe_variance_daily <= 0.0 {
        0.0
    } else {
        let n = num_trials as f64;
        let z1 = norm_inv(1.0 - 1.0 / n);
        let z2 = norm_inv(1.0 - 1.0 / (n * std::f64::consts::E));
        trial_sharpe_variance_daily.sqrt() * ((1.0 - EULER_MASCHERONI) * z1 + EULER_MASCHERONI * z2)
    };

    let denom_sq = (1.0 - skew * sr_hat + ((kurt - 1.0) / 4.0) * sr_hat * sr_hat).max(1e-6);
    let z = ((sr_hat - sr_0) * ((t - 1) as f64).sqrt()) / denom_sq.sqrt();
    norm_cdf(z)
}

/// Probability of Backtest Overfitting (PBO) using Combinatorially Symmetric
/// Cross-Validation (CSCV) from Bailey, Borwein, López de Prado & Zhu (2016).
///
/// `strategy_returns`: matrix [strategy_idx][time_idx], all same length T.
/// Partitions T into `num_blocks` equal contiguous blocks (even, e.g., 8 or 10).
/// Evaluates every C(S, S/2) split and returns fraction where IS-best ranks below median OOS.
pub fn probability_of_backtest_overfitting(
    strategy_returns: &[Vec<f64>],
    num_blocks: usize,
) -> f64 {
    let k = strategy_returns.len();
    if k < 2 {
        return 0.0;
    }
    let t = strategy_returns[0].len();
    let s = if num_blocks % 2 == 0 && num_blocks >= 4 {
        num_blocks
    } else {
        8
    };
    let block_len = t / s;
    if block_len < 5 {
        return 0.5;
    }

    // Precompute all combinations of choosing s/2 blocks for IS.
    let half = s / 2;
    let mut combos = Vec::new();
    let mut current = Vec::with_capacity(half);
    fn gen_combos(start: usize, s: usize, half: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == half {
            out.push(cur.clone());
            return;
        }
        let remaining = half - cur.len();
        for i in start..=(s - remaining) {
            cur.push(i);
            gen_combos(i + 1, s, half, cur, out);
            cur.pop();
        }
    }
    gen_combos(0, s, half, &mut current, &mut combos);

    // Precompute sum and sum_sq per strategy per block for O(1) Sharpe per split.
    let mut block_sum = vec![vec![0.0; s]; k];
    let mut block_sq = vec![vec![0.0; s]; k];
    for (i, strat) in strategy_returns.iter().enumerate() {
        for b in 0..s {
            let start = b * block_len;
            let end = start + block_len;
            let mut sum = 0.0;
            let mut sq = 0.0;
            for &r in &strat[start..end] {
                sum += r;
                sq += r * r;
            }
            block_sum[i][b] = sum;
            block_sq[i][b] = sq;
        }
    }

    let n_half = (half * block_len) as f64;
    let mut underperform_count = 0usize;
    let mut valid_splits = 0usize;

    let mut is_mask = vec![false; s];
    for combo in &combos {
        is_mask.fill(false);
        for &b in combo {
            is_mask[b] = true;
        }

        let mut best_is_idx = 0usize;
        let mut best_is_sr = f64::NEG_INFINITY;
        let mut oos_sharpes = vec![0.0; k];

        for i in 0..k {
            let (mut s_is, mut q_is, mut s_oos, mut q_oos) = (0.0, 0.0, 0.0, 0.0);
            for b in 0..s {
                if is_mask[b] {
                    s_is += block_sum[i][b];
                    q_is += block_sq[i][b];
                } else {
                    s_oos += block_sum[i][b];
                    q_oos += block_sq[i][b];
                }
            }
            let m_is = s_is / n_half;
            let v_is = (q_is / n_half - m_is * m_is).max(0.0);
            let sr_is = if v_is > 1e-18 { m_is / v_is.sqrt() } else { 0.0 };
            if sr_is > best_is_sr {
                best_is_sr = sr_is;
                best_is_idx = i;
            }

            let m_oos = s_oos / n_half;
            let v_oos = (q_oos / n_half - m_oos * m_oos).max(0.0);
            oos_sharpes[i] = if v_oos > 1e-18 { m_oos / v_oos.sqrt() } else { 0.0 };
        }

        let selected_oos = oos_sharpes[best_is_idx];
        let mut sorted = oos_sharpes.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let median_oos = if k % 2 == 0 {
            0.5 * (sorted[k / 2 - 1] + sorted[k / 2])
        } else {
            sorted[k / 2]
        };

        valid_splits += 1;
        if selected_oos < median_oos {
            underperform_count += 1;
        }
    }

    if valid_splits == 0 {
        0.5
    } else {
        underperform_count as f64 / valid_splits as f64
    }
}

/// Separate CLP total return into USD asset return and FX return:
/// (1 + R_CLP) = (1 + R_USD) * (1 + R_FX)
pub fn fx_attribution(
    initial_usd: f64,
    final_usd: f64,
    start_usd_clp: f64,
    end_usd_clp: f64,
) -> (f64, f64, f64) {
    let r_usd = if initial_usd > 0.0 {
        final_usd / initial_usd - 1.0
    } else {
        0.0
    };
    let r_fx = if start_usd_clp > 0.0 {
        end_usd_clp / start_usd_clp - 1.0
    } else {
        0.0
    };
    let r_clp = (1.0 + r_usd) * (1.0 + r_fx) - 1.0;
    (r_clp, r_fx, r_usd)
}

pub fn max_drawdown(equity: &[f64]) -> f64 {
    let mut peak = 0.0f64;
    let mut mdd = 0.0f64;
    for &e in equity {
        if e > peak {
            peak = e;
        }
        if peak > 0.0 {
            let dd = (e - peak) / peak;
            if dd < mdd {
                mdd = dd;
            }
        }
    }
    mdd
}

pub fn compute_metrics(
    returns: &[f64],
    bench_returns: &[f64],
    equity_usd: &[f64],
    start_usd_clp: f64,
    end_usd_clp: f64,
    turnover_annual: f64,
    total_fees_usd: f64,
    num_trials: usize,
    trial_sr_var_daily: f64,
) -> PerformanceMetrics {
    let sample_days = returns.len();
    let initial_usd = equity_usd.first().copied().unwrap_or(10_000.0);
    let final_usd = equity_usd.last().copied().unwrap_or(initial_usd);
    let (total_return_clp, fx_return_clp, asset_return_usd) =
        fx_attribution(initial_usd, final_usd, start_usd_clp, end_usd_clp);

    let years = (sample_days as f64 / TRADING_DAYS_PER_YEAR).max(1.0 / TRADING_DAYS_PER_YEAR);
    let cagr = if initial_usd > 0.0 && final_usd > 0.0 {
        (final_usd / initial_usd).powf(1.0 / years) - 1.0
    } else {
        -1.0
    };

    let daily_vol = std_dev(returns);
    let volatility = daily_vol * TRADING_DAYS_PER_YEAR.sqrt();
    let sharpe = annualized_sharpe(returns);

    let downside: Vec<f64> = returns.iter().copied().filter(|&r| r < 0.0).collect();
    let downside_dev = if downside.is_empty() {
        0.0
    } else {
        (downside.iter().map(|r| r * r).sum::<f64>() / returns.len().max(1) as f64).sqrt()
            * TRADING_DAYS_PER_YEAR.sqrt()
    };
    let sortino = if downside_dev > 1e-12 {
        (mean(returns) * TRADING_DAYS_PER_YEAR) / downside_dev
    } else {
        0.0
    };

    let mdd = max_drawdown(equity_usd);
    let calmar = if mdd.abs() > 1e-12 { cagr / mdd.abs() } else { 0.0 };

    // Historical VaR & CVaR at 95%
    let mut sorted_r = returns.to_vec();
    sorted_r.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx_95 = ((sorted_r.len() as f64) * 0.05).floor() as usize;
    let var_95 = sorted_r.get(idx_95).copied().unwrap_or(0.0);
    let cvar_95 = if idx_95 > 0 {
        mean(&sorted_r[..idx_95])
    } else {
        var_95
    };

    // Beta & annualized Jensen Alpha (risk-free = 0 for relative comparison)
    let n = returns.len().min(bench_returns.len());
    let (alpha, beta) = if n > 5 {
        let rm = mean(&bench_returns[..n]);
        let rp = mean(&returns[..n]);
        let mut cov = 0.0;
        let mut var_b = 0.0;
        for i in 0..n {
            let dr = returns[i] - rp;
            let db = bench_returns[i] - rm;
            cov += dr * db;
            var_b += db * db;
        }
        let b = if var_b > 1e-18 { cov / var_b } else { 0.0 };
        let a = (rp - b * rm) * TRADING_DAYS_PER_YEAR;
        (a, b)
    } else {
        (0.0, 0.0)
    };

    let bench_total = bench_returns.iter().fold(1.0, |acc, r| acc * (1.0 + r)) - 1.0;
    let excess_return_vs_bench = asset_return_usd - bench_total;

    let (skewness, kurtosis) = skewness_and_kurtosis(returns);
    let dsr = deflated_sharpe_ratio(returns, num_trials, trial_sr_var_daily);

    let _ = PI; // keep math clarity

    PerformanceMetrics {
        total_return: asset_return_usd,
        cagr,
        volatility,
        sharpe,
        sortino,
        calmar,
        max_drawdown: mdd,
        var_95,
        cvar_95,
        alpha,
        beta,
        excess_return_vs_bench,
        turnover_annual,
        total_fees_usd,
        total_return_clp,
        fx_return_clp,
        asset_return_usd,
        skewness,
        kurtosis,
        deflated_sharpe_ratio: dsr,
        sample_days,
        final_equity_usd: final_usd,
        final_equity_clp: final_usd * end_usd_clp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn norm_cdf_and_inv_roundtrip() {
        for p in [0.01, 0.05, 0.25, 0.5, 0.75, 0.95, 0.99] {
            let z = norm_inv(p);
            let p2 = norm_cdf(z);
            assert!((p - p2).abs() < 1e-5, "p={p}, z={z}, p2={p2}");
        }
    }

    #[test]
    fn dsr_penalizes_multiple_testing() {
        let mut r = Vec::new();
        for i in 0..252 {
            r.push(if i % 2 == 0 { 0.002 } else { -0.0008 });
        }
        let dsr_1 = deflated_sharpe_ratio(&r, 1, 0.0025);
        let dsr_50 = deflated_sharpe_ratio(&r, 50, 0.0025);
        assert!(dsr_1 > dsr_50, "DSR must decrease with more trials: {dsr_1} vs {dsr_50}");
    }

    #[test]
    fn pbo_detects_noise_vs_edge() {
        let t = 200;
        let mut edge = vec![0.003; t];
        let mut noise = Vec::with_capacity(t);
        for i in 0..t {
            edge[i] += ((i as f64) * 0.7).sin() * 0.001;
            noise.push(((i as f64) * 1.9).sin() * 0.01);
        }
        let pbo = probability_of_backtest_overfitting(&[edge, noise], 8);
        assert!(pbo <= 0.25, "Clear edge should have low PBO, got {pbo}");
    }

    #[test]
    fn fx_attribution_exact_identity() {
        let (r_clp, r_fx, r_usd) = fx_attribution(10_000.0, 11_000.0, 900.0, 990.0);
        assert!((r_usd - 0.10).abs() < 1e-9);
        assert!((r_fx - 0.10).abs() < 1e-9);
        assert!((r_clp - 0.21).abs() < 1e-9);
    }
}
