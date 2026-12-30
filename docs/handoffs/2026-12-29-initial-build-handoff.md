# Handoff de cierre de sesión — RoyoQuant (`v0.1.0`)

**Fecha:** 2026-12-29  
**Repositorio:** `https://github.com/RoyoTech/RoyoQuant` (**privado**, rama `main`)  
**Reemplaza:** Ninguno (primer handoff del proyecto).

---

## §1. Re-verificación rápida y detector de regresión

```powershell
Set-Location "c:\wordpress-lab\wp-content\proyectos\RoyoQuant"
git status --short                              # esperado: vacío
git log -n 1 --oneline                          # esperado: >= 9739857 (antes de este handoff)
gh repo view RoyoTech/RoyoQuant --json isPrivate,defaultBranchRef  # esperado: isPrivate=true, main
Invoke-RestMethod "http://127.0.0.1:8787/api/health"               # esperado: ledger_valid=true, live_trading_enabled=false
& "$env:USERPROFILE\.cargo\bin\cargo.exe" test --workspace --quiet # esperado: 11 passed; 0 failed
```

**Detector de regresión:** si `ledger_valid` pasa a `false` tras reiniciar `royoquant-server`, revisar serialización canónica en `crates/royoquant-core/src/ledger.rs`.

---

## §2. Riesgo / restricción activa

- `live_trading_enabled` está **bloqueado por código en `false`** (`crates/royoquant-core/src/risk.rs` y `crates/royoquant-server/src/main.rs`). No conectar credenciales reales ni habilitar ejecución automática sin autorización explícita del propietario.
- El repositorio está en visibilidad **`PRIVATE`** en GitHub por instrucción explícita del dueño. No cambiarlo a público sin su orden.
- `data/` y `*.jsonl` están excluidos en `.gitignore` y contienen estado financiero local; no commitear.

---

## §3. Estado verificado vs pendiente

| Componente | Estado | Evidencia real |
| :--- | :---: | :--- |
| Motor Rust (`crates/royoquant-core`) | ✅ Verificado | `11 passed; 0 failed` (`0.39s`): causalidad sin *lookahead*, simplex, `benchmark_is_sp500`, tarifas XTB Chile, DSR, CSCV PBO, FX USD/CLP, `RiskFirewall`, `canonical_json` SHA-256 ledger, `discovery` |
| API + datos en vivo (`crates/royoquant-server`) | ✅ Verificado | `http://127.0.0.1:8787/api/health` OK, `ledger_valid=true`, `14` entradas, Yahoo Finance live (`SPY, QQQ, TLT, GLD, VT, BTC-USD` + `CLP=X`), Polymarket Gamma read-only, errores de persistencia propagados como HTTP `500` |
| Motor de descubrimiento (`POST /api/research/discover`) | ✅ Verificado | Ejecutado en vivo: `7` candidatos, `25` ensayos acumulados, `PBO=18.6%`, `0` promovidos / `7` refutados (incluyendo stress-test 2× comisiones) |
| Dashboard web (`web/`) + Landing (`docs/landing/index.html`) | ✅ Compilado | `tsc && vite build` (0 errores), restyleado con `estetica-dashboard-iaaplicada` (papel cálido `#f4f1ea`, verde riego `#0b6b55`, oro `#c99a3f`) |
| Infografías SVG (`docs/assets/*.svg`) | ✅ Publicadas | `royoquant-status-infographic.svg` y `royoquant-curso-6-meses.svg` en GitHub |
| Pilar educativo y modelo comercial | ✅ Documentado | `docs/filosofia-educativa-y-modelo.md`, `docs/curso-6-meses.md`, `docs/roadmap-curso.md` |
| Despliegue continuo en `dallas-node1` | ⬜ Pendiente | Blueprint en `docs/dallas-deployment.md`; requiere autorización del dueño |
| Conectores FRED / SEC EDGAR / LLM opt-in (`v0.3.0`) | ⬜ Pendiente | No implementados aún |
| Alpaca Paper Trading (`v0.4.0`) | ⬜ Pendiente | No implementado aún |
| Seguimiento prospectivo longitudinal (90+ días) | ⬜ Pendiente | Requiere operación continua |

---

## §4. Decisiones del dueño (no resolver unilateralmente)

1. Autorizar o no el despliegue de `v0.2.0` en `dallas-node1` (Ryzen 9 7950X / 128 GB RAM) detrás de Cloudflare Tunnel.
2. Cuándo volver a abrir `RoyoTech/RoyoQuant` a público (actualmente **privado**).
3. Definir canal real de recepción para el formulario privado de `Formación RoyoQuant` en `docs/landing/index.html` (hoy genera solicitud local copiable sin backend ni rastreadores).
4. Prioridad entre **v0.2** (onboarding cero fricción + CI GitHub Actions), **v0.3** (FRED + SEC EDGAR + LLM opt-in) y **v0.4** (Alpaca *paper trading*).

---

## §5. Commits clave de esta sesión

- `76a1e19` — build inicial de `royoquant-core`, `royoquant-server`, `web/` y docs
- `0bc2cb8` — README en español + infografía `v0.1.0`
- `68a5a32` — curso de 6 meses, roadmap alineado y landing page
- `dc37367` — infografía SVG del curso de 6 meses
- `5866059` — rediseño con `estetica-dashboard-iaaplicada`
- `08df2c7` — fixes de `benchmark_is_sp500`, persistencia HTTP `500`, motor `discovery.rs`, tests causales y formulario privado
- `389b8ae` — fix de serialización canónica JSON para integridad SHA-256 tras reinicio
- `9739857` — pilar fundacional `docs/filosofia-educativa-y-modelo.md`

---

## §6. Skills sugeridas para la próxima sesión

- `fundamentos` (II · POI · DOI · ACA)
- `estetica-dashboard-iaaplicada` (si se toca UI, gráficas o infografías)
- `handoff-cierre-sesion` (al cerrar la siguiente sesión)
