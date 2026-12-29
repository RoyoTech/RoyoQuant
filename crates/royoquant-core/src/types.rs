use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OhlcvBar {
    pub date: NaiveDate,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub adj_close: f64,
    pub volume: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataProvenance {
    YahooFinanceLive,
    YahooFinanceCached,
    SyntheticReference,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetSeries {
    pub symbol: String,
    pub name: String,
    pub asset_class: String,
    pub currency: String,
    pub provenance: DataProvenance,
    pub fetched_at: DateTime<Utc>,
    pub bars: Vec<OhlcvBar>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketDataset {
    pub dates: Vec<NaiveDate>,
    pub symbols: Vec<String>,
    /// Row-major: prices[t][asset_idx] (adjusted close in USD)
    pub prices: Vec<Vec<f64>>,
    /// USD/CLP exchange rate for each date
    pub usd_clp: Vec<f64>,
    /// Benchmark index in `symbols` (typically SPY)
    pub benchmark_symbol: String,
    /// True ONLY when benchmark_symbol is an authentic S&P 500 proxy (e.g. SPY/VOO/^GSPC).
    #[serde(default)]
    pub benchmark_is_sp500: bool,
    /// Explicit machine-readable provenance classification.
    #[serde(default = "default_provenance")]
    pub provenance: DataProvenance,
    pub provenance_note: String,
    pub updated_at: DateTime<Utc>,
}

fn default_provenance() -> DataProvenance {
    DataProvenance::SyntheticReference
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquityPoint {
    pub date: NaiveDate,
    pub equity_usd: f64,
    pub equity_clp: f64,
    pub drawdown: f64,
    pub benchmark_equity_usd: f64,
    pub daily_return: f64,
    pub weights: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceMetrics {
    pub total_return: f64,
    pub cagr: f64,
    pub volatility: f64,
    pub sharpe: f64,
    pub sortino: f64,
    pub calmar: f64,
    pub max_drawdown: f64,
    pub var_95: f64,
    pub cvar_95: f64,
    pub alpha: f64,
    pub beta: f64,
    pub excess_return_vs_bench: f64,
    pub turnover_annual: f64,
    pub total_fees_usd: f64,
    pub total_return_clp: f64,
    pub fx_return_clp: f64,
    pub asset_return_usd: f64,
    pub skewness: f64,
    pub kurtosis: f64,
    pub deflated_sharpe_ratio: f64,
    pub sample_days: usize,
    pub final_equity_usd: f64,
    pub final_equity_clp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestResult {
    pub strategy_id: String,
    pub strategy_name: String,
    pub family: String,
    pub fee_model: String,
    pub description: String,
    pub metrics: PerformanceMetrics,
    pub oos_sharpe: f64,
    pub oos_return: f64,
    pub is_sharpe: f64,
    pub pbo_estimate: f64,
    pub verdict: ResearchVerdict,
    pub verdict_reason: String,
    pub equity_curve: Vec<EquityPoint>,
    pub latest_weights: Vec<(String, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ResearchVerdict {
    Promoted,
    Watch,
    RejectedOverfit,
    InferiorToBenchmark,
    Benchmark,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioConfig {
    pub id: Uuid,
    pub name: String,
    pub initial_capital_usd: f64,
    pub base_currency: String,
    pub symbols: Vec<String>,
    /// Initial weights summing to 1.0
    pub initial_weights: Vec<f64>,
    pub fee_model: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecommendationStatus {
    Pending,
    Accepted,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeLeg {
    pub symbol: String,
    /// Positive = BUY, Negative = SELL
    pub action: String,
    pub current_weight: f64,
    pub target_weight: f64,
    pub delta_usd: f64,
    pub estimated_shares: f64,
    pub estimated_fee_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recommendation {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub strategy_id: String,
    pub strategy_name: String,
    pub rationale: String,
    pub uncertainty_note: String,
    pub expected_turnover: f64,
    pub total_estimated_fee_usd: f64,
    pub risk_approved: bool,
    pub risk_notes: Vec<String>,
    pub status: RecommendationStatus,
    pub decided_at: Option<DateTime<Utc>>,
    pub owner_note: Option<String>,
    pub legs: Vec<TradeLeg>,
    pub counterfactual_delta_if_rejected: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualFill {
    pub id: Uuid,
    pub executed_at: DateTime<Utc>,
    pub broker: String,
    pub symbol: String,
    pub side: String,
    pub shares: f64,
    pub price_usd: f64,
    pub fee_usd: f64,
    pub fx_rate_clp: f64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounterfactualRow {
    pub id: String,
    pub label: String,
    pub purpose: String,
    pub family: String,
    pub final_equity_usd: f64,
    pub final_equity_clp: f64,
    pub total_return: f64,
    pub cagr: f64,
    pub sharpe: f64,
    pub max_drawdown: f64,
    pub total_fees_usd: f64,
    pub delta_vs_sp500_usd: f64,
    pub delta_vs_original_usd: f64,
    pub verdict: ResearchVerdict,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounterfactualSuite {
    pub generated_at: DateTime<Utc>,
    pub initial_capital_usd: f64,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub start_usd_clp: f64,
    pub end_usd_clp: f64,
    pub pbo_across_strategies: f64,
    pub num_trials: usize,
    pub rows: Vec<CounterfactualRow>,
    pub backtests: Vec<BacktestResult>,
    pub honest_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchExperimentRecord {
    pub id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub hypothesis: String,
    pub strategy_id: String,
    pub is_sharpe: f64,
    pub oos_sharpe: f64,
    pub dsr: f64,
    pub pbo: f64,
    pub excess_return_vs_bench: f64,
    pub verdict: ResearchVerdict,
    pub conclusion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PredictionMarketItem {
    pub id: String,
    pub question: String,
    pub yes_probability: Option<f64>,
    pub volume_usd: f64,
    pub liquidity_usd: f64,
    pub end_date: Option<String>,
    pub source: String,
    pub url: String,
}
