export interface PerformanceMetrics {
  total_return: number;
  cagr: number;
  volatility: number;
  sharpe: number;
  sortino: number;
  calmar: number;
  max_drawdown: number;
  var_95: number;
  cvar_95: number;
  alpha: number;
  beta: number;
  excess_return_vs_bench: number;
  turnover_annual: number;
  total_fees_usd: number;
  total_return_clp: number;
  fx_return_clp: number;
  asset_return_usd: number;
  skewness: number;
  kurtosis: number;
  deflated_sharpe_ratio: number;
  sample_days: number;
  final_equity_usd: number;
  final_equity_clp: number;
}

export interface EquityPoint {
  date: string;
  equity_usd: number;
  equity_clp: number;
  drawdown: number;
  benchmark_equity_usd: number;
  daily_return: number;
  weights: number[];
}

export interface BacktestResult {
  strategy_id: string;
  strategy_name: string;
  family: string;
  fee_model: string;
  description: string;
  metrics: PerformanceMetrics;
  oos_sharpe: number;
  oos_return: number;
  is_sharpe: number;
  pbo_estimate: number;
  verdict: string;
  verdict_reason: string;
  equity_curve: EquityPoint[];
  latest_weights: [string, number][];
}

export interface CounterfactualRow {
  id: string;
  label: string;
  purpose: string;
  family: string;
  final_equity_usd: number;
  final_equity_clp: number;
  total_return: number;
  cagr: number;
  sharpe: number;
  max_drawdown: number;
  total_fees_usd: number;
  delta_vs_sp500_usd: number;
  delta_vs_original_usd: number;
  verdict: string;
}

export interface CounterfactualSuite {
  generated_at: string;
  initial_capital_usd: number;
  start_date: string;
  end_date: string;
  start_usd_clp: number;
  end_usd_clp: number;
  pbo_across_strategies: number;
  num_trials: number;
  rows: CounterfactualRow[];
  backtests: BacktestResult[];
  honest_summary: string;
}

export interface PortfolioConfig {
  id: string;
  name: string;
  initial_capital_usd: number;
  base_currency: string;
  symbols: string[];
  initial_weights: number[];
  fee_model: string;
  created_at: string;
}

export interface RiskLimits {
  max_single_position_weight: number;
  max_drawdown_breaker: number;
  max_leverage: number;
  max_data_staleness_hours: number;
  kill_switch_active: boolean;
  live_trading_enabled: boolean;
}

export interface LedgerVerification {
  valid: boolean;
  total_entries: number;
  head_hash: string;
  broken_at_index: number | null;
  message: string;
}

export interface OverviewResponse {
  portfolio: PortfolioConfig;
  dataset_meta: {
    symbols: string[];
    benchmark_symbol: string;
    num_days: number;
    start_date: string;
    end_date: string;
    start_usd_clp: number;
    end_usd_clp: number;
    provenance_note: string;
    updated_at: string;
  };
  latest_prices: { symbol: string; price_usd: number; daily_change: number }[];
  suite: CounterfactualSuite;
  experiments_count: number;
  recommendations_pending: number;
  manual_fills_count: number;
  risk_limits: RiskLimits;
  ledger_verification: LedgerVerification;
  operating_cost_usd_month: number;
}

export interface ExperimentRecord {
  id: string;
  timestamp: string;
  hypothesis: string;
  strategy_id: string;
  is_sharpe: number;
  oos_sharpe: number;
  dsr: number;
  pbo: number;
  excess_return_vs_bench: number;
  verdict: string;
  conclusion: string;
}

export interface TradeLeg {
  symbol: string;
  action: string;
  current_weight: number;
  target_weight: number;
  delta_usd: number;
  estimated_shares: number;
  estimated_fee_usd: number;
}

export interface Recommendation {
  id: string;
  created_at: string;
  strategy_id: string;
  strategy_name: string;
  rationale: string;
  uncertainty_note: string;
  expected_turnover: number;
  total_estimated_fee_usd: number;
  risk_approved: boolean;
  risk_notes: string[];
  status: 'pending' | 'accepted' | 'rejected';
  decided_at: string | null;
  owner_note: string | null;
  legs: TradeLeg[];
  counterfactual_delta_if_rejected: number | null;
}

export interface ManualFill {
  id: string;
  executed_at: string;
  broker: string;
  symbol: string;
  side: string;
  shares: number;
  price_usd: number;
  fee_usd: number;
  fx_rate_clp: number;
  note: string;
}

export interface LedgerEntry {
  index: number;
  timestamp: string;
  event_type: string;
  summary: string;
  payload: unknown;
  prev_hash: string;
  hash: string;
}

export interface PolymarketItem {
  id: string;
  question: string;
  yes_probability: number | null;
  volume_usd: number;
  liquidity_usd: number;
  end_date: string | null;
  source: string;
  url: string;
}

export interface CryptoLabReport {
  config: {
    initial_capital_usd: number;
    stop_loss_pct: number;
    take_profit_pct: number;
    volume_multiplier: number;
    taker_fee_bps: number;
    slippage_bps: number;
  };
  symbols_evaluated: string[];
  scenarios: {
    leverage: number;
    trades_executed: number;
    win_rate: number;
    profit_factor: number;
    final_equity_usd: number;
    total_return: number;
    max_drawdown: number;
    liquidated: boolean;
    total_fees_usd: number;
  }[];
  scientific_note: string;
}

export interface MmSimReport {
  final_pnl_usd: number;
  max_abs_inventory: number;
  fills_bid: number;
  fills_ask: number;
  adverse_selection_cost_usd: number;
  points: {
    step: number;
    mid_price: number;
    reservation_price: number;
    optimal_spread: number;
    inventory: number;
    pnl_usd: number;
  }[];
}
