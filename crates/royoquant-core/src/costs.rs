/// ACA-pluggable broker fee model contract.
pub trait FeeModel: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    /// Estimate total USD cost (commission + FX spread + slippage) for a rebalance trade notional.
    fn estimate_trade_cost_usd(&self, notional_usd: f64, monthly_turnover_usd: f64, is_fx_conversion: bool) -> f64;
}

/// Zero-fee theoretical reference (e.g., S&P 500 Total Return index).
#[derive(Debug, Default, Clone)]
pub struct ZeroFeeBenchmark;

impl FeeModel for ZeroFeeBenchmark {
    fn id(&self) -> &'static str {
        "zero_fee"
    }
    fn name(&self) -> &'static str {
        "Zero-Fee Benchmark"
    }
    fn estimate_trade_cost_usd(&self, _notional_usd: f64, _monthly_turnover_usd: f64, _is_fx_conversion: bool) -> f64 {
        0.0
    }
}

/// XTB Chile fee model (https://www.xtb.com/cl/cuenta-y-tarifas):
/// - 0% commission on stocks & ETFs up to 100,000 EUR (~108,000 USD) monthly turnover.
/// - 0.2% commission (min ~11 USD / 10 EUR) above the monthly cap.
/// - 0.5% currency conversion markup on non-base currency transactions.
/// - Small assumed market spread/slippage of 3 bps per rebalance leg.
#[derive(Debug, Clone)]
pub struct XtbChileFeeModel {
    pub eur_usd: f64,
    pub monthly_free_cap_eur: f64,
    pub excess_rate: f64,
    pub min_excess_fee_eur: f64,
    pub fx_markup_rate: f64,
    pub slippage_bps: f64,
}

impl Default for XtbChileFeeModel {
    fn default() -> Self {
        Self {
            eur_usd: 1.08,
            monthly_free_cap_eur: 100_000.0,
            excess_rate: 0.002,
            min_excess_fee_eur: 10.0,
            fx_markup_rate: 0.005,
            slippage_bps: 3.0,
        }
    }
}

impl FeeModel for XtbChileFeeModel {
    fn id(&self) -> &'static str {
        "xtb_chile"
    }
    fn name(&self) -> &'static str {
        "XTB Chile (0% ≤€100k/mo + 0.5% FX)"
    }
    fn estimate_trade_cost_usd(&self, notional_usd: f64, monthly_turnover_usd: f64, is_fx_conversion: bool) -> f64 {
        let notional = notional_usd.abs();
        if notional < 1e-6 {
            return 0.0;
        }
        let free_cap_usd = self.monthly_free_cap_eur * self.eur_usd;
        let commission = if monthly_turnover_usd + notional <= free_cap_usd {
            0.0
        } else {
            let taxable = (monthly_turnover_usd + notional - free_cap_usd).min(notional);
            (taxable * self.excess_rate).max(self.min_excess_fee_eur * self.eur_usd)
        };
        let fx_cost = if is_fx_conversion {
            notional * self.fx_markup_rate
        } else {
            0.0
        };
        let slippage = notional * (self.slippage_bps / 10_000.0);
        commission + fx_cost + slippage
    }
}

/// Crypto perpetual futures fee model (e.g., Hyperliquid / centralized perp venues).
#[derive(Debug, Clone)]
pub struct CryptoPerpFeeModel {
    pub taker_fee_rate: f64,
    pub slippage_bps: f64,
}

impl Default for CryptoPerpFeeModel {
    fn default() -> Self {
        Self {
            taker_fee_rate: 0.00045, // 4.5 bps taker
            slippage_bps: 5.0,
        }
    }
}

impl FeeModel for CryptoPerpFeeModel {
    fn id(&self) -> &'static str {
        "crypto_perp"
    }
    fn name(&self) -> &'static str {
        "Crypto Perps (4.5 bps taker + 5 bps slip)"
    }
    fn estimate_trade_cost_usd(&self, notional_usd: f64, _monthly_turnover_usd: f64, _is_fx_conversion: bool) -> f64 {
        notional_usd.abs() * (self.taker_fee_rate + self.slippage_bps / 10_000.0)
    }
}

pub fn fee_model_by_id(id: &str) -> Box<dyn FeeModel> {
    match id {
        "zero_fee" => Box::new(ZeroFeeBenchmark),
        "crypto_perp" => Box::new(CryptoPerpFeeModel::default()),
        _ => Box::new(XtbChileFeeModel::default()),
    }
}
