# Auditoría de `awesome-claude-trading` (RitOnchain) como referencia para RoyoQuant

- **Repositorio auditado:** `https://github.com/RitOnchain/awesome-claude-trading` (commit `4c1ddb2f9cc33f467e179cd5efd3461968863919`)
- **Motor común:** `code/qtlib.py`
- **Estrategias:** 13 scripts en `code/strategies/*.py`
- **Entorno de verificación:** Python `3.13.14` (venv `pyaudit`: `numpy`, `pandas`, `yfinance`, `matplotlib`)
- **Entregables en este directorio (`validation/ritonchain-audit/`):**
  - [`qtlib_audit.py`](qtlib_audit.py) — pruebas autocontenidas de `qtlib.py` (`7/7 PASS`, solo `numpy` + `pandas`)
  - [`scripts_audit.py`](scripts_audit.py) — test de permutación del futuro y truncación a mitad de mes para los 13 scripts
  - [`qtlib_fixed.py`](qtlib_fixed.py) — versión corregida mínima de `backtest()` y `stats()` con semántica explícita (`execution_lag`, deriva real de pesos y `trading_days`)
  - [`REPORT.md`](REPORT.md) — este informe

---

## Resumen ejecutivo

Los 13 scripts **no presentan fuga de precios futuros** en sus señales (`0/13` fallan el test de permutación del futuro para fechas `<= t_cut`). Sin embargo, **el motor común `qtlib.py` tiene defectos metodológicos reales** que hacen que **no deba usarse tal cual** como referencia de validación de RoyoQuant sin aplicar las correcciones de `qtlib_fixed.py`:

| ID | Hallazgo | Veredicto | Severidad |
|---|---|---|---|
| **H1** | Temporalidad: `lag=1` ejecuta al **mismo cierre `t`** de la señal, contradiciendo el docstring (`t+1`) | **CONFIRMADO** | Alta |
| **H2** | Rotación/costos: ignora deriva de pesos y rebalancea diariamente gratis entre rebalanceos | **CONFIRMADO** | Media–Alta |
| **H3** | `month_ends()` y `turn_of_month.py` (`days_in`) tratan el mes final incompleto como cierre de mes | **MATIZADO** | Baja–Media |
| **H4** | `synthetic_prices(with_open=True)` concentra toda la deriva y choque diario en `intraday` | **MATIZADO** | Baja |
| **H5** | `stats()` fija `TRADING_DAYS = 252`, distorsionando métricas de cripto (`365` días) | **CONFIRMADO** | Media |
| **H6** | `rank_long_short(top=0.2)` anula **ambas patas** (`0.0`) si `n < 5` (`1.0 - NaN -> fillna(0)`) | **CONFIRMADO** | Baja–Media |
| **H7** | Sesgo de supervivencia en universos por defecto (ganadores actuales desde 2005/2012) | **CONFIRMADO** | Alta (datos reales) |
| **H8** | Fuga de precios futuros en los 13 scripts (test de permutación) | **REFUTADO** | — |
| **H9** | Detalles de implementación por script (`dual_momentum`, `bab`, `pairs`, `crypto`/`vol_target`, `reversal`) | **CONFIRMADO** | Baja–Media |

---

## Hallazgos detallados

### H1 — Temporalidad: `backtest(lag=1)` ejecuta al mismo cierre `t` (contradice el docstring)

- **Afirmación:** El docstring de `qtlib.py` (línea 10) afirma *"Signals computed on day t are traded at the close of day t+1 (no look-ahead)"* y el docstring de `backtest()` (líneas 76–78) afirma *"the first return it earns is t+lag -> t+lag+1"*. En realidad, `backtest()` calcula `held = weights.shift(lag)` y `gross = (held * asset_rets).sum(axis=1)` con `asset_rets[i] = P[i]/P[i-1] - 1`, por lo que con `lag=1` el peso decidido con el cierre de `t` gana el retorno `t -> t+1` (ejecución al **mismo cierre `t`**).
- **Evidencia:**
  ```powershell
  python validation\ritonchain-audit\qtlib_audit.py --awesome-dir <clon>
  ```
  ```text
  [PASS] H1 Temporalidad (execution lag)
         Docstring: 'Signals computed on day t are traded at the close of day t+1'
         Signal at t=0 (2024-01-01): P=[100,110,110,132,132,132]
         qtlib lag=1 -> first row=2024-01-02, gross=+0.1000 (expected 0.10 if SAME close t=0)
         qtlib lag=2 -> first row=2024-01-03, gross=+0.0000 (expected 0.00 if NEXT close t=1)
  ```
- **Veredicto:** **CONFIRMADO**.
- **Impacto cuantitativo estimado:** Alto en estrategias de reversión de corto plazo, volatilidad o `turn_of_month`, donde capturar el retorno inmediato `close[t] -> close[t+1]` es optimista frente a una ejecución al cierre de `t+1`. En `turn_of_month.py` existe además una contradicción interna: su comentario (línea 21) dice asumir `t+1 -> t+2`, pero su máscara `own_next` en realidad asume `t -> t+1` (por lo que con `lag=1` termina acertando accidentalmente el intervalo pretendido).
- **Corrección:** En [`qtlib_fixed.py`](qtlib_fixed.py), se reemplaza `lag` por `execution_lag` explícito (`0` = mismo cierre `t`, `1` = cierre siguiente `t+1`, con `shift = 1 + execution_lag`).

---

### H2 — Deriva de pesos y subestimación de rotación/costos

- **Afirmación:** `turnover = held.diff().abs().sum(axis=1)` compara pesos objetivo día a día e ignora la deriva de mercado entre rebalanceos. Con pesos `ffill()` constantes (ej. 50/50 o 60/40 mensual), el motor aplica pesos objetivo exactos todos los días a **costo cero** (rebalanceo diario implícito gratuito).
- **Evidencia:**
  ```text
  [PASS] H2 Deriva de pesos y rotacion/costos
         Bar t=2 (2024-01-03): A jumped +50% on t=1, then +10% on t=2; B flat
         qtlib orig      : gross_t2=+0.0500, turnover_t2=0.0000 (rebalanced to 50/50 for FREE)
         fixed (auto/BH) : gross_t2=+0.0600, turnover_t2=0.0000 (drifted 60/40 carried)
         fixed (daily)   : turnover_t2=0.2000 (cost to rebalance 60/40 -> 50/50)

  [PASS] H2 Cuantificacion en 20a sinteticos (equal-weight mensual, 5 activos, 10 bps)
         qtlib orig (ffill, lag=1)        : annual_turnover=0.046x, net_CAGR=4.92%, Sharpe=0.39
         fixed (mensual con deriva, lag=0): annual_turnover=0.524x, net_CAGR=4.99%, Sharpe=0.39
         fixed (diario con deriva, lag=0) : annual_turnover=2.191x, net_CAGR=4.69%, Sharpe=0.38
  ```
- **Veredicto:** **CONFIRMADO**.
- **Impacto cuantitativo estimado:** En un portafolio equiponderado mensual de 5 activos (20 años sintéticos, 10 bps), `qtlib.py` reporta rotación anual de **0.046x** frente a **0.524x** real con rebalanceo mensual (subestima la rotación en **>11x**). Si se pretendía rebalanceo diario real, la rotación sube a **2.191x** (con drag neto de ~23 bps/año en CAGR respecto a `4.92% -> 4.69%`). En estrategias con pocos cambios de peso como `risk_parity.py` (`0.3x` anual reportado), la rotación real es sustancialmente mayor.
- **Corrección:** [`qtlib_fixed.py`](qtlib_fixed.py) actualiza los pesos por deriva (`w_end = w_exec * (1 + r) / (1 + gross)`) y cobra `sum(|target - w_prev_drifted|)` solo en los días de rebalanceo (`rebalance_on="auto" | "daily" | bool Series`).

---

### H3 — `month_ends()` y `turn_of_month.py` dependen del índice completo (borde de mes incompleto)

- **Afirmación:** `month_ends(index)` (`s.groupby([index.year, index.month]).last()`) y `days_in = ym.map(ym.value_counts())` en `turn_of_month.py` dependen de todo el índice del mes. Si se trunca la serie a mitad de mes, la última barra disponible pasa a tratarse como fin de mes.
- **Evidencia:**
  ```text
  [PASS] H3 month_ends() en mes final incompleto
         2024-02-15 in month_ends(full Jan-Feb) = False
         2024-02-15 in month_ends(cut at Feb15) = True
  ```
  En [`scripts_audit.py`](scripts_audit.py), la columna `Trunc @mid-mo` marca `DIFF` en `betting_against_beta` (`0.01`), `gtaa_trend_filter` (`0.20`), `momentum_cross_sectional` (`0.50`), `risk_parity` (`0.00` > 0 float), `time_series_momentum` (`0.08`) y `turn_of_month` (`1.00`).
- **Veredicto:** **MATIZADO**. Para meses históricos cerrados es conocimiento de calendario (no fuga de precios futuros), pero para un backtest vivo o evaluación con corte a mitad de mes genera un artefacto de borde en el último mes incompleto.
- **Corrección:** Para rebalanceos mensuales estrictos, usar un calendario de días hábiles conocido *ex ante* o ignorar el mes final si no está completo.

---

### H4 — `synthetic_prices(with_open=True)` concentra deriva y choque en `intraday`

- **Afirmación:** El generador sintético construye `open_ = close.shift(1).fillna(close.iloc[0]) * np.exp(gap)` con `gap ~ N(0, 0.004)`.
- **Evidencia:**
  ```text
  [PASS] H4 synthetic_prices(with_open=True) coherencia y deriva
         (1+overnight)*(1+intraday) == close/prev_close: True
         overnight: ann_mean=+0.30%, ann_vol=6.33% (zero-drift noise)
         intraday : ann_mean=+11.77%, ann_vol=23.56% (all drift & common/idio shock)
         day-0 artifact: close[0]=102.6694, open[0]=102.5555 (open[0] = close[0]*exp(gap))
  ```
- **Veredicto:** **MATIZADO**. Matemáticamente la descomposición es coherente (`(1+overnight)*(1+intraday) == close/prev_close`), pero en `overnight_vs_intraday.py --synthetic` el 100% de la deriva y persistencia (`0.03 * rets[t-1]`) cae artificialmente en el tramo intradía, justo lo opuesto al fenómeno empírico de Lou, Polk & Skouras (2019). Además `open[0]` usa `close[0]` (artefacto mínimo de día 0).
- **Corrección:** No usar `synthetic_prices(with_open=True)` para validar la hipótesis de `overnight_vs_intraday`; solo sirve como smoke test de ejecución offline.

---

### H5 — `stats()` fija `TRADING_DAYS = 252` (distorsión en cripto 365d)

- **Afirmación:** `qtlib.py` fija `TRADING_DAYS = 252`, mientras `crypto_trend.py` opera 7 días/semana y anualiza su volatilidad interna con `np.sqrt(365)`.
- **Evidencia:**
  ```text
  [PASS] H5 Anualizacion fija TRADING_DAYS=252 en stats() (impacto cripto 365d)
         4 años exactos (1460 dias):
           stats(252): years=5.8, Vol=47.63%, Sharpe=0.28, CAGR=2.06%
           stats(365): years=4.0, Vol=57.32%, Sharpe=0.34, CAGR=3.0%
  ```
- **Veredicto:** **CONFIRMADO**.
- **Impacto cuantitativo estimado:** Sobreestima `years` en +44.8% (`365/252`), subestima volatilidad y Sharpe en `sqrt(252/365) ≈ 0.831` (-16.9%), y distorsiona el `CAGR` reportado en `crypto_trend.py`.
- **Corrección:** [`qtlib_fixed.py`](qtlib_fixed.py) añade `trading_days: int = TRADING_DAYS` a `stats()`.

---

### H6 — `rank_long_short()` anula ambas patas cuando `n < 5` y `top=0.2`

- **Afirmación:** Con un universo pequeño (ej. `n=3`, `top=0.2`), los percentiles son `0.33, 0.67, 1.0`. La pata `short` (`r <= 0.2`) queda vacía (`sum = 0 -> NaN`), y en `(long - short).where(n.notna(), 0.0).fillna(0.0)` la resta `1.0 - NaN` propaga `NaN` a **ambas patas**, produciendo exposición bruta `0.0`.
- **Evidencia:**
  ```text
  [PASS] H6 rank_long_short() anula AMBAS patas con n=3, top=0.2 (1.0 - NaN = NaN)
         weights={'A': 0.0, 'B': 0.0, 'C': 0.0}, gross_exposure=0.00 (expected 2.00 dollar-neutral)
  ```
- **Veredicto:** **CONFIRMADO** (incluso peor que dejar una pata abierta: silencia toda la estrategia sin lanzar error).
- **Corrección:** Aplicar `.fillna(0.0)` a `long` y `short` por separado antes de restar, o exigir un mínimo de activos válidos por fecha (`n >= ceil(1/top)`).

---

### H7 — Sesgo de supervivencia, costos faltantes y estadística simplificada

- **Sesgo de supervivencia (CONFIRMADO, Alto en datos reales):** Universos por defecto en `betting_against_beta.py`, `low_volatility.py` y `short_term_reversal.py` usan acciones supervivientes/ganadoras actuales (`AAPL`, `MSFT`, `AMZN`, `NVDA`, `GOOGL`, `META`, etc.) retrocediendo hasta 2005 o 2012. Esto infla sistemáticamente los retornos de referencia y la selección de factores en datos reales de Yahoo Finance. El propio `code/README.md` advierte que son datos gratuitos con sesgo de supervivencia.
- **Costos omitidos (CONFIRMADO):** Cero costo de préstamo/financiamiento en cortos (`betting_against_beta`, `momentum_cross_sectional`, `pairs_trading`, `short_term_reversal`, `time_series_momentum`), cero tasa libre de riesgo en efectivo (`dual_momentum`, `gtaa_trend_filter`, `turn_of_month`, `crypto_trend`, `volatility_targeting`), y sin modelo de impacto de mercado/slippage.
- **`t-stat` simplificado (CONFIRMADO):** `t_stat = sharpe * sqrt(years)` asume retornos i.i.d. normales sin autocorrelación, sesgo ni curtosis (no aplica Newey-West / Lo 2002 ni Deflated Sharpe Ratio / Bailey & López de Prado 2014).

---

### H8 — Test de permutación del futuro en los 13 scripts

- **Comando:**
  ```powershell
  python validation\ritonchain-audit\scripts_audit.py --awesome-dir <clon>
  ```
- **Salida exacta:**
  ```text
  ==================================================================================================
   Strategy                     | Price-Perm <=t_cut | Ret <=t_cut    | Trunc @mid-mo
  ==================================================================================================
   betting_against_beta         | PASS (0)           | PASS (0)       | DIFF (0.01)
   crypto_trend                 | PASS (0)           | PASS (0)       | PASS (0)
   dual_momentum                | PASS (0)           | PASS (0)       | PASS (0)
   gtaa_trend_filter            | PASS (0)           | PASS (0)       | DIFF (0.20)
   low_volatility               | PASS (0)           | PASS (0)       | PASS (0)
   momentum_cross_sectional     | PASS (0)           | PASS (0)       | DIFF (0.50)
   overnight_vs_intraday        | PASS (0)           | N/A (decomp)   | PASS (0)
   pairs_trading                | PASS (0)           | PASS (0)       | PASS (0)
   risk_parity                  | PASS (0)           | PASS (0)       | DIFF (0.00)
   short_term_reversal          | PASS (0)           | PASS (0)       | PASS (0)
   time_series_momentum         | PASS (0)           | PASS (0)       | DIFF (0.08)
   turn_of_month                | PASS (0)           | PASS (0)       | DIFF (1.00)
   volatility_targeting         | PASS (0)           | PASS (0)       | PASS (0)
  --------------------------------------------------------------------------------------------------
   Result: 0/13 strategies leak future PRICES (signal <= t_cut)
  ```
- **Veredicto:** **REFUTADO** como fuga de precios futuros en las señales (`0/13` fugas). Esto **no invalida H1** (`lag=1` sigue siendo ejecución al mismo cierre `t`).

---

### H9 — Defectos puntuales detectados por inspección de scripts

1. **`betting_against_beta.py`**: `w = low.div(b_low) - high.div(b_high)`. Si la media de beta del tercil bajo (`b_low`) es negativa, dividir por ella **invierte el signo** de la pata larga.
2. **`dual_momentum.py`**: comprueba `pd.isna(mom.at[t, us]) or pd.isna(mom.at[t, intl])`, pero **no** comprueba `pd.isna(mom.at[t, bills])`. Si `BIL` tiene `NaN`, `winner > NaN` es `False` y asigna 100% a `bonds` en silencio.
3. **`crypto_trend.py` y `volatility_targeting.py`**: si `vol == 0`, `target_vol / 0` produce `inf`, y `.clip(upper=...)` lo convierte en exposición máxima (`1.0` o `1.5`).
4. **`pairs_trading.py`**: `beta` rolling y `z-score` son estrictamente causales (no hay fuga futura), pero la regresión es sin intercepto y el `z-score` mezcla spreads históricos calculados con distintos `beta[s]` dentro de la ventana móvil (cointegración inestable).
5. **`short_term_reversal.py`**: `w.index.dayofweek == 4` (deprecado en pandas 4: `day_of_week`) omite el rebalanceo en semanas donde el viernes es feriado (mantiene la posición 2 semanas).
6. **`turn_of_month.py`**: comentario de línea 21 describe `t+1 -> t+2` mientras el código implementa `t -> t+1` (ver H1).

---

## Resultados ejecutados: `--synthetic` (13 scripts)

| Script | Años | Turnover anual | Sharpe neto (full) | t-stat (full) | Sharpe neto (last 30%) | CAGR % (full) | MaxDD % (full) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `betting_against_beta.py` | 20.7 | 9.9x | 0.15 | 0.69 | 0.53 | 1.05 | -41.31 |
| `crypto_trend.py` | 9.1* | 19.3x | -0.48* | -1.45* | -0.62* | -5.95* | -45.55 |
| `dual_momentum.py` | 17.6 | 5.1x | 0.19 | 0.81 | 0.02 | 1.85 | -66.50 |
| `gtaa_trend_filter.py` | 18.8 | 2.0x | 0.39 | 1.69 | 0.22 | 3.39 | -20.86 |
| `low_volatility.py` | 20.7 | 5.0x | 0.61 | 2.77 | 0.71 | 7.96 | -37.40 |
| `momentum_cross_sectional.py` | 20.7 | 12.7x | -0.00 | -0.02 | -0.00 | -1.30 | -53.25 |
| `overnight_vs_intraday.py` | 26.9 | N/A | ov: -0.01 / in: 0.02 | -0.06 / 0.11 | N/A | ov: -0.26 / in: -2.28 | -29.54 / -80.57 |
| `pairs_trading.py` | 15.5 | 4.9x | -0.02 | -0.07 | -0.32 | -0.75 | -40.77 |
| `risk_parity.py` | 19.2 | 0.3x | 0.33 | 1.45 | 0.28 | 3.99 | -47.45 |
| `short_term_reversal.py` | 14.5 | 159.9x | -1.91 | -7.27 | -1.68 | -21.58 | -97.39 |
| `time_series_momentum.py` | 17.6 | 1.8x | -0.29 | -1.20 | -0.03 | -1.16 | -25.16 |
| `turn_of_month.py` | 32.1 | 23.2x | 0.12 | 0.69 | -0.20 | 0.71 | -37.41 |
| `volatility_targeting.py` | 21.7 | 8.4x | 0.46 | 2.13 | 0.96 | 6.18 | -42.97 |

`*` Cifras de `crypto_trend.py` afectadas por anualización fija `TRADING_DAYS = 252` (ver H5).

### Muestras con datos reales (Yahoo Finance, motor original `qtlib.py`)

| Script | Años | Turnover anual | Sharpe neto (full) | t-stat (full) | Sharpe neto (last 30%) | CAGR % (full) | MaxDD % (full) | Benchmark Sharpe (full) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `turn_of_month.py` | 31.9 | 24.1x | 0.21 | 1.18 | 0.19 | 1.36 | -21.41 | 0.64 |
| `dual_momentum.py` | 18.0 | 3.7x | 0.52 | 2.20 | 0.43 | 7.30 | -33.72 | 0.84 |
| `volatility_targeting.py` | 21.9 | 9.0x | 0.73 | 3.42 | 0.88 | 10.36 | -35.75 | 0.63 |

---

## Evaluación por script (13 filas)

| Script | Riesgo look-ahead | Supervivencia | Costos | Validez como referencia |
|---|---|---|---|---|
| `betting_against_beta.py` | Bajo en señal; **Alto por H1** (`lag=1`) | **Alto** (30 acciones actuales desde 2005) | Subestimados (H2 + sin borrow/financiación cortos) | **NO USABLE** |
| `crypto_trend.py` | Bajo en señal; **Alto por H1** (`lag=1`) | Medio (BTC/ETH supervivientes) | Subestimados (H2 + `252` vs `365` en `stats()`) | **USABLE CON CORRECCIONES** |
| `dual_momentum.py` | Bajo en señal; **Alto por H1** (`lag=1`) | Bajo (ETFs de índices) | Subestimados (H2 + sin tasa en cash + bug `NaN` en `BIL`) | **USABLE CON CORRECCIONES** |
| `gtaa_trend_filter.py` | Bajo en señal; **Alto por H1** (`lag=1`); borde mes | Bajo (5 ETFs multi-activo) | Subestimados (H2 + sin tasa en cash) | **USABLE CON CORRECCIONES** |
| `low_volatility.py` | Bajo en señal; **Alto por H1** (`lag=1`) | **Alto** (30 acciones actuales desde 2005) | Subestimados (H2) | **USABLE CON CORRECCIONES** (solo señal, cambiar universo) |
| `momentum_cross_sectional.py` | Bajo en señal; **Alto por H1** (`lag=1`); borde mes | Bajo–Medio (ETFs sectoriales) | Subestimados (H2 + sin borrow cortos) | **USABLE CON CORRECCIONES** |
| `overnight_vs_intraday.py` | Bajo (descomposición causal `O[t]/C[t-1]`, `C[t]/O[t]`) | Bajo (`SPY`) | Sin costos (por diseño, descomposición bruta) | **USABLE** (solo descomposición; no con `--synthetic`) |
| `pairs_trading.py` | Bajo en señal (rolling causal); **Alto por H1** (`lag=1`) | Medio (`KO`/`PEP` seleccionados *ex post*) | Subestimados (H2 + sin borrow cortos) | **NO USABLE** (sin intercepto + z-score con beta móvil) |
| `risk_parity.py` | Bajo en señal; **Alto por H1** (`lag=1`); borde mes | Bajo (5 ETFs multi-activo) | Muy subestimados (H2: `0.3x` reportado) | **USABLE CON CORRECCIONES** |
| `short_term_reversal.py` | Bajo en señal; **Alto por H1** (`lag=1`) | **Alto** (25 mega-caps actuales desde 2012) | Subestimados (H2 + sin borrow cortos + omite feriado viernes) | **NO USABLE** |
| `time_series_momentum.py` | Bajo en señal; **Alto por H1** (`lag=1`); borde mes | Bajo (10 ETFs multi-activo) | Subestimados (H2 + sin borrow cortos) | **USABLE CON CORRECCIONES** |
| `turn_of_month.py` | Medio (comentario contradice `lag=1`; `days_in` borde mes) | Bajo (`SPY`) | Subestimados (H2) | **USABLE CON CORRECCIONES** |
| `volatility_targeting.py` | Bajo en señal; **Alto por H1** (`lag=1`) | Bajo (`SPY`) | Subestimados (H2 + `vol==0 -> max_lev`) | **USABLE CON CORRECCIONES** |

---

## Recomendación para RoyoQuant

1. **No importar `qtlib.py` directamente** como oráculo numérico: H1 (`execution_lag`), H2 (deriva de pesos) y H5 (`TRADING_DAYS=252` fijo) producen diferencias sistemáticas frente a un motor causal en Rust.
2. **Usar `qtlib_fixed.py` como puente de validación cruzada** para los 8–9 scripts marcados como `USABLE CON CORRECCIONES`, alineando explícitamente `execution_lag` (`0` o `1`) y la política de rebalanceo (`rebalance_on`) entre Python y Rust.
3. **Tratar `betting_against_beta.py`, `pairs_trading.py` y `short_term_reversal.py` como referencias pedagógicas descartables** para validación numérica seria (o reescribirlos con universo point-in-time, modelo de borrow y regresión/estacionariedad adecuada).

---

## Atribución y Licencia MIT (RitOnchain)

> **Based on awesome-claude-trading by @RitOnchain**
> (`https://github.com/RitOnchain/awesome-claude-trading`, commit `4c1ddb2f9cc33f467e179cd5efd3461968863919`)

```text
MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
