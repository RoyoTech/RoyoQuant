use crate::types::MarketDataset;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A single student decision recorded strictly at `cutoff_date`, before future bars are revealed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayDecision {
    pub index: usize,
    pub date: NaiveDate,
    pub target_weights: Vec<f64>,
    pub rationale: String,
    pub recorded_at: DateTime<Utc>,
}

/// Strictly anti-leakage visible snapshot sent to the student UI.
/// Future dates/prices beyond `cutoff_index` are NEVER serialized here.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplaySnapshot {
    pub session_id: Uuid,
    pub symbols: Vec<String>,
    pub benchmark_symbol: String,
    pub cutoff_index: usize,
    pub total_days: usize,
    pub cutoff_date: NaiveDate,
    pub finished: bool,
    /// Strictly truncated history: `dates.len() == cutoff_index + 1`
    pub visible_dates: Vec<NaiveDate>,
    /// Row-major prices `[0..=cutoff_index][asset]`
    pub visible_prices: Vec<Vec<f64>>,
    pub visible_usd_clp: Vec<f64>,
    /// Student simulated portfolio equity using ONLY revealed bars so far (USD)
    pub student_equity_usd: f64,
    /// S&P 500 / benchmark equity over the exact same revealed bars (USD)
    pub benchmark_equity_usd: f64,
    /// Equal-weight buy-and-hold equity over the exact same revealed bars (USD)
    pub equal_weight_equity_usd: f64,
    pub current_weights: Vec<f64>,
    pub total_fees_usd: f64,
    pub decisions: Vec<ReplayDecision>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplaySession {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub initial_capital_usd: f64,
    pub start_index: usize,
    pub cutoff_index: usize,
    pub total_days: usize,
    pub fee_bps: f64,
    pub current_weights: Vec<f64>,
    pub student_equity_usd: f64,
    pub total_fees_usd: f64,
    pub decisions: Vec<ReplayDecision>,
}

impl ReplaySession {
    pub fn new(dataset: &MarketDataset, start_index: usize, initial_capital_usd: f64, fee_bps: f64) -> Self {
        let total = dataset.dates.len();
        let clamped_start = start_index.clamp(20.min(total.saturating_sub(1)), total.saturating_sub(1));
        let n = dataset.symbols.len().max(1);
        let init_w = vec![1.0 / n as f64; n];
        Self {
            id: Uuid::new_v4(),
            created_at: Utc::now(),
            initial_capital_usd: initial_capital_usd.max(100.0),
            start_index: clamped_start,
            cutoff_index: clamped_start,
            total_days: total,
            fee_bps: fee_bps.max(0.0),
            current_weights: init_w,
            student_equity_usd: initial_capital_usd.max(100.0),
            total_fees_usd: 0.0,
            decisions: Vec::new(),
        }
    }

    /// Record a student's allocation decision at the CURRENT cutoff date (no future visibility).
    pub fn decide(&mut self, dataset: &MarketDataset, raw_weights: &[f64], rationale: String) -> Result<(), String> {
        let n = dataset.symbols.len();
        if raw_weights.len() != n {
            return Err(format!("Expected {n} weights, got {}", raw_weights.len()));
        }
        let clean: Vec<f64> = raw_weights.iter().map(|w| if w.is_finite() { w.max(0.0) } else { 0.0 }).collect();
        let sum: f64 = clean.iter().sum();
        if sum > 1.0 + 1e-6 {
            return Err("Weights cannot exceed 100% (long-only, no leverage)".to_string());
        }
        // Apply transaction cost on turnover (remaining 1 - sum stays in cash)
        let prev_sum: f64 = self.current_weights.iter().sum();
        let mut abs_diff: f64 = self
            .current_weights
            .iter()
            .zip(clean.iter())
            .map(|(a, b)| (b - a).abs())
            .sum();
        abs_diff += (sum - prev_sum).abs();
        let turnover = abs_diff * 0.5;
        let fee = self.student_equity_usd * (turnover * 2.0) * (self.fee_bps / 10_000.0);
        self.student_equity_usd = (self.student_equity_usd - fee).max(0.0);
        self.total_fees_usd += fee;
        self.current_weights = clean.clone();

        let date = dataset
            .dates
            .get(self.cutoff_index)
            .copied()
            .unwrap_or_else(|| Utc::now().date_naive());
        self.decisions.push(ReplayDecision {
            index: self.cutoff_index,
            date,
            target_weights: clean,
            rationale,
            recorded_at: Utc::now(),
        });
        Ok(())
    }

    /// Reveal `days` future bars strictly AFTER the student's decision was locked.
    pub fn step(&mut self, dataset: &MarketDataset, days: usize) {
        let max_idx = dataset.dates.len().saturating_sub(1);
        let n = dataset.symbols.len();
        for _ in 0..days {
            if self.cutoff_index >= max_idx {
                break;
            }
            let t0 = self.cutoff_index;
            let t1 = t0 + 1;
            let mut port_ret = 0.0;
            let mut new_w = vec![0.0; n];
            let invested: f64 = self.current_weights.iter().sum();
            let cash = (1.0 - invested).max(0.0);
            for j in 0..n {
                let p0 = dataset.prices[t0][j];
                let p1 = dataset.prices[t1][j];
                let r = if p0 > 1e-12 { p1 / p0 - 1.0 } else { 0.0 };
                port_ret += self.current_weights[j] * r;
                new_w[j] = self.current_weights[j] * (1.0 + r);
            }
            let denom = (1.0 + port_ret).max(1e-6);
            for j in 0..n {
                new_w[j] /= denom;
            }
            // Cash drifts naturally at 0% return
            let _ = cash;
            self.student_equity_usd = (self.student_equity_usd * (1.0 + port_ret)).max(0.0);
            self.current_weights = new_w;
            self.cutoff_index = t1;
        }
    }

    /// Produce an anti-leakage snapshot guaranteed to contain NO data past `cutoff_index`.
    pub fn snapshot(&self, dataset: &MarketDataset) -> ReplaySnapshot {
        let end = (self.cutoff_index + 1).min(dataset.dates.len());
        let visible_dates = dataset.dates[..end].to_vec();
        let visible_prices = dataset.prices[..end].to_vec();
        let visible_usd_clp = dataset.usd_clp[..end].to_vec();
        let cutoff_date = *visible_dates.last().unwrap();

        // Benchmark and Equal-Weight buy-and-hold since start_index
        let bench_idx = dataset
            .symbols
            .iter()
            .position(|s| s.eq_ignore_ascii_case(&dataset.benchmark_symbol))
            .unwrap_or(0);
        let b0 = dataset.prices[self.start_index][bench_idx].max(1e-12);
        let b1 = dataset.prices[self.cutoff_index][bench_idx];
        let benchmark_equity_usd = self.initial_capital_usd * (b1 / b0);

        let n = dataset.symbols.len().max(1);
        let ew_growth: f64 = (0..n)
            .map(|j| {
                let p0 = dataset.prices[self.start_index][j].max(1e-12);
                dataset.prices[self.cutoff_index][j] / p0
            })
            .sum::<f64>()
            / n as f64;
        let equal_weight_equity_usd = self.initial_capital_usd * ew_growth;

        ReplaySnapshot {
            session_id: self.id,
            symbols: dataset.symbols.clone(),
            benchmark_symbol: dataset.benchmark_symbol.clone(),
            cutoff_index: self.cutoff_index,
            total_days: dataset.dates.len(),
            cutoff_date,
            finished: self.cutoff_index + 1 >= dataset.dates.len(),
            visible_dates,
            visible_prices,
            visible_usd_clp,
            student_equity_usd: self.student_equity_usd,
            benchmark_equity_usd,
            equal_weight_equity_usd,
            current_weights: self.current_weights.clone(),
            total_fees_usd: self.total_fees_usd,
            decisions: self.decisions.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::DataProvenance;

    #[test]
    fn replay_snapshot_never_exposes_future_bars() {
        let mut d = NaiveDate::from_ymd_opt(2025, 1, 2).unwrap();
        let mut dates = Vec::new();
        let mut prices = Vec::new();
        let mut fx = Vec::new();
        for i in 0..80 {
            dates.push(d);
            prices.push(vec![100.0 + i as f64, 50.0 + i as f64 * 0.5]);
            fx.push(950.0);
            d = d.succ_opt().unwrap();
        }
        let ds = MarketDataset {
            dates,
            symbols: vec!["SPY".into(), "IEF".into()],
            prices,
            usd_clp: fx,
            benchmark_symbol: "SPY".into(),
            benchmark_is_sp500: true,
            provenance: DataProvenance::SyntheticReference,
            provenance_note: "test".into(),
            updated_at: Utc::now(),
        };
        let mut session = ReplaySession::new(&ds, 30, 10_000.0, 10.0);
        let snap0 = session.snapshot(&ds);
        assert_eq!(snap0.visible_dates.len(), 31);
        assert_eq!(snap0.visible_prices.len(), 31);
        assert_eq!(snap0.cutoff_date, ds.dates[30]);

        session.decide(&ds, &[1.0, 0.0], "all SPY".into()).unwrap();
        session.step(&ds, 10);
        let snap1 = session.snapshot(&ds);
        assert_eq!(snap1.visible_dates.len(), 41);
        assert_eq!(snap1.cutoff_date, ds.dates[40]);
        assert!(snap1.student_equity_usd > 10_000.0);
    }
}
