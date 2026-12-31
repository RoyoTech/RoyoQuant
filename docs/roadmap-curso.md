# Roadmap Técnico de RoyoQuant Priorizado para el Curso (6 Meses)

Este roadmap ordena las versiones de **RoyoQuant** para que cada módulo del [curso de 6 meses](curso-6-meses.md) cuente con herramientas reales, verificadas y auditables.

---

## Completado — `v0.1.0` + Evolución de Biblioteca y Reproducción ✅

- Motor determinista en Rust (`royoquant-core`) con **16 estrategias causales** (9 originales + 7 patrimoniales/pedagógicas: `fixed_mix`, `sma_trend_filter`, `dual_momentum`, `volatility_target`, `tsmom_vol_scaled`, `seasonal_halloween`, `turn_of_month`).
- Factoría ACA `build_strategy(id, params)` y soporte explícito de **`execution_lag = 1`** (cierre siguiente) y efectivo (`allows_cash()`).
- **Biblioteca Abierta y Evolutiva (`library/`)**: **55 fichas JSON** (44 adaptadas de `awesome-claude-trading` + 11 propias de `royoquant-core`/labs, incluyendo `fed-event-straddle-forex`) con validación estricta anti-autocertificación y linaje (`lineage.parent`).
- **Forex & Fed Straddle Lab (`labs.rs` + `ForexLabTab.tsx`)**: simulador interactivo de **velas japonesas**, **Stop-Loss**, **Take-Profit**, apalancamiento y escenarios Fed (*whipsaw*, *gap*, tendencia limpia, lateral) comparando *mundo ideal vs mundo real* (spread 4× + slippage).
- **Máquina del Tiempo Anti-Leakage (`replay.rs`)**: truncamiento físico del lado del servidor para que ningún dato futuro llegue al navegador durante el ejercicio.
- **CLI para principiantes (`royoquant-cli`)**: `library list`, `library validate`, `library show <id>`, `library eval <id> [--lag N]`.
- **Auditoría independiente Python**: verificación de `qtlib.py` y los 13 scripts en `validation/ritonchain-audit/`.
- Dashboard web actualizado con pestañas **Biblioteca (55)**, **Máquina del Tiempo** y **Forex & Fed Lab** (además de *Overview*, *Counterfactuals*, *Research Lab*, *XTB Manual Desk*, *Markets & Labs*, *Risk & Ledger*).
- Validación anti-sobreajuste (**DSR** + **CSCV PBO**), doble moneda **USD/CLP**, costos **XTB Chile**, `RiskFirewall` (trading real bloqueado en `false`) y ledger **SHA-256**.

---

## Próximo — `v0.2.0` — Onboarding Cero Fricción & CI

- [ ] Scripts de inicio *one-command* para Windows, macOS y Linux.
- [ ] GitHub Actions CI (`cargo test --workspace`, `royoquant-cli library validate`, `npm run build`).
- [ ] Integración de **TradingView `lightweight-charts`** (Apache-2.0) para velas interactivas en la Máquina del Tiempo.
- [ ] Despliegue continuo opcional en servidor Linux dedicado (`dallas-node1`) detrás de Cloudflare Tunnel (ver [dallas-deployment.md](dallas-deployment.md)).

---

## Fase `v0.3.0` — Datos Macro, Fundamentales & Agentes IA Evaluables

- [ ] Conector público **FRED** (tasas, inflación, curva de rendimiento).
- [ ] Conector **SEC EDGAR** (estados financieros *point-in-time* para desbloquear fichas conceptuales).
- [ ] Capa opcional (**ACA**) para agentes LLM (**Pi**, **OpenCode**, Ollama, proveedores configurables) midiendo siempre el aporte marginal vs costo.

---

## Fase `v0.4.0` — Simulación Prospectiva de Largo Plazo (*Paper Trading*)

- [ ] Conector **Alpaca Paper Trading** (`paper-api.alpaca.markets`, adaptador pluggable ACA).
- [ ] Seguimiento prospectivo automatizado de 90+ días y reporte mensual de atribución USD/CLP.
- [ ] Guía de migración y exportación completa para garantizar la independencia tecnológica del alumno.
