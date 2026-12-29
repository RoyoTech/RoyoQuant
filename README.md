# RoyoQuant

> **Autonomous Quantitative Financial Intelligence**  
> *Investigar, aprender y demostrar.*

RoyoQuant is an open-source autonomous quantitative financial research laboratory engineered in **Rust** with an interactive **React + TypeScript** web interface. It integrates classical portfolio mathematics, online universal portfolio theory, statistical rigor against overfitting, tamper-evident decision auditing, counterfactual parallel portfolio evaluation, and read-only collective-intelligence connectors (such as Polymarket).

> **Research & Simulation Notice:** RoyoQuant v0.1 operates strictly in **research, historical backtesting, prospective simulation, and manual-execution support mode (XTB-ready)**. It does not connect to live brokerage order endpoints, hold financial credentials, or execute real trades. Positive returns are a research objective; scientific rigor, data provenance, and honest rejection of weak strategies are mandatory acceptance criteria.

---

## Core Capabilities

| Capability | Description |
| :--- | :--- |
| **Quantitative Strategy Engine (`royoquant-core`)** | Pluggable deterministic implementations of Buy & Hold, Constant Rebalanced Portfolio (CRP), Markowitz Minimum-Variance & Max-Sharpe (1952), **Thomas Cover Universal Portfolios (1991)** (both across assets and across sub-strategies), Exponentiated Gradient (Helmbold et al. 1998), Time-Series Momentum, Statistical Mean Reversion, Risk Parity (Inverse Volatility), and Regime-Switching Adaptive Meta-Allocation (Guidolin & Timmermann 2007). |
| **Anti-Overfitting Scientific Engine** | **Deflated Sharpe Ratio (DSR)** correcting for skewness, kurtosis, sample length, and multiple testing trials ($N$); **Probability of Backtest Overfitting (PBO)** via **Combinatorially Symmetric Cross-Validation (CSCV)** (Bailey, Borwein, López de Prado & Zhu); strict walk-forward temporal validation with zero lookahead bias. |
| **Counterfactual Parallel Portfolios** | Evaluates every alternative under identical capital, dates, dividends, FX, and fee assumptions: S&P 500 Total Return, Passive Replicable, Original Portfolio, Constant Rebalanced, Cover Universal, Individual Strategies, Adaptive Combined, System Recommendations (including **rejected** proposals), and Real Portfolio (manual XTB fills). |
| **Dual-Currency Attribution (USD & CLP)** | Tracks equity, returns, and drawdowns simultaneously in **USD** and **CLP**, mathematically separating pure asset performance from USD/CLP foreign-exchange effects. |
| **Broker Fee Modeling (ACA Pluggable)** | Includes `XtbChileFeeModel` (0% commission up to 100,000 EUR monthly turnover, 0.2% min 10 EUR above; 0.5% FX conversion fee), `ZeroFeeBenchmark`, and `CryptoPerpFeeModel` (maker/taker, slippage, funding). |
| **Tamper-Evident Audit Ledger** | Append-only **SHA-256 hash-chained** event log (inspired by `tradememory-protocol`) recording portfolios, recommendations, human accept/reject decisions, and every experiment run—including failed and discarded hypotheses. |
| **Independent Risk Firewall** | Hard deterministic limits (max single-position weight, max drawdown circuit breaker, max leverage, stale-data guard, manual kill-switch) isolated from research agents and LLMs. |
| **Specialized Research Labs** | **Crypto Breakout Hypothesis Lab** (15m breakout, volume ≥ 2.5× 30m avg, BTC trend alignment, SL 1.5%, TP 2.5%, 1x–25x leverage liquidation stress test) and **Avellaneda-Stoikov Market Making Simulator** (reservation price, optimal spread, Stoikov micro-price, adverse selection). |
| **Public Data Connectors (Read-Only)** | Yahoo Finance public chart API (OHLCV + adjusted close + USD/CLP FX) with local cache & provenance tagging, plus Polymarket public Gamma/CLOB API for implied prediction-market probabilities. |

---

## Architecture Overview

```text
RoyoQuant/
├── crates/
│   ├── royoquant-core/     # Pure deterministic Rust math, strategies, DSR/PBO, risk firewall, ledger, labs
│   └── royoquant-server/   # Axum REST API, public data connectors, autonomous research loop, persistence
├── web/                    # React 19 + TypeScript + Vite + Recharts quantitative dashboard
└── docs/
    ├── architecture.md          # II / POI / DOI / ACA capability contracts
    ├── literature-and-repos.md  # Audit of scientific papers & 5 reference GitHub repos
    └── dallas-deployment.md     # Operational blueprint for dedicated Linux host
```

---

## Quick Start

### Prerequisites
- **Rust** 1.80+ (`cargo`)
- **Node.js** 20+ (`npm`)

### 1. Run Unit & Scientific Verification Tests
```bash
cargo test --workspace
```

### 2. Build the Web Dashboard
```bash
cd web
npm install
npm run build
cd ..
```

### 3. Start RoyoQuant Server
```bash
cargo run --release -p royoquant-server
```
Open **`http://127.0.0.1:8787`** in your browser.

---

## Scientific & Open-Source Foundations

RoyoQuant explicitly builds upon peer-reviewed finance literature and open-source research audits (see [docs/literature-and-repos.md](docs/literature-and-repos.md)):

- **Cover (1991)** — *Universal Portfolios*
- **Markowitz (1952)** — *Portfolio Selection*
- **Fama & French (2015)** — *A Five-Factor Asset Pricing Model*
- **Asness, Moskowitz & Pedersen (2013)** — *Value and Momentum Everywhere*
- **Guidolin & Timmermann (2007)** — *Asset Allocation Under Multivariate Regime Switching*
- **Bailey, Borwein, López de Prado & Zhu (2014–2016)** — *Probability of Backtest Overfitting & Deflated Sharpe Ratio*
- **Microsoft Research (NeurIPS 2025)** — *R&D-Agent-Quant* (`microsoft/RD-Agent`, MIT)
- **Li et al. (2025)** — *Profit Mirage: Revisiting Information Leakage in LLM-based Financial Agents* (arXiv:2510.07920)
- **Avellaneda & Stoikov (2008)** / **Stoikov (2018)** — *Optimal Market Making & The Micro-Price*

---

## Configuration

| Environment Variable | Default | Purpose |
| :--- | :--- | :--- |
| `ROYOQUANT_BIND` | `127.0.0.1:8787` | HTTP server bind address |
| `ROYOQUANT_DATA_DIR` | `./data` | Directory for state snapshot, market cache, and hash-chained JSONL ledger |
| `ROYOQUANT_WEB_DIR` | `./web/dist` | Path to compiled frontend static assets |
| `ROYOQUANT_LIVE_DATA` | `true` | Enable read-only public Yahoo Finance & Polymarket fetching (`false` forces offline mode) |

---

## License

Released under the [MIT License](LICENSE).
