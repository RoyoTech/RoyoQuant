pub mod backtest;
pub mod costs;
pub mod discovery;
pub mod labs;
pub mod ledger;
pub mod library;
pub mod replay;
pub mod risk;
pub mod stats;
pub mod strategies;
pub mod types;
pub mod universe_fetch;

pub use backtest::{run_backtest, run_counterfactual_suite, run_research_cycle, BacktestConfig};
pub use costs::{CryptoPerpFeeModel, FeeModel, XtbChileFeeModel, ZeroFeeBenchmark};
pub use discovery::{run_autonomous_discovery, DiscoveredHypothesis, DiscoveryReport};
pub use labs::{
    run_crypto_breakout_lab, run_forex_straddle_lab, run_market_making_sim, CryptoLabConfig,
    ForexStraddleConfig, ForexStraddleReport, MmSimConfig,
};
pub use ledger::{AuditLedger, LedgerEntry, LedgerEventType, LedgerVerification};
pub use library::{
    load_library, parse_and_validate_card, CardValidationIssue, LibraryValidationReport,
    LoadedLibrary, StrategyCard, FORBIDDEN_CARD_KEYS,
};
pub use replay::{ReplayDecision, ReplaySession, ReplaySnapshot};
pub use risk::{RiskCheckResult, RiskFirewall, RiskLimits};
pub use stats::{
    compute_metrics, deflated_sharpe_ratio, fx_attribution, probability_of_backtest_overfitting,
};
pub use strategies::{all_strategies, build_strategy, known_strategy_ids, Strategy, StrategyContext};
pub use universe_fetch::{
    extend_with_missing_symbols, missing_symbols, normalize_symbols, parse_yahoo_chart,
    ExtendedDataset, ExtensionReport, FetchedSeries, HttpYahooSource, SeriesSource,
    UniverseFetchError, DEFAULT_FETCH_RANGE,
};
pub use types::*;
