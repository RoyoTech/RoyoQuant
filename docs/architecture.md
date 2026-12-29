# RoyoQuant — Architecture & Engineering Fundamentals

RoyoQuant applies four shared engineering fundamentals:

1. **II (Ingeniería de Intención):** Preserve the owner's core outcome—sustainable, risk-adjusted wealth growth proven by verifiable, counterfactual evidence—without confusing a suggested tool or hypothesis with an absolute rule.
2. **POI (Prompting Orientado a la Intención):** Keep methodology open where evidence decides (which strategies actually beat S&P 500 net of costs, whether ML/LLM/Polymarket add marginal value).
3. **DOI (Delegación Orientada a la Intención):** Autonomous research agents may formulate hypotheses, run experiments, and propose trades, **but** hold zero authority to relax risk limits, alter historical ledger entries, or execute live orders.
4. **ACA (Arquitectura de Capacidades Adaptativas):** Every major subsystem sits behind a clean, swappable contract so algorithms, fee models, data feeds, LLM providers, storage backends, and brokers can be replaced or reverted without rewriting the domain core.

## Capability Contracts

| Capability | Stable Contract | Current Implementation | Swappable Future Options |
| :--- | :--- | :--- | :--- |
| **Allocation Strategy** | `Strategy` trait (`name`, `family`, `target_weights`) | Buy&Hold, CRP, Markowitz, Cover Universal, Exponentiated Gradient, Momentum, Mean Reversion, Risk Parity, Regime-Switching Meta | ML Factor Models, Black-Litterman, Hierarchical Risk Parity, Bayesian Allocation |
| **Broker & Cost Model** | `FeeModel` trait (`estimate_cost`) | `XtbChileFeeModel`, `ZeroFeeBenchmark`, `CryptoPerpFeeModel` | Interactive Brokers, Alpaca, Hyperliquid |
| **Market Data Source** | `MarketDataProvider` | Yahoo Finance public chart API + deterministic cached/synthetic benchmark fallback (explicitly tagged with provenance) | Alpha Vantage, Polygon.io, FRED, SEC EDGAR, exchange WebSockets |
| **Prediction Intelligence** | `PredictionMarketProvider` | Polymarket public Gamma/CLOB REST API (read-only) | Kalshi, Metaculus |
| **Decision & Experiment Ledger** | `AuditLedger` (SHA-256 hash chain) | Append-only JSONL with full `verify_chain()` integrity check | PostgreSQL append-only + RFC 3161 external timestamping |
| **Risk Control** | `RiskFirewall` (independent deterministic module) | Position cap, drawdown circuit breaker, leverage cap, stale-data check, kill-switch | Multi-venue exposure aggregator, VaR stress throttle |
| **Persistence** | `AppStore` | Atomic JSON snapshot + JSONL ledger + cache files | PostgreSQL / SQLite |

## Anti-Leakage & Integrity Guarantees

1. **Temporal Causality:** At rebalancing index `t`, every `Strategy` receives strictly historical returns `[..t]`. Future prices `[t..]` are never visible to weight calculation.
2. **Profit Mirage Defense (arXiv:2510.07920):** LLM outputs never directly generate historical backtest trades or override deterministic calculations. Strategy backtests are purely mathematical and reproducible; prospective recommendations are timestamped *before* future returns occur.
3. **Immutable History:** Every portfolio creation, recommendation, human accept/reject decision, and experiment run (accepted **or** rejected) is chained via `SHA-256(index | timestamp | event_type | payload_json | prev_hash)`. Any retrospective tampering breaks `verify_chain()`.
4. **Honest Benchmark Superiority:** Every experiment and counterfactual explicitly reports excess return and Sharpe delta vs S&P 500 (`SPY`). When active strategies underperform passive indexing net of costs, RoyoQuant explicitly classifies them as `REJECTED` or `INFERIOR_TO_BENCHMARK`.
