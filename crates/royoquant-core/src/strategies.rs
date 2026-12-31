use crate::stats::std_dev;
use chrono::{Datelike, NaiveDate};
use serde_json::Value;
use std::collections::HashMap;

/// Context passed strictly causally at rebalance step `t`.
/// `history_returns` contains ONLY past daily returns `[0..cutoff]`. No future data exists here.
pub struct StrategyContext<'a> {
    pub history_returns: &'a [Vec<f64>],
    pub num_assets: usize,
    pub initial_weights: &'a [f64],
    pub current_weights: &'a [f64],
    /// Asset symbols aligned with every weight and return vector.
    pub symbols: &'a [String],
    /// Calendar date of the LAST price the strategy is allowed to observe (information cutoff).
    pub as_of: Option<NaiveDate>,
    /// Trading days between the information cutoff and execution close (0 = same close, 1 = next close).
    pub execution_lag: usize,
}

/// ACA-pluggable quantitative allocation strategy contract.
pub trait Strategy: Send + Sync {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn family(&self) -> &str;
    fn description(&self) -> &str;
    /// Minimum number of historical periods needed before active rebalancing.
    fn warmup(&self) -> usize {
        20
    }
    /// Rebalance cadence in trading days (0 = never rebalance after initial allocation).
    fn rebalance_every(&self) -> usize {
        21
    }
    /// When true, weights may sum to <= 1.0; the remainder `1 - sum(w)` is held as cash (0% return, no fee).
    fn allows_cash(&self) -> bool {
        false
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
    fn id(&self) -> &str {
        "buy_and_hold"
    }
    fn name(&self) -> &str {
        "Buy & Hold (Original)"
    }
    fn family(&self) -> &str {
        "Passive Baseline"
    }
    fn description(&self) -> &str {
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
    fn id(&self) -> &str {
        "crp_equal"
    }
    fn name(&self) -> &str {
        "Constant Rebalanced (CRP)"
    }
    fn family(&self) -> &str {
        "Rebalancing"
    }
    fn description(&self) -> &str {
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
    fn id(&self) -> &str {
        "cover_universal"
    }
    fn name(&self) -> &str {
        "Thomas Cover Universal Portfolio"
    }
    fn family(&self) -> &str {
        "Universal Portfolios"
    }
    fn description(&self) -> &str {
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
    fn id(&self) -> &str {
        "exponentiated_gradient"
    }
    fn name(&self) -> &str {
        "Exponentiated Gradient (EG)"
    }
    fn family(&self) -> &str {
        "Universal Portfolios"
    }
    fn description(&self) -> &str {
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
    fn id(&self) -> &str {
        "markowitz_min_var"
    }
    fn name(&self) -> &str {
        "Markowitz Min-Variance (Shrinkage)"
    }
    fn family(&self) -> &str {
        "Modern Portfolio Theory"
    }
    fn description(&self) -> &str {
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
    fn id(&self) -> &str {
        "risk_parity"
    }
    fn name(&self) -> &str {
        "Risk Parity (Inverse Vol)"
    }
    fn family(&self) -> &str {
        "Risk Allocation"
    }
    fn description(&self) -> &str {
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
    fn id(&self) -> &str {
        "momentum_trend"
    }
    fn name(&self) -> &str {
        "Momentum & Trend (126d)"
    }
    fn family(&self) -> &str {
        "Momentum & Trend"
    }
    fn description(&self) -> &str {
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
    fn id(&self) -> &str {
        "mean_reversion"
    }
    fn name(&self) -> &str {
        "Statistical Mean Reversion (20d)"
    }
    fn family(&self) -> &str {
        "Mean Reversion"
    }
    fn description(&self) -> &str {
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
    fn id(&self) -> &str {
        "regime_adaptive"
    }
    fn name(&self) -> &str {
        "Adaptive Regime-Switching Ensemble"
    }
    fn family(&self) -> &str {
        "Adaptive Meta-Strategy"
    }
    fn description(&self) -> &str {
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

fn find_symbol(symbols: &[String], target: &str) -> Option<usize> {
    symbols.iter().position(|s| s.eq_ignore_ascii_case(target))
}

fn cumulative_index(history: &[Vec<f64>], j: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(history.len() + 1);
    let mut p = 1.0;
    out.push(p);
    for row in history {
        if let Some(&r) = row.get(j) {
            p *= (1.0 + r).max(1e-6);
        }
        out.push(p);
    }
    out
}

// ── 10. Fixed Mix (e.g. 60/40 SPY/IEF) ───────────────────────────────────────
pub struct FixedMix {
    pub id_str: String,
    pub label: String,
    pub weights_by_symbol: HashMap<String, f64>,
}

impl Strategy for FixedMix {
    fn id(&self) -> &str {
        &self.id_str
    }
    fn name(&self) -> &str {
        &self.label
    }
    fn family(&self) -> &str {
        "Passive Baseline"
    }
    fn description(&self) -> &str {
        "Monthly rebalanced fixed-weight allocation (e.g., classic 60/40 equities/bonds)."
    }
    fn warmup(&self) -> usize {
        1
    }
    fn rebalance_every(&self) -> usize {
        21
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let mut w = vec![0.0; ctx.num_assets];
        for (j, sym) in ctx.symbols.iter().enumerate() {
            if let Some(&target) = self.weights_by_symbol.get(&sym.to_uppercase()) {
                w[j] = target.max(0.0);
            }
        }
        let s: f64 = w.iter().sum();
        if s > 1e-12 {
            w.into_iter().map(|x| x / s).collect()
        } else {
            vec![1.0 / ctx.num_assets.max(1) as f64; ctx.num_assets]
        }
    }
}

// ── 11. SMA Trend Filter / GTAA (Faber 2007) ─────────────────────────────────
pub struct SmaTrendFilter {
    pub sma_days: usize,
}

impl Default for SmaTrendFilter {
    fn default() -> Self {
        Self { sma_days: 210 }
    }
}

impl Strategy for SmaTrendFilter {
    fn id(&self) -> &str {
        "sma_trend_filter"
    }
    fn name(&self) -> &str {
        "SMA Trend Filter (Faber GTAA)"
    }
    fn family(&self) -> &str {
        "Trend Following"
    }
    fn description(&self) -> &str {
        "Holds equal slices of assets trading above their trailing N-day simple moving average; moves inactive slices to cash (Faber 2007)."
    }
    fn warmup(&self) -> usize {
        self.sma_days.max(20)
    }
    fn rebalance_every(&self) -> usize {
        21
    }
    fn allows_cash(&self) -> bool {
        true
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        if n == 0 {
            return vec![];
        }
        let slice_w = 1.0 / n as f64;
        let mut w = vec![0.0; n];
        for j in 0..n {
            let px = cumulative_index(ctx.history_returns, j);
            if px.len() <= self.sma_days {
                continue;
            }
            let last = *px.last().unwrap();
            let window = &px[px.len() - self.sma_days..];
            let sma = window.iter().sum::<f64>() / window.len() as f64;
            if last > sma {
                w[j] = slice_w;
            }
        }
        w
    }
}

// ── 12. Dual Momentum (Antonacci 2014) ───────────────────────────────────────
pub struct DualMomentum {
    pub lookback_days: usize,
    pub risk_assets: Vec<String>,
    pub safe_asset: String,
}

impl Strategy for DualMomentum {
    fn id(&self) -> &str {
        "dual_momentum"
    }
    fn name(&self) -> &str {
        "Dual Momentum (Antonacci)"
    }
    fn family(&self) -> &str {
        "Momentum & Trend"
    }
    fn description(&self) -> &str {
        "Picks the best-performing risk asset over the lookback window; rotates to the safe asset if absolute momentum is negative."
    }
    fn warmup(&self) -> usize {
        self.lookback_days.min(63).max(20)
    }
    fn rebalance_every(&self) -> usize {
        21
    }
    fn allows_cash(&self) -> bool {
        true
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        let mut w = vec![0.0; n];
        if ctx.history_returns.len() < self.lookback_days.min(63) {
            return w;
        }
        let mut best: Option<(usize, f64)> = None;
        for sym in &self.risk_assets {
            if let Some(j) = find_symbol(ctx.symbols, sym) {
                let col = asset_col(ctx.history_returns, j, self.lookback_days);
                let ret = col.iter().fold(1.0, |acc, r| acc * (1.0 + r)) - 1.0;
                if best.map(|(_, b)| ret > b).unwrap_or(true) {
                    best = Some((j, ret));
                }
            }
        }
        match best {
            Some((j, r)) if r > 0.0 => w[j] = 1.0,
            _ => {
                if let Some(safe_j) = find_symbol(ctx.symbols, &self.safe_asset) {
                    w[safe_j] = 1.0;
                }
                // else remain in cash (all zeros)
            }
        }
        w
    }
}

// ── 13. Volatility Targeting (Moreira & Muir 2017) ───────────────────────────
pub struct VolatilityTarget {
    pub asset: String,
    pub target_vol: f64,
    pub vol_lookback_days: usize,
    pub max_exposure: f64,
}

impl Strategy for VolatilityTarget {
    fn id(&self) -> &str {
        "volatility_target"
    }
    fn name(&self) -> &str {
        "Volatility Targeting"
    }
    fn family(&self) -> &str {
        "Risk Allocation"
    }
    fn description(&self) -> &str {
        "Scales exposure to a target asset inversely with realized volatility to maintain steadier portfolio risk; excess stays in cash."
    }
    fn warmup(&self) -> usize {
        self.vol_lookback_days.max(10)
    }
    fn rebalance_every(&self) -> usize {
        5
    }
    fn allows_cash(&self) -> bool {
        true
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let mut w = vec![0.0; ctx.num_assets];
        let j = find_symbol(ctx.symbols, &self.asset).unwrap_or(0);
        if j >= ctx.num_assets {
            return w;
        }
        let col = asset_col(ctx.history_returns, j, self.vol_lookback_days);
        let ann_vol = (std_dev(&col) * 252.0f64.sqrt()).max(1e-4);
        let exposure = (self.target_vol / ann_vol).clamp(0.0, self.max_exposure.min(1.0));
        w[j] = exposure;
        w
    }
}

// ── 14. Time-Series Momentum Volatility-Scaled (MOP 2012, Long-Only) ─────────
pub struct TsmomVolScaled {
    pub lookback_days: usize,
    pub vol_lookback_days: usize,
    pub target_vol_per_asset: f64,
    pub max_gross: f64,
}

impl Strategy for TsmomVolScaled {
    fn id(&self) -> &str {
        "tsmom_vol_scaled"
    }
    fn name(&self) -> &str {
        "Time-Series Momentum (Vol-Scaled, Long-Only)"
    }
    fn family(&self) -> &str {
        "Trend Following"
    }
    fn description(&self) -> &str {
        "Long-only adaptation of Moskowitz, Ooi & Pedersen (2012): sizes assets with positive trailing return inversely to volatility, capped at max gross exposure."
    }
    fn warmup(&self) -> usize {
        self.lookback_days.min(63).max(20)
    }
    fn rebalance_every(&self) -> usize {
        21
    }
    fn allows_cash(&self) -> bool {
        true
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let n = ctx.num_assets;
        let mut w = vec![0.0; n];
        if n == 0 {
            return w;
        }
        let mut total = 0.0;
        for j in 0..n {
            let mom_col = asset_col(ctx.history_returns, j, self.lookback_days);
            let cum_ret = mom_col.iter().fold(1.0, |acc, r| acc * (1.0 + r)) - 1.0;
            if cum_ret > 0.0 {
                let vol_col = asset_col(ctx.history_returns, j, self.vol_lookback_days);
                let ann_vol = (std_dev(&vol_col) * 252.0f64.sqrt()).max(1e-4);
                let raw = (self.target_vol_per_asset / ann_vol) / n as f64;
                w[j] = raw.max(0.0);
                total += w[j];
            }
        }
        let cap = self.max_gross.min(1.0);
        if total > cap && total > 1e-12 {
            let scale = cap / total;
            for x in &mut w {
                *x *= scale;
            }
        }
        w
    }
}

// ── 15. Seasonal Halloween / Sell in May (Bouman & Jacobsen 2002) ────────────
pub struct SeasonalHalloween {
    pub risk_asset: String,
    pub safe_asset: String,
}

impl Strategy for SeasonalHalloween {
    fn id(&self) -> &str {
        "seasonal_halloween"
    }
    fn name(&self) -> &str {
        "Halloween Effect (Sell in May)"
    }
    fn family(&self) -> &str {
        "Calendar / Seasonal"
    }
    fn description(&self) -> &str {
        "Holds the risk asset November through April and rotates to the safe asset May through October (educational seasonal benchmark)."
    }
    fn warmup(&self) -> usize {
        1
    }
    fn rebalance_every(&self) -> usize {
        1
    }
    fn allows_cash(&self) -> bool {
        true
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let mut w = vec![0.0; ctx.num_assets];
        let month = ctx.as_of.map(|d| d.month()).unwrap_or(1);
        let in_winter = month >= 11 || month <= 4;
        if in_winter {
            if let Some(j) = find_symbol(ctx.symbols, &self.risk_asset) {
                w[j] = 1.0;
            }
        } else if let Some(j) = find_symbol(ctx.symbols, &self.safe_asset) {
            w[j] = 1.0;
        }
        w
    }
}

// ── 16. Turn of the Month (Causal calendar proxy) ────────────────────────────
pub struct TurnOfMonth {
    pub asset: String,
    pub days_before: u32,
    pub days_after: u32,
}

impl Strategy for TurnOfMonth {
    fn id(&self) -> &str {
        "turn_of_month"
    }
    fn name(&self) -> &str {
        "Turn of the Month (Causal Proxy)"
    }
    fn family(&self) -> &str {
        "Calendar / Seasonal"
    }
    fn description(&self) -> &str {
        "Holds the target asset only around the turn of the month using a strictly causal calendar-day rule (no future holiday lookahead); otherwise cash."
    }
    fn warmup(&self) -> usize {
        1
    }
    fn rebalance_every(&self) -> usize {
        1
    }
    fn allows_cash(&self) -> bool {
        true
    }
    fn target_weights(&self, ctx: &StrategyContext<'_>) -> Vec<f64> {
        let mut w = vec![0.0; ctx.num_assets];
        let Some(date) = ctx.as_of else {
            return w;
        };
        let day = date.day();
        // Causal month-length calculation from current year/month only
        let next_month_first = if date.month() == 12 {
            NaiveDate::from_ymd_opt(date.year() + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(date.year(), date.month() + 1, 1)
        };
        let days_in_month = next_month_first
            .and_then(|d| d.pred_opt())
            .map(|d| d.day())
            .unwrap_or(30);
        let in_window = day >= days_in_month.saturating_sub(self.days_before.saturating_add(1))
            || day <= self.days_after.saturating_add(1);
        if in_window {
            let j = find_symbol(ctx.symbols, &self.asset).unwrap_or(0);
            if j < ctx.num_assets {
                w[j] = 1.0;
            }
        }
        w
    }
}

/// Complete list of strategy IDs registered in the ACA Rust factory.
pub fn known_strategy_ids() -> Vec<&'static str> {
    vec![
        "buy_and_hold",
        "crp_equal",
        "cover_universal",
        "exponentiated_gradient",
        "markowitz_min_var",
        "risk_parity",
        "momentum_trend",
        "mean_reversion",
        "regime_adaptive",
        "fixed_mix",
        "sma_trend_filter",
        "dual_momentum",
        "volatility_target",
        "tsmom_vol_scaled",
        "seasonal_halloween",
        "turn_of_month",
    ]
}

/// ACA strategy factory: instantiate any registered strategy with JSON parameters.
pub fn build_strategy(id: &str, params: &Value) -> Result<Box<dyn Strategy>, String> {
    match id {
        "buy_and_hold" => Ok(Box::new(BuyAndHold)),
        "crp_equal" => Ok(Box::new(ConstantRebalanced)),
        "cover_universal" => Ok(Box::new(UniversalPortfolioCover::default())),
        "exponentiated_gradient" => Ok(Box::new(ExponentiatedGradient::default())),
        "markowitz_min_var" => Ok(Box::new(MarkowitzMinVar)),
        "risk_parity" => Ok(Box::new(RiskParity)),
        "momentum_trend" => Ok(Box::new(MomentumTrend)),
        "mean_reversion" => Ok(Box::new(MeanReversion)),
        "regime_adaptive" => Ok(Box::new(RegimeSwitchingAdaptive)),
        "fixed_mix" => {
            let mut weights_by_symbol = HashMap::new();
            if let Some(obj) = params.get("weights").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(w) = v.as_f64() {
                        weights_by_symbol.insert(k.to_uppercase(), w);
                    }
                }
            }
            if weights_by_symbol.is_empty() {
                weights_by_symbol.insert("SPY".to_string(), 0.6);
                weights_by_symbol.insert("IEF".to_string(), 0.4);
            }
            Ok(Box::new(FixedMix {
                id_str: "fixed_mix".to_string(),
                label: "Fixed Mix (e.g. 60/40)".to_string(),
                weights_by_symbol,
            }))
        }
        "sma_trend_filter" => {
            let sma_days = params
                .get("sma_days")
                .and_then(|v| v.as_u64())
                .unwrap_or(210) as usize;
            Ok(Box::new(SmaTrendFilter { sma_days }))
        }
        "dual_momentum" => {
            let lookback_days = params
                .get("lookback_days")
                .and_then(|v| v.as_u64())
                .unwrap_or(252) as usize;
            let risk_assets = params
                .get("risk_assets")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .filter(|v: &Vec<String>| !v.is_empty())
                .unwrap_or_else(|| vec!["SPY".to_string(), "EFA".to_string()]);
            let safe_asset = params
                .get("safe_asset")
                .and_then(|v| v.as_str())
                .unwrap_or("IEF")
                .to_string();
            Ok(Box::new(DualMomentum {
                lookback_days,
                risk_assets,
                safe_asset,
            }))
        }
        "volatility_target" => {
            let asset = params
                .get("asset")
                .and_then(|v| v.as_str())
                .unwrap_or("SPY")
                .to_string();
            let target_vol = params
                .get("target_vol")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.12)
                .clamp(0.02, 0.60);
            let vol_lookback_days = params
                .get("vol_lookback_days")
                .and_then(|v| v.as_u64())
                .unwrap_or(21) as usize;
            let max_exposure = params
                .get("max_exposure")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
            Ok(Box::new(VolatilityTarget {
                asset,
                target_vol,
                vol_lookback_days,
                max_exposure,
            }))
        }
        "tsmom_vol_scaled" => {
            let lookback_days = params
                .get("lookback_days")
                .and_then(|v| v.as_u64())
                .unwrap_or(252) as usize;
            let vol_lookback_days = params
                .get("vol_lookback_days")
                .and_then(|v| v.as_u64())
                .unwrap_or(63) as usize;
            let target_vol_per_asset = params
                .get("target_vol_per_asset")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.10)
                .clamp(0.02, 0.60);
            let max_gross = params
                .get("max_gross")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
            Ok(Box::new(TsmomVolScaled {
                lookback_days,
                vol_lookback_days,
                target_vol_per_asset,
                max_gross,
            }))
        }
        "seasonal_halloween" => {
            let risk_asset = params
                .get("risk_asset")
                .and_then(|v| v.as_str())
                .unwrap_or("SPY")
                .to_string();
            let safe_asset = params
                .get("safe_asset")
                .and_then(|v| v.as_str())
                .unwrap_or("IEF")
                .to_string();
            Ok(Box::new(SeasonalHalloween {
                risk_asset,
                safe_asset,
            }))
        }
        "turn_of_month" => {
            let asset = params
                .get("asset")
                .and_then(|v| v.as_str())
                .unwrap_or("SPY")
                .to_string();
            let days_before = params
                .get("days_before")
                .and_then(|v| v.as_u64())
                .unwrap_or(1) as u32;
            let days_after = params
                .get("days_after")
                .and_then(|v| v.as_u64())
                .unwrap_or(3) as u32;
            Ok(Box::new(TurnOfMonth {
                asset,
                days_before,
                days_after,
            }))
        }
        other => Err(format!("Unknown strategy id: '{other}'")),
    }
}
