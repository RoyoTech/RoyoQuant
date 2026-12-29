# Scientific Literature & Open-Source Repository Audit

## 1. Audited GitHub Reference Repositories

| Repository | License | Strengths / Patterns Reused | Risks / What We Isolate or Avoid |
| :--- | :--- | :--- | :--- |
| [`microsoft/RD-Agent`](https://github.com/microsoft/RD-Agent) | **MIT** | Iterative Hypothesis → Development → Feedback loop (`R&D-Agent-Quant`, NeurIPS 2025); adaptive scheduling across research directions; factor-model joint evaluation. | Heavy Python/LLM dependency footprint for core loop; RoyoQuant implements the hypothesis/experiment/refutation loop deterministically in Rust first, leaving LLM calls optional/pluggable. |
| [`TauricResearch/TradingAgents`](https://github.com/TauricResearch/TradingAgents) | **Apache-2.0** | Role separation (Fundamental, Sentiment, Technical, News analysts), adversarial **Bull vs Bear** dialectical critique, Risk Guardian & Fund Manager approval chain, explainable rationale output. | Pure LLM workflows risk pre-training leakage (*Profit Mirage*) and token cost exceeding alpha; RoyoQuant enforces deterministic risk firewalling and tracks AI operating cost explicitly. |
| [`tradermonty/claude-trading-skills`](https://github.com/tradermonty/claude-trading-skills) | Open-source skill packs | Modular "workshop, not a robot" human-in-the-loop discipline; strict confirmation step before backtest metrics; clean separation of indicator computation from narrative commentary. | File-based prompts alone lack hash-chained decision tracking, PBO/DSR statistics, and counterfactual ledgers. |
| [`mnemox-ai/tradememory-protocol`](https://github.com/mnemox-ai/tradememory-protocol) | Open-source MCP/Python | **Tamper-evident SHA-256 hash-chained decision log**; 3-tier episodic/semantic/historical memory; prospective plan tracking. | Adapted natively in Rust (`royoquant-core::ledger`) with zero external runtime dependencies and built-in chain verification exposed in the UI. |
| [`alsk1992/CloddsBot`](https://github.com/alsk1992/CloddsBot) | Open-source TS/Node | Cross-market Polymarket + Crypto connector concepts and latency/arbitrage research taxonomy. | **Isolated completely from live execution.** RoyoQuant uses Polymarket strictly read-only for collective probability research and never stores wallet keys or signs transactions. |

---

## 2. Core Scientific Papers Applied in RoyoQuant v0.1

| Paper | Applied Mechanism in RoyoQuant |
| :--- | :--- |
| **Cover (1991)** — *Universal Portfolios* | `UniversalPortfolio` strategy using simplex integration over constant-rebalanced portfolios (CRPs), applied **both** across financial assets and as a meta-allocator across heterogeneous sub-strategies. |
| **Helmbold, Schapire, Singer & Warmuth (1998)** — *On-Line Portfolio Selection Using Multiplicative Updates* | `ExponentiatedGradient` (O(N) fast online alternative to full Cover integration). |
| **Markowitz (1952)** — *Portfolio Selection* | `MarkowitzMinVar` and `MaxSharpe` using diagonal covariance shrinkage and long-only simplex projection. |
| **Asness, Moskowitz & Pedersen (2013)** — *Value and Momentum Everywhere* | `MomentumTrend` cross-asset/time-series momentum baseline combined with uncorrelated strategies. |
| **Guidolin & Timmermann (2007)** — *Asset Allocation Under Multivariate Regime Switching* | `RegimeSwitchingAdaptive` meta-strategy classifying market regimes (Risk-On Trend, High-Vol Defensive, Range/Mean-Reverting) and adapting sub-strategy weights dynamically. |
| **Bailey, Borwein, López de Prado & Zhu (2014–2016)** — *PBO & Deflated Sharpe Ratio* | `stats::deflated_sharpe_ratio` (skewness, kurtosis, $T$, $N$ trials) and `stats::probability_of_backtest_overfitting` (CSCV combinatorial splits). |
| **Li et al. (2025)** — *Profit Mirage* (`arXiv:2510.07920`) | Strict separation of deterministic mathematical backtesting from LLM reasoning; prospective timestamped recommendations before future outcomes exist. |
| **Avellaneda & Stoikov (2008) / Stoikov (2018) / Glosten & Milgrom (1985)** | `market_making` simulator implementing reservation price $r(s,q,t)$, optimal spread $\delta$, micro-price imbalance, and adverse-selection spread stress testing. |
| **Wolfers & Zitzewitz (2004)** — *Prediction Markets* | Read-only Polymarket Gamma/CLOB integration tracking implied probabilities and market expectations. |
| **Kaminski & Lo (2014)** — *When Do Stop-Loss Rules Stop Losses?* | Evaluates stop-loss/take-profit rules honestly in the Crypto Breakout Lab, including path-dependency, whipsaw drag, and leverage liquidation risk. |

## 3. Broker Fee Reference (XTB Chile)
- **Stocks & ETFs (OMI):** 0% commission up to 100,000 EUR monthly turnover; 0.2% (min 10 EUR) above.
- **Currency Conversion:** 0.5% markup on transactions in currencies different from account base currency; 0.5% weekday / 0.8% weekend for internal transfers.
- **Custody / Maintenance:** 0%.
