use crate::stats::std_dev;

/// Context passed strictly causally at rebalance step `t`.
/// `history_returns` contains ONLY past daily returns `[0..t]`. No future data exists here.
pub struct StrategyContext<'a> {
    pub history_returns: &'a [Vec<f64>],
    pub num_assets: usize,
    pub initial_weights: &'a [f64],
    pub current_weights: &'a [f64],
}

/// ACA-pluggable quantitative allocation strategy contract.
pub trait Strategy: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn family(&self) -> &'static str;
    fn description(&self) -> &'static str;
    /// Minimum number of historical periods needed before active rebalancing.
    fn warmup(&self) -> usize {
        20
    }
    /// Rebalance cadence in trading days (0 = never rebalance after initial allocation).
    fn rebalance_every(&self) -> usize {
        21
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64>;
}

/// Project arbitrary vector onto the long-only probability simplex (sum = 1, w_i >= 0).
pub fn project_simplex(v: &[f64]) -> Vec<f64> {
    let n = v.len();
    if n == 0 {
        return vec![];
    }
    let mut u: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if u.len() != n {
        return vec![1.0 / n as f64; n];
    }
    u.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let mut cssv = 0.0;
    let mut rho = 0usize;
    for (i, &val) in u.iter().enumerate() {
        cssv += val;
        let t = (cssv - 1.0) / (i + 1) as f64;
        if val - t > 0.0 {
            rho = i;
        }
    }
    let theta = (u[..=rho].iter().sum::<f64>() - 1.0) / (rho + 1) as f64;
    let w: Vec<f64> = v.iter().map(|&x| (x - theta).max(0.0)).collect();
    let s: f64 = w.iter().sum();
    if s > 1e-12 {
        w.into_iter().map(|x| x / s).collect()
    } else {
        vec![1.0 / n as f64; n]
    }
}

fn asset_col(history: &[Vec<f64>], j: usize, lookback: usize) -> Vec<f64> {
    let start = history.len().saturating_sub(lookback);
    history[start..].iter().map(|row| row[j]).collect()
}

// ── 1. Buy & Hold (Original Portfolio) ────────────────────────────────────────
pub struct BuyAndHold;

impl Strategy for BuyAndHold {
    fn id(&self) -> &'static str {
        "buy_and_hold"
    }
    fn name(&self) -> &'static str {
        "Buy & Hold (Original)"
    }
    fn family(&self) -> &'static str {
        "Passive Baseline"
    }
    fn description(&self) -> &'static str {
        "Holds the initial portfolio allocation permanently with zero discretionary rebalancing."
    }
    fn warmup(&self) -> usize {
        0
    }
    fn rebalance_every(&self) -> usize {
        0
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        project_simplex(ctx.current_weights)
    }
}

// ── 2. Constant Rebalanced Portfolio (CRP) ────────────────────────────────────
pub struct ConstantRebalanced;

impl Strategy for ConstantRebalanced {
    fn id(&self) -> &'static str {
        "crp_equal"
    }
    fn name(&self) -> &'static str {
        "Constant Rebalanced (CRP)"
    }
    fn family(&self) -> &'static str {
        "Rebalancing"
    }
    fn description(&self) -> &'static str {
        "Periodically rebalances back to equal weights across the universe to harvest volatility rebalancing premium."
    }
    fn warmup(&self) -> usize {
        1
    }
    fn rebalance_every(&self) -> usize {
        21
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        vec![1.0 / ctx.num_assets.max(1) as f64; ctx.num_assets]
    }
}

// ── 3. Thomas Cover Universal Portfolio (1991) ───────────────────────────────
/// Integrates over the simplex of constant-rebalanced portfolios (CRPs),
/// weighting each candidate portfolio proportional to its realized historical wealth.
/// Uses deterministic low-discrepancy simplex grid + Dirichlet-like samples for N assets.
pub struct UniversalPortfolioCover {
    pub num_samples: usize,
}

impl Default for UniversalPortfolioCover {
    fn default() -> Self {
        Self { num_samples: 120 }
    }
}

fn deterministic_simplex_candidates(n: usize, num_samples: usize) -> Vec<Vec<f64>> {
    let mut cands = Vec::with_capacity(num_samples + n + 1);
    // Corners (pure single-asset CRPs)
    for i in 0..n {
        let mut w = vec![0.0; n];
        w[i] = 1.0;
        cands.push(w);
    }
    // Equal weight center
    cands.push(vec![1.0 / n.max(1) as f64; n]);

    // Deterministic Halton-like quasi-random exponential draws -> uniform on simplex
    let primes = [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53];
    for s in 1..=num_samples {
        let mut raw = Vec::with_capacity(n);
        let mut sum = 0.0;
        for j in 0..n {
            let base = primes[j % primes.len()];
            let mut f = 1.0;
            let mut r = 0.0;
            let mut i = (s + j * 17) as u64;
            while i > 0 {
                f /= base as f64;
                r += f * (i % base) as f64;
                i /= base;
            }
            let u = r.clamp(1e-4, 1.0 - 1e-4);
            let exp_draw = -u.ln();
            raw.push(exp_draw);
            sum += exp_draw;
        }
        if sum > 0.0 {
            for x in &mut raw {
                *x /= sum;
            }
            cands.push(raw);
        }
    }
    cands
}

impl Strategy for UniversalPortfolioCover {
    fn id(&self) -> &'static str {
        "cover_universal"
    }
    fn name(&self) -> &'static str {
        "Thomas Cover Universal Portfolio"
    }
    fn family(&self) -> &'static str {
        "Universal Portfolios"
    }
    fn description(&self) -> &'static str {
        "Cover (1991) wealth-weighted integral over the simplex of constant-rebalanced portfolios (strictly causal)."
    }
    fn warmup(&self) -> usize {
        10
    }
    fn rebalance_every(&self) -> usize {
        5
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        if n <= 1 {
            return vec![1.0; n];
        }
        let cands = deterministic_simplex_candidates(n, self.num_samples);
        let mut log_wealths = vec![0.0; cands.len()];

        for day in ctx.history_returns {
            for (k, w) in cands.iter().enumerate() {
                let r_p: f64 = w.iter().zip(day.iter()).map(|(wj, rj)| wj * rj).sum();
                let gross = (1.0 + r_p).max(1e-6);
                log_wealths[k] += gross.ln();
            }
        }

        // Numerically stable softmax over log-wealths
        let max_lw = log_wealths.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut out = vec![0.0; n];
        let mut total_w = 0.0;
        for (k, w) in cands.iter().enumerate() {
            let weight = (log_wealths[k] - max_lw).exp();
            total_w += weight;
            for j in 0..n {
                out[j] += weight * w[j];
            }
        }
        if total_w > 0.0 {
            for x in &mut out {
                *x /= total_w;
            }
        }
        project_simplex(&out)
    }
}

// ── 4. Exponentiated Gradient (Helmbold et al. 1998) ─────────────────────────
pub struct ExponentiatedGradient {
    pub eta: f64,
}

impl Default for ExponentiatedGradient {
    fn default() -> Self {
        Self { eta: 0.08 }
    }
}

impl Strategy for ExponentiatedGradient {
    fn id(&self) -> &'static str {
        "exponentiated_gradient"
    }
    fn name(&self) -> &'static str {
        "Exponentiated Gradient (EG)"
    }
    fn family(&self) -> &'static str {
        "Universal Portfolios"
    }
    fn description(&self) -> &'static str {
        "Helmbold et al. (1998) multiplicative-update online universal portfolio with O(N) adaptation."
    }
    fn warmup(&self) -> usize {
        5
    }
    fn rebalance_every(&self) -> usize {
        5
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        if n <= 1 {
            return vec![1.0; n];
        }
        let mut w = vec![1.0 / n as f64; n];
        for day in ctx.history_returns {
            let x: Vec<f64> = day.iter().map(|r| (1.0 + r).max(0.01)).collect();
            let port_gross: f64 = w.iter().zip(x.iter()).map(|(wj, xj)| wj * xj).sum::<f64>().max(1e-6);
            let mut sum = 0.0;
            for j in 0..n {
                w[j] *= (self.eta * x[j] / port_gross).exp();
                sum += w[j];
            }
            if sum > 0.0 && sum.is_finite() {
                for wj in &mut w {
                    *wj /= sum;
                }
            } else {
                w = vec![1.0 / n as f64; n];
            }
        }
        project_simplex(&w)
    }
}

// ── 5. Markowitz Minimum-Variance (1952, with diagonal shrinkage) ────────────
pub struct MarkowitzMinVar;

impl Strategy for MarkowitzMinVar {
    fn id(&self) -> &'static str {
        "markowitz_min_var"
    }
    fn name(&self) -> &'static str {
        "Markowitz Min-Variance (Shrinkage)"
    }
    fn family(&self) -> &'static str {
        "Modern Portfolio Theory"
    }
    fn description(&self) -> &'static str {
        "Projected gradient descent minimum-variance portfolio (Markowitz 1952) with 30% diagonal covariance shrinkage."
    }
    fn warmup(&self) -> usize {
        60
    }
    fn rebalance_every(&self) -> usize {
        21
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        if n <= 1 || ctx.history_returns.len() < 20 {
            return vec![1.0 / n.max(1) as f64; n];
        }
        let start = ctx.history_returns.len().saturating_sub(126);
        let slice = &ctx.history_returns[start..];
        let t = slice.len() as f64;
        let means: Vec<f64> = (0..n)
            .map(|j| slice.iter().map(|r| r[j]).sum::<f64>() / t)
            .collect();

        let mut cov = vec![vec![0.0; n]; n];
        for i in 0..n {
            for j in 0..n {
                let c = slice
                    .iter()
                    .map(|r| (r[i] - means[i]) * (r[j] - means[j]))
                    .sum::<f64>()
                    / (t - 1.0).max(1.0);
                cov[i][j] = c;
            }
        }
        // Shrinkage toward diagonal (Ledoit-Wolf style stabilization)
        let shrinkage = 0.30;
        for i in 0..n {
            for j in 0..n {
                if i != j {
                    cov[i][j] *= 1.0 - shrinkage;
                } else {
                    cov[i][j] = cov[i][j].max(1e-7);
                }
            }
        }

        let mut w = vec![1.0 / n as f64; n];
        let step = 50.0;
        for _ in 0..120 {
            let mut grad = vec![0.0; n];
            for i in 0..n {
                for j in 0..n {
                    grad[i] += 2.0 * cov[i][j] * w[j];
                }
            }
            let next: Vec<f64> = w.iter().zip(grad.iter()).map(|(wi, gi)| wi - step * gi).collect();
            w = project_simplex(&next);
        }
        w
    }
}

// ── 6. Risk Parity (Inverse Volatility) ──────────────────────────────────────
pub struct RiskParity;

impl Strategy for RiskParity {
    fn id(&self) -> &'static str {
        "risk_parity"
    }
    fn name(&self) -> &'static str {
        "Risk Parity (Inverse Vol)"
    }
    fn family(&self) -> &'static str {
        "Risk Allocation"
    }
    fn description(&self) -> &'static str {
        "Weights assets inversely proportional to their trailing 63-day volatility for balanced risk contribution."
    }
    fn warmup(&self) -> usize {
        30
    }
    fn rebalance_every(&self) -> usize {
        21
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        let mut inv_vol = vec![0.0; n];
        let mut sum = 0.0;
        for j in 0..n {
            let col = asset_col(ctx.history_returns, j, 63);
            let vol = std_dev(&col).max(1e-4);
            inv_vol[j] = 1.0 / vol;
            sum += inv_vol[j];
        }
        if sum > 0.0 {
            inv_vol.into_iter().map(|v| v / sum).collect()
        } else {
            vec![1.0 / n.max(1) as f64; n]
        }
    }
}

// ── 7. Time-Series Momentum (Asness, Moskowitz & Pedersen 2013) ──────────────
pub struct MomentumTrend;

impl Strategy for MomentumTrend {
    fn id(&self) -> &'static str {
        "momentum_trend"
    }
    fn name(&self) -> &'static str {
        "Momentum & Trend (126d)"
    }
    fn family(&self) -> &'static str {
        "Momentum & Trend"
    }
    fn description(&self) -> &'static str {
        "Allocates to assets with positive trailing 126-day volatility-scaled momentum (Asness et al. 2013)."
    }
    fn warmup(&self) -> usize {
        63
    }
    fn rebalance_every(&self) -> usize {
        21
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        let mut scores = vec![0.0; n];
        for j in 0..n {
            let col = asset_col(ctx.history_returns, j, 126);
            let cum_ret = col.iter().fold(1.0, |acc, r| acc * (1.0 + r)) - 1.0;
            let vol = std_dev(&col).max(1e-4);
            scores[j] = (cum_ret / vol).max(0.0);
        }
        let sum: f64 = scores.iter().sum();
        if sum > 1e-9 {
            scores.into_iter().map(|s| s / sum).collect()
        } else {
            // Defensive fallback to inverse volatility
            RiskParity.target_weights(ctx)
        }
    }
}

// ── 8. Statistical Mean Reversion (Short-Horizon Contrarian) ─────────────────
pub struct MeanReversion;

impl Strategy for MeanReversion {
    fn id(&self) -> &'static str {
        "mean_reversion"
    }
    fn name(&self) -> &'static str {
        "Statistical Mean Reversion (20d)"
    }
    fn family(&self) -> &'static str {
        "Mean Reversion"
    }
    fn description(&self) -> &'static str {
        "Contrarian allocation favoring assets trading below their recent 20-day return z-score."
    }
    fn warmup(&self) -> usize {
        25
    }
    fn rebalance_every(&self) -> usize {
        10
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        let mut scores = vec![0.0; n];
        for j in 0..n {
            let col = asset_col(ctx.history_returns, j, 20);
            let recent_cum = col.iter().fold(1.0, |acc, r| acc * (1.0 + r)) - 1.0;
            let vol = std_dev(&col).max(1e-4);
            let z = recent_cum / (vol * (col.len() as f64).sqrt().max(1.0));
            // Contrarian softmax weight: lower z gets higher weight
            scores[j] = (-z.clamp(-3.0, 3.0)).exp();
        }
        let sum: f64 = scores.iter().sum();
        if sum > 1e-9 {
            scores.into_iter().map(|s| s / sum).collect()
        } else {
            vec![1.0 / n.max(1) as f64; n]
        }
    }
}

// ── 9. Regime-Switching Adaptive Meta-Strategy (Guidolin & Timmermann 2007) ──
/// Combines Momentum, Risk Parity, Mean Reversion, and Cover Universal dynamically
/// based on detected trailing volatility and trend regime.
pub struct RegimeSwitchingAdaptive;

impl Strategy for RegimeSwitchingAdaptive {
    fn id(&self) -> &'static str {
        "regime_adaptive"
    }
    fn name(&self) -> &'static str {
        "Adaptive Regime-Switching Ensemble"
    }
    fn family(&self) -> &'static str {
        "Adaptive Meta-Strategy"
    }
    fn description(&self) -> &'static str {
        "Combines Momentum, Risk Parity, Mean Reversion, and Cover Universal using volatility/trend regime detection (Guidolin & Timmermann 2007)."
    }
    fn warmup(&self) -> usize {
        63
    }
    fn rebalance_every(&self) -> usize {
        15
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        // Equal-weight market proxy series for regime detection
        let eq_ret: Vec<f64> = ctx
            .history_returns
            .iter()
            .map(|row| row.iter().sum::<f64>() / n.max(1) as f64)
            .collect();
        let long_vol = std_dev(&eq_ret[eq_ret.len().saturating_sub(126)..]) * 252.0f64.sqrt();
        let short_vol = std_dev(&eq_ret[eq_ret.len().saturating_sub(21)..]) * 252.0f64.sqrt();
        let trend_63 = eq_ret[eq_ret.len().saturating_sub(63)..]
            .iter()
            .fold(1.0, |acc, r| acc * (1.0 + r))
            - 1.0;

        // Regime mixing weights: [momentum, risk_parity, mean_rev, cover_universal]
        let (wm, wr, wmr, wc) = if short_vol > long_vol * 1.25 && short_vol > 0.20 {
            // High-volatility stress regime -> emphasize Risk Parity & Cover
            (0.10, 0.55, 0.15, 0.20)
        } else if trend_63 > 0.04 {
            // Clear uptrend regime -> emphasize Momentum & Cover
            (0.45, 0.20, 0.05, 0.30)
        } else {
            // Range-bound regime -> balanced ensemble with Mean Reversion
            (0.15, 0.30, 0.25, 0.30)
        };

        let w_mom = MomentumTrend.target_weights(ctx);
        let w_rp = RiskParity.target_weights(ctx);
        let w_mr = MeanReversion.target_weights(ctx);
        let w_cov = UniversalPortfolioCover { num_samples: 60 }.target_weights(ctx);

        let mut out = vec![0.0; n];
        for j in 0..n {
            out[j] = wm * w_mom[j] + wr * w_rp[j] + wmr * w_mr[j] + wc * w_cov[j];
        }
        project_simplex(&out)
    }
}

pub fn all_strategies() -> Vec<Box<dyn Strategy>> {
    vec![
        Box::new(BuyAndHold),
        Box::new(ConstantRebalanced),
        Box::new(UniversalPortfolioCover::default()),
        Box::new(ExponentiatedGradient::default()),
        Box::new(MarkowitzMinVar),
        Box::new(RiskParity),
        Box::new(MomentumTrend),
        Box::new(MeanReversion),
        Box::new(RegimeSwitchingAdaptive),
    ]
}
