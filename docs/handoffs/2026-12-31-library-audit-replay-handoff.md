# Handoff de cierre de sesión — RoyoQuant (Biblioteca 55 + Auditoría + Máquina del Tiempo + Forex & Fed Lab)

**Fecha:** 2026-12-31  
**Repositorio:** `https://github.com/RoyoTech/RoyoQuant` (**público**, rama `main`, `isPrivate=false`)  
**Reemplaza:** `docs/handoffs/2026-12-31-library-audit-replay-handoff.md` (versión previa a `2d14dfd`: reportaba 54 fichas, 14 tests y 8 pestañas UI, y no incluía el *Forex & Fed Lab* ni la actualización práctica del programa de 6 meses).

---

## §1. Riesgo / restricción activa

- `live_trading_enabled` está **bloqueado por código en `false`** (`crates/royoquant-core/src/risk.rs` y `crates/royoquant-server/src/main.rs`). No conectar credenciales reales ni habilitar ejecución automática sin autorización explícita del propietario.
- Toda la operación del curso y del software se mantiene en **investigación, simulación y dinero virtual** (más registro manual opcional en *XTB Manual Desk*).
- `hft.md` **no** tiene repositorio ni licencia abierta explícita: solo enlazar, nunca copiar ni embeber.
- `data/` está en `.gitignore` y almacena estado local + evidencia generada (`data/evidence/`).

---

## §2. Re-verificación rápida y detector de regresión

```powershell
Set-Location "c:\wordpress-lab\wp-content\proyectos\RoyoQuant"
git status --short                                                # esperado: vacío
git log -n 1 --oneline                                            # esperado: >= 2d14dfd (antes de este handoff)
gh repo view RoyoTech/RoyoQuant --json isPrivate,defaultBranchRef # esperado: isPrivate=false, main
& "$env:USERPROFILE\.cargo\bin\cargo.exe" test --workspace --quiet # esperado: 16 passed; 0 failed
& "$env:USERPROFILE\.cargo\bin\cargo.exe" run --bin royoquant-cli -- library validate # esperado: Total 55, Ejecutables 19, VALID
```

**Detector de regresión:** si `library validate` reporta errores o claves prohibidas (`verdict`, `promoted`, `evidence`, `results`, `sharpe`, `cagr`, `returns`, `backtest`, `certified`, `score`, `rating`), revisar la última ficha añadida en `library/` o `data/strategies/`. Si `whipsaw_hits_both_stops_and_real_is_worse_than_ideal` falla, revisar `crates/royoquant-core/src/labs.rs`.

---

## §3. Estado verificado vs pendiente

| Componente | Estado | Evidencia real |
| :--- | :---: | :--- |
| **Motor Rust (`royoquant-core`)** | ✅ Verificado | `16 passed; 0 failed` (`0.33s`): causalidad, `execution_lag=1`, `allows_cash()`, 16 estrategias, DSR/PBO, FX USD/CLP, `RiskFirewall`, `AuditLedger` SHA-256, `library`, `replay`, `forex_tests`. |
| **Biblioteca Abierta (`library/`)** | ✅ Verificado | **55 fichas JSON** (44 de `awesome-claude-trading` CC BY 4.0 + 11 propias de `royoquant-core`/labs, incl. `fed-event-straddle-forex`), `19` mapeadas a Rust, `0` errores, `0` autocertificaciones (`royoquant-cli library validate`). Atribución en `library/ATTRIBUTION.md`. |
| **Auditoría independiente RitOnchain** | ✅ Verificado | `validation/ritonchain-audit/`: `qtlib_audit.py` (7/7), `scripts_audit.py`, `qtlib_fixed.py`, `REPORT.md`. **H1 confirmado** (ejecución mismo cierre), **H2 confirmado** (rotación >11× subestimada), **H8 refutado** (`0/13` con fuga futura). `.pyc` eliminado y agregado a `.gitignore`. |
| **Máquina del Tiempo (`replay.rs`)** | ✅ Verificado | Truncamiento físico del lado del servidor (`visible_dates.len() == cutoff_index + 1`). Probado en unit test y E2E HTTP (`cutoff=250 -> 271`). |
| **Forex & Fed Straddle Lab (`labs.rs` + `ForexLabTab.tsx`)** | ✅ Verificado | E2E HTTP en 4 escenarios (`USD/CLP`, \$1.000/punta, 5×, SL 0,45%, TP 1,20%): `whipsaw` ideal `-$45` vs real `-$83` (`double_stop=True`); `gap_up` ideal `+$37.50` vs real `-$16.59`; `clean_trend` ideal `+$37.50` vs real `+$14.46`; `quiet_chop` ideal `$0` vs real `-$4`. |
| **API (`royoquant-server`) + release build** | ✅ Verificado | `cargo build --release -p royoquant-server` OK. Endpoints E2E OK: `/api/health`, `/api/library`, `/api/library/:id/evaluate`, `/api/replay/*`, `/api/labs/forex-straddle`. |
| **Dashboard (`web/`)** | ✅ Compilado | `tsc && vite build` sin errores. 9 pestañas (*Overview*, *Biblioteca (55)*, *Máquina del Tiempo*, *Forex & Fed Lab*, *Counterfactuals*, *Research Lab*, *XTB Manual Desk*, *Markets & Labs*, *Risk & Ledger*). |
| **CLI (`royoquant-cli`) + Prompts IA** | ✅ Verificado | `library list \| validate \| show \| eval [--lag 1]` verificado; `docs/prompts-agentes-ia.md` (5 comandos MIT adaptados para Pi / OpenCode). |
| **Curso 6 meses, roadmap, landing y README** | ✅ Actualizado | `docs/curso-6-meses.md`, `docs/roadmap-curso.md`, `docs/landing/index.html`, `README.md`: 3 activos propios, *aprender practicando* y espacio explícito en Mes 3 para Forex, velas, SL/TP y reuniones de la Fed. |
| **Integración `lightweight-charts` (Apache-2.0)** | ⬜ Pendiente | Recomendado para velas interactivas en Máquina del Tiempo y Forex Lab (`v0.2.0`). |
| **CI GitHub Actions** | ⬜ Pendiente | `cargo test --workspace`, `royoquant-cli library validate`, `npm run build`. |
| **Descarga automática de universos faltantes** | ⬜ Pendiente | Hoy `royoquant-cli eval` avisa cuando faltan símbolos (p.ej. `IEF`, `EFA`, `VNQ`, `DBC`). |
| **FRED / SEC EDGAR (`v0.3.0`) y Alpaca *paper trading* (`v0.4.0`)** | ⬜ Pendiente | Aún no implementados; planificados en roadmap. |
| **Despliegue continuo en `dallas-node1`** | ⬜ Pendiente | Requiere autorización explícita del dueño. |

---

## §4. Decisiones del dueño (no resolver unilateralmente)

1. Autorizar o no el despliegue continuo de RoyoQuant en `dallas-node1` detrás de Cloudflare Tunnel.
2. Prioridad entre **CI + `lightweight-charts` + descarga de universos** (`v0.2.0`), **FRED / SEC EDGAR** (`v0.3.0`) o **Alpaca *paper trading*** (`v0.4.0`).
3. Definir el canal real de recepción de inscripciones del formulario en `docs/landing/index.html` (hoy solo genera texto local copiable).
4. Mantener `live_trading_enabled = false` y la prohibición de operar dinero real dentro del curso.

---

## §5. Commits clave de esta sesión

- `03e45e6` — Biblioteca de 54 fichas, auditoría independiente de `awesome-claude-trading`, Máquina del Tiempo anti-leakage, `royoquant-cli`, 7 estrategias nuevas, `execution_lag=1`, prompts socráticos y actualización de curso/landing/README.
- `2d14dfd` — *Forex & Fed Straddle Lab* (Rust + API + velas interactivas), ficha #55 `fed-event-straddle-forex`, malla práctica de 6 meses con Mes 3 de Forex/Fed, y limpieza de `__pycache__/`.

---

## §6. Skills sugeridas para la próxima sesión

- `fundamentos` (II · POI · DOI · ACA)
- `estetica-dashboard-iaaplicada` (si se retoca UI o landing)
- `handoff-cierre-sesion` (al cerrar la siguiente sesión)
