# Construye tu propio laboratorio de inversiones con inteligencia artificial

> **RoyoQuant** · *Investigar, aprender y demostrar.*  
> **El curso termina. El conocimiento y la tecnología se quedan contigo.**

---

## Principio Fundacional y los 3 Activos Propios

**RoyoQuant es software libre, abierto y gratuito (licencia MIT).** Nuestro modelo de negocio consiste en enseñar a utilizarlo, comprenderlo, modificarlo, ampliarlo y desarrollar nuevas capacidades mediante inteligencia artificial.

Al finalizar los seis meses, cada participante se lleva **tres activos propios e independientes**:

| Activo | Qué te llevas exactamente |
| :--- | :--- |
| **A. Conocimiento financiero** | Comprendes mercados, ETFs, estrategias, sus fundamentos económicos/matemáticos/científicos, riesgos, costos (XTB Chile, USD/CLP) y cómo detectar sesgos estadísticos. |
| **B. Capacidad de construcción con IA** | Sabes dirigir agentes de IA (**Pi**, **OpenCode** u otras herramientas compatibles con ACA) para investigar, modificar, automatizar y crear capacidades nuevas, incluso sin haber programado antes. |
| **C. Patrimonio tecnológico propio** | Conservas tu laboratorio financiero funcionando, su código fuente, tus estrategias en `data/strategies/`, tus investigaciones y tu historial inmutable (ledger SHA-256), sin suscripción obligatoria a RoyoQuant. |

> **Transparencia de costos externos:** El software RoyoQuant es $0 (MIT). Si decides usar servicios externos (modelos LLM en la nube, servidor VPS o APIs de datos), sus costos son siempre opcionales, transparentes y bajo tu control directo.

---

## Infografía del programa (6 meses)

<p align="center">
  <img src="assets/royoquant-curso-6-meses.svg" alt="Infografía del curso de 6 meses de RoyoQuant" width="100%" />
</p>

---

## Aviso educativo y regulatorio

> **Carácter exclusivamente educativo y de investigación.**  
> Este programa y el software RoyoQuant **no constituyen asesoría financiera, recomendación de inversión, gestión de fondos ni intermediación de valores**. No se prometen rentabilidades ni se presentan resultados experimentales como garantías financieras. Toda la práctica se realiza con datos reales de mercado y **dinero virtual (simulación / *paper trading*)**.

---

## Rigor real como eje del curso (`v0.1` → `v0.2`)

1. **Primera prueba en vivo (`v0.1.0`):** sobre 2 años reales de mercado (`SPY`, `QQQ`, `TLT`, `GLD`, `VT`, `BTC-USD`, neto de costos XTB Chile), el índice pasivo **S&P 500 (`+28.45%`)** superó a las 9 estrategias activas. En lugar de maquillar el resultado, RoyoQuant lo registró con honestidad (`CSCV PBO = 55.7%`).
2. **Auditoría independiente de terceros:** antes de reutilizar código educativo externo (`awesome-claude-trading` de `@RitOnchain`), auditamos su motor Python `qtlib.py` y sus 13 scripts con tests reproducibles en [`validation/ritonchain-audit/`](../validation/ritonchain-audit/REPORT.md). Los alumnos aprenden a **verificar antes de confiar**.
3. **Ninguna estrategia se autocertifica:** las fichas de la biblioteca solo describen hipótesis; la validez científica, la corrección del código y la eficacia financiera se evalúan por separado con ejecución realista al cierre siguiente (`execution_lag = 1`).

---

## Programa de 6 meses (100% práctico: aprender haciendo, no solo PPT)

Condensamos la teoría densa para abrir espacio real a **Forex, velas japonesas (*candlesticks*), órdenes (`Stop-Loss` / `Take-Profit`), apalancamiento y noticias macro (reuniones de la Fed)** — siempre con **dinero virtual** y experimentos verificables dentro de RoyoQuant.

| Mes | Módulo | Qué aprenderá haciendo el participante | Laboratorio / Entregable verificable |
| :---: | :--- | :--- | :--- |
| **1** | **IA, agentes y tu laboratorio** *(compacto)* | Puesta en marcha guiada de **Pi**, **OpenCode**, GitHub y comandos socráticos (`/learn`, `/quiz`, `/explain`, `/critique`). Cero diapositivas eternas: directo al laboratorio. | RoyoQuant corriendo en tu equipo + `royoquant-cli library validate` en verde + repositorio propio. |
| **2** | **Acciones, ETFs, velas y Máquina del Tiempo** | Fundamentos prácticos: acciones, ETFs, S&P 500 TR, lectura de **velas japonesas (*candlesticks*)**, *drawdown*, USD/CLP y costos XTB Chile (apoyo opcional en [`hft.md`](https://hft.md)). | Sesión completa en **Máquina del Tiempo** (sin ver el futuro) comparada contra S&P 500 y 60/40. |
| **3** | **Forex, órdenes stop y fundamentales (Fed)** *(nuevo)* | Cómo funcionan las divisas (`USD/CLP`, `EUR/USD`), *spread*, apalancamiento, **Stop-Loss**, **Take-Profit** y el impacto real de **fundamentales macro** (reuniones de la Fed, tasas, IPC). Experimento *toro + oso* con guardarraíles. | Práctica en **Forex & Fed Lab** comparando *mundo ideal vs mundo real* (*whipsaw*, *gap* y *slippage* sobre el stop). |
| **4** | **Biblioteca Abierta e investigación con IA** *(condensado)* | Recorrido aplicado por las **55 fichas** de la Biblioteca (incluyendo `fed-event-straddle-forex`, 44 adaptadas de `awesome-claude-trading` y 10 de `royoquant-core`). Distinguir `patrimonial_xtb`, `experimental`, `conceptual` y `contraejemplo`. | Ficha de hipótesis propia en `data/strategies/<mi-estrategia>.json` con fundamento, fallos y referencias. |
| **5** | **Estrategias, rigor y *Paper Trading*** | Modificar una estrategia con IA, probar causalidad (`execution_lag = 1`), medir **DSR / PBO / estrés 2× comisiones** y llevar bitácora prospectiva en dinero virtual (con demo manual de bróker y conexión **Alpaca *paper*** planificada en `v0.4.0`). | Experimento registrado en `data/evidence/` + ledger SHA-256 + bitácora semanal de decisiones simuladas. |
| **6** | **Tu patrimonio tecnológico autónomo** | Automatización periódica, controles de riesgo independientes (`RiskFirewall`, *kill-switch*), respaldo y migración de tu laboratorio para seguir evolucionándolo solo. | Laboratorio personal funcionando sin suscripción obligatoria + presentación auditable de aprendizajes. |

---

## Flujo típico de aprendizaje con IA

1. **Comprende:** elige una ficha de la **Biblioteca** (por ejemplo, `trend-filter-asset-allocation` o `short-term-reversal`).
2. **Experimenta sin sesgo futuro:** pruébala en la **Máquina del Tiempo** tomando decisiones antes de revelar el futuro.
3. **Modifica con IA:** pide a **Pi** u **OpenCode** crear una variante en `data/strategies/` sin sobrescribir la ficha original (`lineage.parent`).
4. **Descubre limitaciones:** ejecútala con `royoquant-cli library eval <id>` o el botón **Evaluar con datos reales** (`lag=1`, costos XTB Chile).
5. **Conserva tu activo:** todo tu trabajo queda en tu propio repositorio y ledger SHA-256.

---

## Mensaje de invitación (comunidades)

> Estoy abriendo una cohorte práctica de seis meses basada en **RoyoQuant**, mi laboratorio abierto y gratuito de investigación financiera cuantitativa (licencia MIT).
>
> **El software es gratis. Lo que te llevas del programa son tres activos propios:**
> 1. **Conocimiento financiero real** (mercados, estrategias, costos USD/CLP, riesgos y rigor estadístico).
> 2. **Capacidad de construcción con IA** (aprender a dirigir agentes como Pi u OpenCode incluso si nunca has programado).
> 3. **Tu propio patrimonio tecnológico** (tu laboratorio funcionando, tus estrategias, tus datos y tu historial auditable, sin depender de nosotros después).
>
> No prometemos rentabilidades ni vendemos señales. Todo se practica con datos reales y dinero virtual. De hecho, cuando probamos las primeras 9 estrategias activas contra el S&P 500 neto de costos, el índice ganó — y RoyoQuant lo informó con total honestidad.
>
> **El curso termina. El conocimiento y la tecnología se quedan contigo.**
>
> Repositorio abierto: https://github.com/RoyoTech/RoyoQuant

---

## Enlaces relacionados

- **Filosofía educativa y modelo comercial:** [docs/filosofia-educativa-y-modelo.md](filosofia-educativa-y-modelo.md)
- **Landing page (lista para GitHub Pages):** [docs/landing/index.html](landing/index.html)
- **Roadmap técnico alineado al curso:** [docs/roadmap-curso.md](roadmap-curso.md)
- **Atribución y licencias de la biblioteca:** [library/ATTRIBUTION.md](../library/ATTRIBUTION.md)
- **Auditoría independiente de `qtlib.py`:** [validation/ritonchain-audit/REPORT.md](../validation/ritonchain-audit/REPORT.md)
