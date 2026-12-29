# Roadmap Técnico de RoyoQuant Priorizado para el Curso (6 Meses)

Este roadmap ordena las siguientes versiones de **RoyoQuant** para que cada módulo del [curso de 6 meses](curso-6-meses.md) cuente con herramientas reales, simples y auditables desde el primer día.

---

## Estado Actual — `v0.1.0` ✅ (Completado)

Base científica y tecnológica lista para los **Meses 1, 2 y parte del 4**:
- Motor determinista en Rust (`royoquant-core`) con 9 estrategias causales (incluyendo **Thomas Cover Universal Portfolios** y **Markowitz Min-Var**).
- Validación anti-sobreajuste (**DSR** + **CSCV PBO**).
- Evaluación contrafactual paralela frente a S&P 500 TR y cartera original.
- Doble moneda **USD / CLP** con separación de retorno de activo vs efecto cambiario.
- Modelo de costos pluggable (`XtbChileFeeModel`, `ZeroFeeBenchmark`, `CryptoPerpFeeModel`).
- `RiskFirewall` independiente con trading real bloqueado por código.
- Ledger *append-only* encadenado con **SHA-256** (`verify_chain()`).
- Datos públicos en vivo read-only (**Yahoo Finance** + **Polymarket Gamma API**).
- Dashboard web de 6 pestañas (React 18 + TypeScript + Recharts).

---

## Fase `v0.2.0` — Onboarding Cero Fricción & Operación Continua (Meses 1–2)

Objetivo: que cualquier alumno **sin experiencia en programación** pueda levantar su laboratorio en minutos y verlo operando de forma estable.

- [ ] Script/guía de instalación paso a paso para Windows, macOS y Linux (*one-command start*).
- [ ] Modo docente / cohorte con dataset de ejemplo determinista (para clases sin depender de red o límites de API).
- [ ] Despliegue continuo opcional en servidor Linux dedicado (`dallas-node1`, Ryzen 9 7950X / 128 GB RAM) detrás de **Cloudflare Tunnel** (ver [dallas-deployment.md](dallas-deployment.md)).
- [ ] Pruebas automáticas CI en GitHub Actions (`cargo test` + `npm run build`).

---

## Fase `v0.3.0` — Inteligencia Fundamental, Macro & Agentes IA Evaluables (Meses 3–4)

Objetivo: habilitar investigación multidisciplinaria verificable sin caer en *Profit Mirage* (`arXiv:2510.07920`).

- [ ] Conector público **FRED** (tasas de interés, inflación, empleo, curva de rendimiento).
- [ ] Conector **SEC EDGAR** (estados financieros oficiales, balances, flujos de caja).
- [ ] Capa opcional (**ACA**) para agentes LLM (OpenCode / Pi / Ollama / proveedores configurables) que redacten hipótesis, análisis fundamental y debate *Bull vs Bear*, **siempre** con verificación determinista antes de registrar resultados.
- [ ] Comparación contrafactual explícita: **con IA vs sin IA** y **con Polymarket vs sin Polymarket**, midiendo costo de API frente a valor incremental real.

---

## Fase `v0.4.0` — Simulación Prospectiva & Paper Trading (Meses 5–6)

Objetivo: acompañar la transición desde *backtest* hacia simulación prospectiva en tiempo real sin arriesgar capital.

- [ ] Conector **Alpaca Paper Trading** (adaptador `BrokerAdapter` pluggable conforme a ACA, restringido inicialmente a cuentas `paper-api.alpaca.markets`).
- [ ] Registro automático de recomendaciones aceptadas vs rechazadas en el ledger SHA-256 con seguimiento de su desempeño posterior.
- [ ] Reporte mensual automático de atribución (activo, FX USD/CLP, comisiones, rotación y *alpha* neto vs S&P 500).
- [ ] Plantilla de proyecto final para que cada participante publique y mantenga su propia bifurcación de RoyoQuant.
