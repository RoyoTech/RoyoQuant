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

// ── 3. Forex & Fed Event Straddle Lab (Bull + Bear with Stops) ───────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForexCandle {
    pub index: usize,
    pub label: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub is_event: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForexLegOutcome {
    pub side: String, // "LONG" (toro) or "SHORT" (oso)
    pub entry_price: f64,
    pub planned_stop: f64,
    pub planned_tp: f64,
    pub exit_price: f64,
    pub exit_reason: String, // "STOP_LOSS", "TAKE_PROFIT", "CLOSE_END", "LIQUIDATED"
    pub exit_candle: usize,
    pub pnl_usd: f64,
    pub slippage_cost_usd: f64,
    pub spread_cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForexStraddleConfig {
    pub pair: String,
    /// "whipsaw" | "gap_up" | "clean_trend" | "quiet_chop"
    pub scenario: String,
    pub capital_per_leg_usd: f64,
    pub leverage: f64,
    pub stop_loss_pct: f64,
    pub take_profit_pct: f64,
    pub realistic_mode: bool,
}

impl Default for ForexStraddleConfig {
    fn default() -> Self {
        Self {
            pair: "USD/CLP".to_string(),
            scenario: "whipsaw".to_string(),
            capital_per_leg_usd: 1_000.0,
            leverage: 5.0,
            stop_loss_pct: 0.45,
            take_profit_pct: 1.20,
            realistic_mode: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForexStraddleReport {
    pub config: ForexStraddleConfig,
    pub entry_mid: f64,
    pub notional_per_leg_usd: f64,
    pub candles: Vec<ForexCandle>,
    pub ideal_long: ForexLegOutcome,
    pub ideal_short: ForexLegOutcome,
    pub ideal_net_pnl_usd: f64,
    pub real_long: ForexLegOutcome,
    pub real_short: ForexLegOutcome,
    pub real_net_pnl_usd: f64,
    pub planned_max_loss_one_leg_usd: f64,
    pub lesson_summary: String,
    pub double_stop_out: bool,
    pub disclaimer: String,
}

fn generate_fed_candles(pair: &str, scenario: &str) -> (f64, Vec<ForexCandle>) {
    let base = if pair.to_uppercase().contains("EUR") {
        1.0850
    } else {
        950.0
    };
    let rel: Vec<(f64, f64, f64, f64, bool)> = match scenario {
        "clean_trend" => vec![
            (0.00, 0.08, -0.06, 0.02, false),
            (0.02, 0.10, -0.05, 0.04, false),
            (0.04, 0.12, -0.04, 0.05, false),
            (0.05, 0.10, -0.03, 0.01, false),
            (0.01, 0.07, -0.06, 0.00, false),
            (0.00, 0.05, -0.04, 0.00, false),
            (0.00, 0.72, -0.10, 0.65, true),
            (0.65, 1.08, 0.58, 1.02, true),
            (1.02, 1.42, 0.94, 1.35, false),
            (1.35, 1.60, 1.20, 1.48, false),
            (1.48, 1.62, 1.32, 1.40, false),
            (1.40, 1.50, 1.25, 1.32, false),
        ],
        "gap_up" => vec![
            (0.00, 0.06, -0.06, 0.01, false),
            (0.01, 0.09, -0.05, 0.03, false),
            (0.03, 0.08, -0.04, 0.02, false),
            (0.02, 0.07, -0.05, 0.01, false),
            (0.01, 0.05, -0.06, 0.00, false),
            (0.00, 0.04, -0.04, 0.00, false),
            (0.95, 1.38, 0.88, 1.30, true),
            (1.30, 1.48, 0.98, 1.12, true),
            (1.12, 1.20, 0.82, 0.90, false),
            (0.90, 1.04, 0.75, 0.96, false),
            (0.96, 1.08, 0.80, 0.85, false),
            (0.85, 0.95, 0.70, 0.78, false),
        ],
        "quiet_chop" => vec![
            (0.00, 0.06, -0.05, 0.02, false),
            (0.02, 0.08, -0.04, -0.01, false),
            (-0.01, 0.05, -0.07, 0.01, false),
            (0.01, 0.06, -0.05, 0.00, false),
            (0.00, 0.05, -0.06, 0.01, false),
            (0.01, 0.04, -0.04, 0.00, false),
            (0.00, 0.24, -0.22, 0.05, true),
            (0.05, 0.19, -0.18, -0.04, true),
            (-0.04, 0.14, -0.16, 0.02, false),
            (0.02, 0.12, -0.12, -0.03, false),
            (-0.03, 0.10, -0.14, 0.01, false),
            (0.01, 0.11, -0.09, 0.00, false),
        ],
        _ => vec![
            (0.00, 0.07, -0.06, 0.02, false),
            (0.02, 0.09, -0.05, 0.01, false),
            (0.01, 0.08, -0.06, 0.03, false),
            (0.03, 0.08, -0.04, 0.00, false),
            (0.00, 0.06, -0.05, 0.01, false),
            (0.01, 0.05, -0.05, 0.00, false),
            (0.00, 0.78, -0.12, 0.55, true),
            (0.55, 0.62, -0.82, -0.60, true),
            (-0.60, -0.15, -0.72, -0.25, false),
            (-0.25, 0.12, -0.35, 0.05, false),
            (0.05, 0.22, -0.12, 0.10, false),
            (0.10, 0.25, -0.05, 0.12, false),
        ],
    };

    let labels = [
        "-5m", "-4m", "-3m", "-2m", "-1m", "T=0",
        "Fed+1", "Fed+2", "+3m", "+4m", "+5m", "+6m",
    ];
    let candles = rel
        .into_iter()
        .enumerate()
        .map(|(i, (o, h, l, c, is_event))| ForexCandle {
            index: i,
            label: labels[i].to_string(),
            open: base * (1.0 + o / 100.0),
            high: base * (1.0 + h / 100.0),
            low: base * (1.0 + l / 100.0),
            close: base * (1.0 + c / 100.0),
            is_event,
        })
        .collect();
    (base, candles)
}

#[allow(clippy::too_many_arguments)]
fn simulate_straddle_leg(
    side: &str,
    entry_mid: f64,
    notional_usd: f64,
    capital_usd: f64,
    stop_loss_pct: f64,
    take_profit_pct: f64,
    candles: &[ForexCandle],
    spread_pct: f64,
    event_spread_mult: f64,
    slippage_pct_event: f64,
    apply_realistic_fills: bool,
) -> ForexLegOutcome {
    let is_long = side == "LONG";
    let half_spread_entry = (spread_pct / 100.0) * 0.5;
    let entry_price = if is_long {
        entry_mid * (1.0 + half_spread_entry)
    } else {
        entry_mid * (1.0 - half_spread_entry)
    };
    let sl = if is_long {
        entry_mid * (1.0 - stop_loss_pct / 100.0)
    } else {
        entry_mid * (1.0 + stop_loss_pct / 100.0)
    };
    let tp = if is_long {
        entry_mid * (1.0 + take_profit_pct / 100.0)
    } else {
        entry_mid * (1.0 - take_profit_pct / 100.0)
    };

    let mut exit_price = candles.last().map(|c| c.close).unwrap_or(entry_mid);
    let mut exit_candle = candles.len().saturating_sub(1);
    let mut exit_reason = "CLOSE_END".to_string();
    let mut slippage_cost_usd = 0.0;
    let mut spread_cost_usd = notional_usd * half_spread_entry;

    for c in candles.iter().skip(6) {
        let cur_half_spread = if apply_realistic_fills && c.is_event {
            half_spread_entry * event_spread_mult
        } else {
            half_spread_entry
        };
        let slip_frac = if apply_realistic_fills && c.is_event {
            slippage_pct_event / 100.0
        } else {
            0.0
        };

        if is_long {
            if c.open <= sl {
                let raw_exit = if apply_realistic_fills { c.open * (1.0 - slip_frac) } else { sl };
                exit_price = raw_exit - entry_mid * cur_half_spread;
                slippage_cost_usd = notional_usd * ((sl - raw_exit).max(0.0) / entry_mid);
                spread_cost_usd += notional_usd * cur_half_spread;
                exit_candle = c.index;
                exit_reason = "STOP_LOSS".to_string();
                break;
            }
            if c.low <= sl {
                let raw_exit = if apply_realistic_fills { sl * (1.0 - slip_frac) } else { sl };
                exit_price = raw_exit - entry_mid * cur_half_spread;
                slippage_cost_usd = notional_usd * ((sl - raw_exit).max(0.0) / entry_mid);
                spread_cost_usd += notional_usd * cur_half_spread;
                exit_candle = c.index;
                exit_reason = "STOP_LOSS".to_string();
                break;
            }
            if c.high >= tp {
                exit_price = tp - entry_mid * cur_half_spread;
                spread_cost_usd += notional_usd * cur_half_spread;
                exit_candle = c.index;
                exit_reason = "TAKE_PROFIT".to_string();
                break;
            }
        } else {
            if c.open >= sl {
                let raw_exit = if apply_realistic_fills { c.open * (1.0 + slip_frac) } else { sl };
                exit_price = raw_exit + entry_mid * cur_half_spread;
                slippage_cost_usd = notional_usd * ((raw_exit - sl).max(0.0) / entry_mid);
                spread_cost_usd += notional_usd * cur_half_spread;
                exit_candle = c.index;
                exit_reason = "STOP_LOSS".to_string();
                break;
            }
            if c.high >= sl {
                let raw_exit = if apply_realistic_fills { sl * (1.0 + slip_frac) } else { sl };
                exit_price = raw_exit + entry_mid * cur_half_spread;
                slippage_cost_usd = notional_usd * ((raw_exit - sl).max(0.0) / entry_mid);
                spread_cost_usd += notional_usd * cur_half_spread;
                exit_candle = c.index;
                exit_reason = "STOP_LOSS".to_string();
                break;
            }
            if c.low <= tp {
                exit_price = tp + entry_mid * cur_half_spread;
                spread_cost_usd += notional_usd * cur_half_spread;
                exit_candle = c.index;
                exit_reason = "TAKE_PROFIT".to_string();
                break;
            }
        }
    }

    let price_ret = if is_long {
        (exit_price - entry_price) / entry_mid
    } else {
        (entry_price - exit_price) / entry_mid
    };
    let mut pnl_usd = notional_usd * price_ret;
    if pnl_usd <= -capital_usd {
        pnl_usd = -capital_usd;
        exit_reason = "LIQUIDATED".to_string();
    }

    ForexLegOutcome {
        side: side.to_string(),
        entry_price,
        planned_stop: sl,
        planned_tp: tp,
        exit_price,
        exit_reason,
        exit_candle,
        pnl_usd,
        slippage_cost_usd,
        spread_cost_usd,
    }
}

pub fn run_forex_straddle_lab(config: &ForexStraddleConfig) -> ForexStraddleReport {
    let lev = config.leverage.clamp(1.0, 20.0);
    let cap = config.capital_per_leg_usd.clamp(100.0, 100_000.0);
    let sl_pct = config.stop_loss_pct.clamp(0.10, 5.0);
    let tp_pct = config.take_profit_pct.clamp(0.20, 10.0);
    let notional = cap * lev;

    let (entry_mid, candles) = generate_fed_candles(&config.pair, &config.scenario);
    let base_spread_pct = if config.pair.to_uppercase().contains("EUR") {
        0.02
    } else {
        0.08
    };

    let ideal_long = simulate_straddle_leg(
        "LONG", entry_mid, notional, cap, sl_pct, tp_pct, &candles, 0.0, 1.0, 0.0, false,
    );
    let ideal_short = simulate_straddle_leg(
        "SHORT", entry_mid, notional, cap, sl_pct, tp_pct, &candles, 0.0, 1.0, 0.0, false,
    );
    let ideal_net = ideal_long.pnl_usd + ideal_short.pnl_usd;

    let real_long = simulate_straddle_leg(
        "LONG", entry_mid, notional, cap, sl_pct, tp_pct, &candles, base_spread_pct, 4.0, 0.18, true,
    );
    let real_short = simulate_straddle_leg(
        "SHORT", entry_mid, notional, cap, sl_pct, tp_pct, &candles, base_spread_pct, 4.0, 0.18, true,
    );
    let real_net = real_long.pnl_usd + real_short.pnl_usd;

    let double_stop_out = (real_long.exit_reason == "STOP_LOSS" && real_short.exit_reason == "STOP_LOSS")
        || real_long.exit_reason == "LIQUIDATED"
        || real_short.exit_reason == "LIQUIDATED";
    let planned_max_loss_one_leg_usd = notional * (sl_pct / 100.0);

    let lesson_summary = if double_stop_out {
        format!(
            "Doble golpe (whipsaw): el anuncio de la Fed activó el Stop-Loss en AMBAS puntas (toro y oso). En el mundo real perdiste {:.2} USD (vs {:.2} USD planeados por una punta). El stop NO garantiza ganancia segura.",
            real_net.abs(),
            planned_max_loss_one_leg_usd
        )
    } else if real_net < ideal_net - 1e-6 && config.scenario == "gap_up" {
        format!(
            "Salto (gap) sobre el stop: en el mundo ideal el resultado fue {:+.2} USD, pero en el mundo real la orden Stop se ejecutó al primer precio disponible tras el salto ({:+.2} USD).",
            ideal_net, real_net
        )
    } else if config.scenario == "quiet_chop" {
        format!(
            "Noticia descontada (mercado lateral): el precio no llegó a ningún Take-Profit y el doble spread erosionó el resultado ({:+.2} USD real vs {:+.2} USD ideal).",
            real_net, ideal_net
        )
    } else {
        format!(
            "Tendencia limpia: en este escenario favorable la estrategia sí gana ({:+.2} USD real vs {:+.2} USD ideal). La lección es que no sabes antes del anuncio cuál escenario ocurrirá.",
            real_net, ideal_net
        )
    };

    ForexStraddleReport {
        config: config.clone(),
        entry_mid,
        notional_per_leg_usd: notional,
        candles,
        ideal_long,
        ideal_short,
        ideal_net_pnl_usd: ideal_net,
        real_long,
        real_short,
        real_net_pnl_usd: real_net,
        planned_max_loss_one_leg_usd,
        lesson_summary,
        double_stop_out,
        disclaimer: "Simulación educativa con escenarios sintéticos estilizados (dinero virtual). No representa predicción de precios ni asesoría financiera.".to_string(),
    }
}

#[cfg(test)]
mod forex_tests {
    use super::*;

    #[test]
    fn whipsaw_hits_both_stops_and_real_is_worse_than_ideal() {
        let report = run_forex_straddle_lab(&ForexStraddleConfig::default());
        assert!(report.double_stop_out);
        assert!(report.real_net_pnl_usd < report.ideal_net_pnl_usd);
        assert!(report.real_net_pnl_usd < 0.0);
    }

    #[test]
    fn gap_up_causes_slippage_past_stop_loss() {
        let cfg = ForexStraddleConfig {
            scenario: "gap_up".to_string(),
            ..Default::default()
        };
        let report = run_forex_straddle_lab(&cfg);
        assert!(report.real_short.slippage_cost_usd > 0.0);
        assert!(report.real_net_pnl_usd < report.ideal_net_pnl_usd);
    }
}
