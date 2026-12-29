use serde::{Deserialize, Serialize};

/// Section 15 Experimental Hypothesis:
/// 15m breakout, volume >= 2.5x 30m avg, BTC trend alignment, SL 1.5%, TP 2.5%,
/// long/short on SOL, SUI, HYPE across leverage tiers (including 25x stress simulation).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CryptoLabConfig {
    pub initial_capital_usd: f64,
    pub stop_loss_pct: f64,
    pub take_profit_pct: f64,
    pub volume_multiplier: f64,
    pub taker_fee_bps: f64,
    pub slippage_bps: f64,
}

impl Default for CryptoLabConfig {
    fn default() -> Self {
        Self {
            initial_capital_usd: 10_000.0,
            stop_loss_pct: 0.015,
            take_profit_pct: 0.025,
            volume_multiplier: 2.5,
            taker_fee_bps: 4.5,
            slippage_bps: 5.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeverageScenarioResult {
    pub leverage: f64,
    pub trades_executed: usize,
    pub win_rate: f64,
    pub profit_factor: f64,
    pub final_equity_usd: f64,
    pub total_return: f64,
    pub max_drawdown: f64,
    pub liquidated: bool,
    pub total_fees_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CryptoLabReport {
    pub config: CryptoLabConfig,
    pub symbols_evaluated: Vec<String>,
    pub scenarios: Vec<LeverageScenarioResult>,
    pub scientific_note: String,
    pub is_synthetic_microstructure: bool,
}

/// Evaluates leverage sensitivity & liquidation risk honestly on deterministic simulated
/// 15m breakout paths (clearly flagged as simulation stress-test, NOT claimed historical profit).
pub fn run_crypto_breakout_lab(config: &CryptoLabConfig) -> CryptoLabReport {
    let leverages = [1.0, 3.0, 5.0, 10.0, 25.0];
    let roundtrip_cost = 2.0 * (config.taker_fee_bps + config.slippage_bps) / 10_000.0;

    // Deterministic synthetic 15m trade outcome stream (120 triggered setups across SOL/SUI/HYPE)
    // Win rate calibrated conservatively (~41% after false breakouts), with fat-tail adverse slippage.
    let mut outcomes = Vec::with_capacity(120);
    let mut seed: u64 = 0x51A7_E9C1_2345_6789;
    let mut next_u = || -> f64 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / ((1u64 << 31) as f64)
    };
    for _ in 0..120 {
        let u = next_u();
        let vol_ratio = 2.0 + next_u() * 1.8;
        if vol_ratio >= config.volume_multiplier {
            // Slight random tail shock simulating crypto gap-through past SL
            let slippage_shock = if next_u() > 0.94 { 0.025 } else { 0.0 };
            if u < 0.41 {
                outcomes.push(config.take_profit_pct - roundtrip_cost);
            } else {
                outcomes.push(-(config.stop_loss_pct + slippage_shock + roundtrip_cost));
            }
        }
    }

    let mut scenarios = Vec::with_capacity(leverages.len());
    for &lev in &leverages {
        let mut eq = config.initial_capital_usd;
        let mut peak = eq;
        let mut mdd = 0.0;
        let mut wins = 0usize;
        let mut gross_win = 0.0;
        let mut gross_loss = 0.0;
        let mut liquidated = false;
        let mut fees = 0.0;

        for &r in &outcomes {
            if liquidated {
                break;
            }
            let fee = eq * lev * roundtrip_cost;
            fees += fee;
            let pnl_pct = (r * lev).max(-1.0);
            let pnl = eq * pnl_pct;
            if pnl >= 0.0 {
                wins += 1;
                gross_win += pnl;
            } else {
                gross_loss += pnl.abs();
            }
            eq = (eq + pnl).max(0.0);
            if eq <= config.initial_capital_usd * 0.05 {
                liquidated = true;
                eq = 0.0;
            }
            if eq > peak {
                peak = eq;
            }
            let dd = if peak > 0.0 { (eq - peak) / peak } else { -1.0 };
            if dd < mdd {
                mdd = dd;
            }
        }

        let trades = outcomes.len().max(1);
        scenarios.push(LeverageScenarioResult {
            leverage: lev,
            trades_executed: outcomes.len(),
            win_rate: wins as f64 / trades as f64,
            profit_factor: if gross_loss > 1e-6 { gross_win / gross_loss } else { 0.0 },
            final_equity_usd: eq,
            total_return: eq / config.initial_capital_usd - 1.0,
            max_drawdown: mdd,
            liquidated,
            total_fees_usd: fees,
        });
    }

    CryptoLabReport {
        config: config.clone(),
        symbols_evaluated: vec!["SOL-USD".into(), "SUI-USD".into(), "HYPE-USD".into()],
        scenarios,
        scientific_note: "Stress-test simulation only (NOT claimed live alpha): evaluates the RohOnChain/social breakout hypothesis (15m, vol>=2.5x, SL 1.5%, TP 2.5%) across 1x-25x leverage with realistic taker fees, slippage, and tail gap-through risk. Note how high leverage amplifies fee drag and liquidation probability."
            .to_string(),
        is_synthetic_microstructure: true,
    }
}

/// Avellaneda & Stoikov (2008) Market Making + Stoikov (2018) Micro-Price simulator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MmSimConfig {
    pub mid_price_start: f64,
    pub sigma: f64,
    pub gamma_risk_aversion: f64,
    pub k_liquidity: f64,
    pub steps: usize,
    pub max_inventory: i32,
}

impl Default for MmSimConfig {
    fn default() -> Self {
        Self {
            mid_price_start: 100.0,
            sigma: 0.015,
            gamma_risk_aversion: 0.15,
            k_liquidity: 1.5,
            steps: 200,
            max_inventory: 20,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MmSimPoint {
    pub step: usize,
    pub mid_price: f64,
    pub reservation_price: f64,
    pub optimal_spread: f64,
    pub inventory: i32,
    pub pnl_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MmSimReport {
    pub config: MmSimConfig,
    pub final_pnl_usd: f64,
    pub max_abs_inventory: i32,
    pub fills_bid: usize,
    pub fills_ask: usize,
    pub adverse_selection_cost_usd: f64,
    pub points: Vec<MmSimPoint>,
}

pub fn run_market_making_sim(config: &MmSimConfig) -> MmSimReport {
    let mut s = config.mid_price_start;
    let mut q: i32 = 0;
    let mut cash = 0.0;
    let mut fills_bid = 0usize;
    let mut fills_ask = 0usize;
    let mut max_abs_q = 0i32;
    let mut adverse_cost = 0.0;
    let mut points = Vec::with_capacity(config.steps);

    let mut seed: u64 = 0xAB12_CD34_EF56_7890;
    let mut next_u = || -> f64 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / ((1u64 << 31) as f64)
    };

    let t_total = config.steps.max(1) as f64;
    for step in 0..config.steps {
        let tau = ((t_total - step as f64) / t_total).max(0.01);
        let sigma_p = s * config.sigma;
        // Avellaneda-Stoikov reservation price: r(s, q, tau) = s - q * gamma * sigma^2 * tau
        let r_price = s - (q as f64) * config.gamma_risk_aversion * sigma_p * sigma_p * tau;
        // Optimal spread: delta = gamma * sigma^2 * tau + (2/gamma) * ln(1 + gamma/k)
        let spread = (config.gamma_risk_aversion * sigma_p * sigma_p * tau
            + (2.0 / config.gamma_risk_aversion.max(1e-4))
                * (1.0 + config.gamma_risk_aversion / config.k_liquidity.max(1e-4)).ln())
        .clamp(0.02, s * 0.05);

        let bid = r_price - spread * 0.5;
        let ask = r_price + spread * 0.5;

        // Next mid-price shock (Box-Muller approximation via sum of uniforms)
        let z = (next_u() + next_u() + next_u() - 1.5) * 2.0;
        let next_s = (s + z * sigma_p * 0.18).max(1.0);

        let fill_prob_bid = if q < config.max_inventory {
            (-config.k_liquidity * (s - bid).max(0.0) * 0.35).exp() * 0.30
        } else {
            0.0
        };
        let fill_prob_ask = if q > -config.max_inventory {
            (-config.k_liquidity * (ask - s).max(0.0) * 0.35).exp() * 0.30
        } else {
            0.0
        };

        if next_u() < fill_prob_bid {
            q += 1;
            cash -= bid;
            fills_bid += 1;
            if next_s < s {
                adverse_cost += s - next_s;
            }
        }
        if next_u() < fill_prob_ask {
            q -= 1;
            cash += ask;
            fills_ask += 1;
            if next_s > s {
                adverse_cost += next_s - s;
            }
        }

        s = next_s;
        max_abs_q = max_abs_q.max(q.abs());
        let pnl = cash + (q as f64) * s;
        points.push(MmSimPoint {
            step,
            mid_price: s,
            reservation_price: r_price,
            optimal_spread: spread,
            inventory: q,
            pnl_usd: pnl,
        });
    }

    let final_pnl = cash + (q as f64) * s;
    MmSimReport {
        config: config.clone(),
        final_pnl_usd: final_pnl,
        max_abs_inventory: max_abs_q,
        fills_bid,
        fills_ask,
        adverse_selection_cost_usd: adverse_cost,
        points,
    }
}
