<div align="center">

# RoyoQuant

**Autonomous Quantitative Financial Intelligence**  
*Investigar, aprender y demostrar.*

[![License: MIT](https://img.shields.io/badge/License-MIT-10b981.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Core-Rust_1.97-f97316.svg)](crates/royoquant-core)
[![Frontend](https://img.shields.io/badge/UI-React_18_+_TypeScript-3b82f6.svg)](web)
[![Tests](https://img.shields.io/badge/Tests-14%2F14_PASS-10b981.svg)](crates/royoquant-core)
[![Safety](https://img.shields.io/badge/Live_Trading-LOCKED_OFF-6366f1.svg)](crates/royoquant-core/src/risk.rs)

</div>

---

## Estado Actual del Proyecto — Infografía (v0.1.0)

<p align="center">
  <img src="docs/assets/royoquant-status-infographic.svg" alt="RoyoQuant v0.1.0 Status Infographic" width="100%" />
</p>

> **Aviso de Rigor y Seguridad:** RoyoQuant `v0.1.0` opera **exclusivamente** en modo de investigación, backtesting histórico causal, simulación prospectiva y apoyo a ejecución manual (**XTB Chile**). No almacena credenciales bancarias ni de bróker, no firma transacciones y tiene el trading real **bloqueado por código**. La rentabilidad positiva es un objetivo de investigación; la honestidad estadística y el rechazo de estrategias débiles son criterios exigibles de aceptación.

---

## ¿Qué hace RoyoQuant?

RoyoQuant es un **laboratorio abierto de investigación financiera cuantitativa** diseñado en **Rust** con una interfaz web interactiva (**React + TypeScript + Recharts**). Nace para responder una pregunta concreta con evidencia verificable:

> *¿Generan valor real las estrategias cuantitativas, los portafolios universales, los datos alternativos y la IA después de descontar costos, riesgo, impuestos cambiarios y sobreajuste — o conviene mantener un índice pasivo como el S&P 500?*

### Capacidades implementadas en `v0.1.0`

| Capacidad | Implementación | Estado |
| :--- | :--- | :---: |
| **Motor cuantitativo determinista** | [`royoquant-core`](crates/royoquant-core): **16 estrategias estrictamente causales** (9 base + 7 patrimoniales/pedagógicas: `fixed_mix`, `sma_trend_filter`, `dual_momentum`, `volatility_target`, `tsmom_vol_scaled`, `seasonal_halloween`, `turn_of_month`) con soporte explícito de `execution_lag=1`, efectivo (`allows_cash()`) y factoría ACA `build_strategy`. | ✅ Activo |
| **Rigor anti-sobreajuste** | **Deflated Sharpe Ratio (DSR)** (asimetría, curtosis, longitud $T$, $N$ ensayos) + **Probability of Backtest Overfitting (PBO)** vía **CSCV** (Bailey, Borwein, López de Prado & Zhu). | ✅ Activo |
| **Evaluación contrafactual paralela** | Compara simultáneamente S&P 500 TR, cartera original, CRP, Cover Universal, estrategias individuales y ensamblaje adaptativo bajo capital, fechas, divisas y comisiones idénticas. | ✅ Activo |
| **Doble moneda (USD y CLP)** | Separa matemáticamente el retorno del activo en USD del efecto cambiario (`CLP=X`): $(1+R_{\text{CLP}}) = (1+R_{\text{USD}})(1+R_{\text{FX}})$. | ✅ Activo |
| **Costos reales pluggables (ACA)** | `XtbChileFeeModel` (0% hasta €100k/mes, 0,2% mín. €10 sobre el límite, 0,5% recargo FX), `ZeroFeeBenchmark` y `CryptoPerpFeeModel`. | ✅ Activo |
| **Firewall de riesgo independiente** | Límite de concentración, circuit breaker de drawdown, apalancamiento máximo 1.0x y **Kill-Switch** manual aislado de agentes e LLMs. | ✅ Activo |
| **Ledger de auditoría inmutable** | Registro *append-only* encadenado con **SHA-256** (inspirado en `tradememory-protocol`) con verificación de integridad `verify_chain()`. Registra experimentos exitosos **y fallidos**. | ✅ Activo |
| **Datos públicos en vivo (read-only)** | **Yahoo Finance** (OHLCV + cierre ajustado + `CLP=X`) y **Polymarket Gamma API** (probabilidades implícitas, solo lectura). | ✅ Activo |
| **Laboratorios especializados** | Stress-test de **Crypto 15m Breakout** (`SOL`/`SUI`/`HYPE`, 1x–25x apalancamiento) y simulador **Avellaneda-Stoikov (2008)** de Market Making. | ✅ Activo |
| **Biblioteca abierta de estrategias** | [`library/`](library/SCHEMA.md): **55 fichas JSON** (44 adaptadas de `awesome-claude-trading` bajo CC BY 4.0 + 11 propias de `royoquant-core`/labs, incl. `fed-event-straddle-forex`), con validación anti-autocertificación, linaje (`lineage.parent`) y atribución explícita ([ATTRIBUTION.md](library/ATTRIBUTION.md)). | ✅ Activo |
| **Forex & Fed Straddle Lab** | `crates/royoquant-core/src/labs.rs` + pestaña **Forex & Fed Lab**: velas japonesas, *stop-loss*, *take-profit*, apalancamiento y escenarios Fed comparando *mundo ideal vs mundo real* (*whipsaw*, *gap*, spread 4× y *slippage*). | ✅ Activo |
| **Máquina del Tiempo anti-leakage** | `crates/royoquant-core/src/replay.rs` + pestaña **Máquina del Tiempo**: truncamiento físico del lado del servidor para decidir solo con información pasada y compararse contra el S&P 500. | ✅ Activo |
| **CLI para principiantes** | `cargo run --bin royoquant-cli -- library list \| validate \| show <id> \| eval <id> [--lag 1]`. | ✅ Activo |
| **Prompts socráticos para IA** | [docs/prompts-agentes-ia.md](docs/prompts-agentes-ia.md): `/learn`, `/quiz`, `/critique`, `/explain` y `/experiment` adaptados (MIT) para Pi, OpenCode y agentes compatibles con ACA. | ✅ Activo |
| **Interfaz web profesional** | 9 módulos: *Overview*, *Biblioteca (55)*, *Máquina del Tiempo*, *Forex & Fed Lab*, *Counterfactuals*, *Research Lab*, *XTB Manual Desk*, *Markets & Labs*, *Risk & Ledger* con selector instantáneo USD/CLP. | ✅ Activo |

---

## Primeros Resultados Verificados (Ventana Real de 2 Años)

Datos obtenidos en vivo desde **Yahoo Finance** (500 días bursátiles alineados: `SPY`, `QQQ`, `TLT`, `GLD`, `VT`, `BTC-USD`, FX `CLP=X` = `1013.29 CLP/USD`).

| Cartera / Estrategia | Retorno Total (USD) | Sharpe | Max Drawdown | Veredicto Científico |
| :--- | ---: | ---: | ---: | :--- |
| **S&P 500 TR (`SPY`, 0% fee)** | **+28.45%** | **0.80** | -18.76% | `BENCHMARK` |
| Risk Parity (Inverse Vol) | +17.65% | 0.73 | -11.91% | `INFERIOR_TO_BENCHMARK` |
| Markowitz Min-Var (Shrinkage) | +14.75% | 0.75 | **-10.71%** | `INFERIOR_TO_BENCHMARK` |
| Buy & Hold (Original) | +13.62% | 0.48 | -15.76% | `INFERIOR_TO_BENCHMARK` |
| Constant Rebalanced (CRP) | +13.16% | 0.48 | -16.97% | `INFERIOR_TO_BENCHMARK` |
| Thomas Cover Universal Portfolio | +12.47% | 0.47 | -17.35% | `INFERIOR_TO_BENCHMARK` |
| Exponentiated Gradient (EG) | +11.76% | 0.45 | -17.74% | `INFERIOR_TO_BENCHMARK` |
| Momentum & Trend (126d) | +11.21% | 0.55 | -17.84% | `INFERIOR_TO_BENCHMARK` |
| Adaptive Regime Ensemble | +7.84% | 0.41 | -16.21% | `INFERIOR_TO_BENCHMARK` |
| Statistical Mean Reversion (20d) | -19.51% | -0.10 | -33.04% | `REJECTED_OVERFIT` |

- **Riesgo de sobreajuste (CSCV PBO):** `55.7%` en 9 ensayos.
- **Conclusión honesta:** En esta ventana, mantener el **S&P 500 pasivo** superó a las 9 estrategias activas netas de costos XTB. Markowitz Min-Var y Risk Parity destacaron por menor *drawdown* (`-10.71%` y `-11.91%`), pero no superaron el retorno del índice. **El sistema no promueve estrategias sin ventaja estadística demostrada.**

### Stress-test de hipótesis cripto (15m Breakout, simulación)
Evaluación con comisiones *taker*, *slippage* y choques de cola (no representa rendimiento histórico real):
- `1x`: `-8.4%` (MDD `-26.7%`)
- `3x`: `-30.9%` (MDD `-63.8%`)
- `5x`: `-54.8%` (MDD `-84.1%`)
- `10x`: **`LIQUIDADO (-100%)`**
- `25x`: **`LIQUIDADO (-100%)`**

---

## Arquitectura (Fundamentos II · POI · DOI · ACA)

```mermaid
flowchart LR
    subgraph Data["Fuentes Públicas (Read-Only)"]
        YF["Yahoo Finance\n(OHLCV + CLP=X)"]
        PM["Polymarket\n(Gamma API)"]
    end

    subgraph Core["royoquant-core (Rust determinista)"]
        STR["9 Estrategias\n(Cover, Markowitz, etc.)"]
        STA["Rigor Estadístico\n(DSR + CSCV PBO)"]
        FEE["Costos Pluggables\n(XTB Chile / Crypto)"]
        RSK["Risk Firewall\n(Límites duros)"]
        LED["Audit Ledger\n(SHA-256 chain)"]
    end

    subgraph Server["royoquant-server (Axum)"]
        API["REST API\n/api/*"]
        FS["Persistencia local\ndata/ (gitignored)"]
    end

    UI["Dashboard Web\nReact 18 + TS + Recharts"]

    YF --> API
    PM --> API
    API --> STR --> STA --> FEE --> RSK --> LED --> FS
    API <--> UI
```

Consulta [docs/architecture.md](docs/architecture.md) para los contratos de capacidad **ACA** y las garantías anti-leakage (*Profit Mirage*, arXiv:2510.07920).

---

## Estructura del Repositorio

```text
RoyoQuant/
├── crates/
│   ├── royoquant-core/     # Matemáticas, estrategias, DSR/PBO, riesgo, ledger SHA-256, labs
│   └── royoquant-server/   # API REST Axum, conectores Yahoo/Polymarket, persistencia atómica
├── web/                    # Dashboard interactivo React 18 + TypeScript + Vite + Recharts
└── docs/
    ├── assets/
    │   └── royoquant-status-infographic.svg
    ├── architecture.md          # Contratos II / POI / DOI / ACA
    ├── literature-and-repos.md  # Auditoría científica y de 5 repositorios GitHub
    └── dallas-deployment.md     # Guía de despliegue en servidor Linux dedicado
```

---

## Inicio Rápido

### Requisitos
- **Rust** 1.80+ (`cargo`)
- **Node.js** 20+ (`npm`)

### 1. Ejecutar pruebas unitarias y estadísticas
```bash
cargo test --workspace
```

### 2. Compilar la interfaz web
```bash
cd web
npm install
npm run build
cd ..
```

### 3. Iniciar RoyoQuant
```bash
cargo run --release -p royoquant-server
```
Abre **`http://127.0.0.1:8787`** en tu navegador.

### Variables de entorno

| Variable | Por defecto | Propósito |
| :--- | :--- | :--- |
| `ROYOQUANT_BIND` | `127.0.0.1:8787` | Dirección de escucha HTTP |
| `ROYOQUANT_DATA_DIR` | `./data` | Estado persistido, caché y ledger JSONL |
| `ROYOQUANT_WEB_DIR` | `./web/dist` | Ruta del frontend compilado |
| `ROYOQUANT_LIVE_DATA` | `true` | Activa consultas públicas en vivo (`false` = modo offline) |

---

## Fundamentos Científicos y Repositorios Auditados

Revisión completa en [docs/literature-and-repos.md](docs/literature-and-repos.md):

- **Papers clave:** Cover (1991), Markowitz (1952), Fama & French (2015), Asness et al. (2013), Guidolin & Timmermann (2007), Bailey, Borwein, López de Prado & Zhu (2014–2016), Microsoft Research *R&D-Agent-Quant* (NeurIPS 2025), *Profit Mirage* (arXiv:2510.07920), Avellaneda & Stoikov (2008), Stoikov (2018), Wolfers & Zitzewitz (2004), Kaminski & Lo (2014).
- **Repositorios auditados:** `microsoft/RD-Agent` (MIT), `TauricResearch/TradingAgents` (Apache-2.0), `tradermonty/claude-trading-skills`, `mnemox-ai/tradememory-protocol`, `alsk1992/CloddsBot` (aislado de ejecución real).

---

## Formación — Curso de 6 Meses

> **Construye tu propio laboratorio de inversiones con inteligencia artificial**  
> *Aprende a construir tu propio equipo de analistas financieros con IA, aunque nunca hayas programado ni invertido en la bolsa.*

<p align="center">
  <img src="docs/assets/royoquant-curso-6-meses.svg" alt="Infografía del curso de 6 meses de RoyoQuant" width="100%" />
</p>

Todo el material formativo está versionado dentro de este repositorio:

- [Filosofía educativa y modelo de negocio](docs/filosofia-educativa-y-modelo.md) — Pilar fundacional: software gratuito (MIT) + formación comercial para adquirir conocimiento financiero, capacidad de construcción con IA y patrimonio tecnológico propio.
- [Programa comercial, malla y mensaje de invitación](docs/curso-6-meses.md) — Los 6 meses paso a paso, los 3 activos propios, Biblioteca (54 fichas) y Máquina del Tiempo.
- [Roadmap técnico alineado al curso](docs/roadmap-curso.md) — Qué ya está listo hoy y qué sigue (`v0.2` onboarding/CI/`lightweight-charts`, `v0.3` FRED/SEC EDGAR, `v0.4` Alpaca *paper trading*).
- [Prompts socráticos para agentes IA](docs/prompts-agentes-ia.md) — `/learn`, `/quiz`, `/critique`, `/explain` y `/experiment` listos para Pi u OpenCode.
- [Auditoría independiente de `awesome-claude-trading`](validation/ritonchain-audit/REPORT.md) — Verificación reproducible de `qtlib.py` (H1 temporalidad **confirmado**, H2 rotación **>11× subestimada**) y los 13 scripts Python (`0/13` con fuga futura en permutación), con `qtlib_fixed.py`.
- [Atribución y licencias](library/ATTRIBUTION.md) — CC BY 4.0 / MIT para adaptaciones de `@RitOnchain`; `hft.md` solo enlazado (sin licencia abierta explícita).
- [Landing page del curso](docs/landing/index.html) — Página autocontenida en HTML/CSS lista para publicar directamente con **GitHub Pages**.

---

## Hoja de Ruta

- [x] **v0.1.0** — Motor Rust determinista, 9 estrategias, DSR/PBO, dual USD/CLP, fee model XTB Chile, ledger SHA-256, Yahoo Finance + Polymarket read-only, stress-test cripto, simulador Avellaneda-Stoikov, dashboard web de 6 pestañas.
- [ ] **v0.2.0** — Operación continua en servidor Linux dedicado (`dallas-node1`, Ryzen 9 7950X / 128 GB RAM) detrás de Cloudflare Tunnel.
- [ ] **v0.3.0** — Datos fundamentales/SEC EDGAR, series macroeconómicas (FRED) y evaluación empírica de LLM opt-in (midiendo su aporte marginal real vs costo).
- [ ] **v0.4.0** — Seguimiento prospectivo en *paper trading* de larga duración y conectores de solo lectura/simulación para Alpaca e Interactive Brokers.

---

## Licencia

Publicado bajo la [Licencia MIT](LICENSE) © 2026 **RoyoTech**.
