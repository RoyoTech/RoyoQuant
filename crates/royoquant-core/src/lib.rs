pub mod backtest;
pub mod costs;
pub mod discovery;
pub mod labs;
pub mod ledger;
pub mod risk;
pub mod stats;
pub mod strategies;
pub mod types;

pub use backtest::{run_backtest, run_counterfactual_suite, run_research_cycle, BacktestConfig};
pub use costs::{CryptoPerpFeeModel, FeeModel, XtbChileFeeModel, ZeroFeeBenchmark};
pub use discovery::{run_autonomous_discovery, DiscoveredHypothesis, DiscoveryReport};
pub use labs::{run_crypto_breakout_lab, run_market_making_sim, CryptoLabConfig, MmSimConfig};
pub use ledger::{AuditLedger, LedgerEntry, LedgerEventType, LedgerVerification};
pub use risk::{RiskCheckResult, RiskFirewall, RiskLimits};
pub use stats::{
    compute_metrics, deflated_sharpe_ratio, fx_attribution, probability_of_backtest_overfitting,
};
pub use strategies::{all_strategies, Strategy, StrategyContext};
pub use types::*;
