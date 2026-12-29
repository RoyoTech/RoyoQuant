use serde::{Deserialize, Serialize};

/// Hard deterministic risk limits independent of any LLM or research agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskLimits {
    pub max_single_position_weight: f64,
    pub max_drawdown_breaker: f64,
    pub max_leverage: f64,
    pub max_data_staleness_hours: i64,
    pub kill_switch_active: bool,
    pub live_trading_enabled: bool,
}

impl Default for RiskLimits {
    fn default() -> Self {
        Self {
            max_single_position_weight: 0.45,
            max_drawdown_breaker: -0.25,
            max_leverage: 1.0, // No real leverage allowed in v0.1
            max_data_staleness_hours: 120,
            kill_switch_active: false,
            live_trading_enabled: false, // Hard-locked to simulation/manual XTB mode
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskCheckResult {
    pub approved: bool,
    pub violations: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskFirewall {
    pub limits: RiskLimits,
}

impl Default for RiskFirewall {
    fn default() -> Self {
        Self {
            limits: RiskLimits::default(),
        }
    }
}

impl RiskFirewall {
    pub fn check_proposal(
        &self,
        symbols: &[String],
        target_weights: &[f64],
        current_drawdown: f64,
        data_age_hours: i64,
    ) -> RiskCheckResult {
        let mut violations = Vec::new();
        let mut warnings = Vec::new();

        if self.limits.kill_switch_active {
            violations.push("KILL SWITCH ACTIVE: all new proposals are halted by owner.".to_string());
        }

        let total_w: f64 = target_weights.iter().sum();
        if total_w > self.limits.max_leverage + 1e-4 {
            violations.push(format!(
                "Leverage breach: gross weight {:.2}x exceeds limit {:.2}x.",
                total_w, self.limits.max_leverage
            ));
        }

        for (sym, &w) in symbols.iter().zip(target_weights.iter()) {
            if !w.is_finite() || w < -1e-6 {
                violations.push(format!("Invalid weight {:.4} for {sym}.", w));
            } else if w > self.limits.max_single_position_weight + 1e-4 {
                violations.push(format!(
                    "Concentration limit: {sym} at {:.1}% exceeds max {:.1}%.",
                    w * 100.0,
                    self.limits.max_single_position_weight * 100.0
                ));
            }
        }

        if current_drawdown <= self.limits.max_drawdown_breaker {
            violations.push(format!(
                "Drawdown circuit breaker triggered: {:.2}% <= {:.2}%.",
                current_drawdown * 100.0,
                self.limits.max_drawdown_breaker * 100.0
            ));
        } else if current_drawdown <= self.limits.max_drawdown_breaker * 0.75 {
            warnings.push(format!(
                "Approaching drawdown breaker ({:.2}% vs limit {:.2}%).",
                current_drawdown * 100.0,
                self.limits.max_drawdown_breaker * 100.0
            ));
        }

        if data_age_hours > self.limits.max_data_staleness_hours {
            warnings.push(format!(
                "Market data is {data_age_hours}h old (threshold {}h). Refresh before acting.",
                self.limits.max_data_staleness_hours
            ));
        }

        RiskCheckResult {
            approved: violations.is_empty(),
            violations,
            warnings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firewall_blocks_concentration_and_kill_switch() {
        let mut fw = RiskFirewall::default();
        let res = fw.check_proposal(&["SPY".into(), "QQQ".into()], &[0.80, 0.20], -0.05, 1);
        assert!(!res.approved);
        assert!(res.violations.iter().any(|v| v.contains("Concentration")));

        fw.limits.kill_switch_active = true;
        let res2 = fw.check_proposal(&["SPY".into(), "QQQ".into()], &[0.40, 0.40], -0.02, 1);
        assert!(!res2.approved);
        assert!(res2.violations.iter().any(|v| v.contains("KILL SWITCH")));
    }
}
