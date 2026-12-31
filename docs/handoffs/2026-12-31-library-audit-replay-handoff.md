# Handoff de cierre de sesión — RoyoQuant (Evolución Biblioteca + Auditoría + Máquina del Tiempo)

**Fecha:** 2026-12-31  
**Repositorio:** `https://github.com/RoyoTech/RoyoQuant` (**público**, rama `main`)  
**Reemplaza:** `docs/handoffs/2026-12-29-initial-build-handoff.md`

---

## §1. Re-verificación rápida y detector de regresión

```powershell
Set-Location "c:\wordpress-lab\wp-content\proyectos\RoyoQuant"
git status --short                                                # esperado: vacío
& "$env:USERPROFILE\.cargo\bin\cargo.exe" test --workspace --quiet # esperado: 14 passed; 0 failed
& "$env:USERPROFILE\.cargo\bin\cargo.exe" run --bin royoquant-cli -- library validate # esperado: Total 54, Ejecutables 19, VALID
```

---

## §2. Riesgo / restricción activa

- `live_trading_enabled` sigue **bloqueado por código en `false`** (`crates/royoquant-core/src/risk.rs` y `crates/royoquant-server/src/main.rs`).
- Operación exclusivamente de investigación, simulación y dinero virtual (XTB Chile manual).
- `data/` está en `.gitignore` y almacena estado local + evidencia generada (`data/evidence/`).
- No copiar código ni visualizaciones 3D de `hft.md` (sin licencia abierta explícita); solo enlazar.

---

## §3. Qué se construyó y verificó

| Componente | Estado | Evidencia real |
| :--- | :---: | :--- |
| **Motor Rust (`royoquant-core`)** | ✅ Verificado | `14 passed; 0 failed` (`0.34s`). `Strategy` trait evolucionado (`&str`, `allows_cash()`, `symbols`, `as_of`, `execution_lag`), factoría ACA `build_strategy()`, 16 estrategias (9 originales + 7 nuevas: `fixed_mix`, `sma_trend_filter`, `dual_momentum`, `volatility_target`, `tsmom_vol_scaled`, `seasonal_halloween`, `turn_of_month`). |
| **Biblioteca Abierta (`library/`)** | ✅ Validada | **54 fichas JSON** (44 de `awesome-claude-trading` bajo CC BY 4.0 + 10 de `royoquant-core` MIT), `19` mapeadas a Rust, `0` errores, `0` claves de autocertificación (`royoquant-cli library validate`). Atribución completa en `library/ATTRIBUTION.md`. |
| **Auditoría independiente RitOnchain** | ✅ Completa | `validation/ritonchain-audit/`: `qtlib_audit.py` (7/7), `scripts_audit.py`, `qtlib_fixed.py`, `REPORT.md`. **H1 confirmado** (ejecución mismo cierre), **H2 confirmado** (rotación >11× subestimada), **H8 refutado** (`0/13` con fuga futura en test de permutación). |
| **Máquina del Tiempo (`replay.rs`)** | ✅ Verificado | Truncamiento estricto del lado del servidor (`visible_dates.len() == cutoff_index + 1`). Probado por test unitario y E2E HTTP (`cutoff=250 -> 271`, `visible=251 -> 272`). |
| **API (`royoquant-server`) + release build** | ✅ Verificado | `cargo build --release -p royoquant-server` OK (`1m 13s`). Endpoints E2E OK: `/api/health` (`ledger_valid=true`, `live_trading=false`), `/api/library` (`54/19/valid`), `/api/library/:id/evaluate` (`lag=1`), `/api/replay/*`. |
| **Dashboard (`web/`)** | ✅ Compilado | `tsc && vite build` (0 errores). Nuevas pestañas **Biblioteca (54)** y **Máquina del Tiempo** integradas en `estetica-dashboard-iaaplicada`. |
| **CLI para principiantes (`royoquant-cli`)** | ✅ Verificado | `library list`, `library validate`, `library show <id>`, `library eval <id> [--lag 1]` (incluye aviso si faltan símbolos del universo en el dataset local). |
| **Curso, prompts, landing y README** | ✅ Actualizados | `docs/curso-6-meses.md`, `docs/roadmap-curso.md`, `docs/prompts-agentes-ia.md` (5 comandos MIT adaptados a Pi/OpenCode), `docs/landing/index.html`, `README.md`. Los 3 activos y *"El curso termina. El conocimiento y la tecnología se quedan contigo."* |

---

## §4. Pendientes sugeridos para próximas sesiones (`v0.2`–`v0.4`)

1. Integrar **TradingView `lightweight-charts`** (Apache-2.0) en la pestaña **Máquina del Tiempo** para velas interactivas.
2. Añadir workflow de CI en GitHub Actions (`cargo test --workspace`, `royoquant-cli library validate`, `npm run build`).
3. Descargar automáticamente los símbolos faltantes del universo de cada ficha (p.ej. `EFA`, `IEF`, `VNQ`, `DBC`) al evaluarla con datos en vivo.
4. Conectores **FRED** / **SEC EDGAR** (`v0.3.0`) y **Alpaca Paper Trading** (`v0.4.0`).
5. Despliegue continuo opcional en `dallas-node1` detrás de Cloudflare Tunnel (requiere autorización del dueño).
