# Biblioteca abierta de estrategias — Contrato de ficha (`schema_version: 1`)

Cada estrategia de la biblioteca es **un archivo JSON** (UTF-8, 2 espacios) en:

- `library/catalog/<categoria>/<id>.json` — fichas curadas del proyecto (origen RoyoQuant o adaptadas de fuentes abiertas).
- `library/community/<id>.json` — aportes voluntarios de alumnos e investigadores (vía *pull request*).
- `lab/strategies/<id>.json` — estrategias propias del alumno en su laboratorio (su patrimonio; no requieren publicarse).

## Principio: ninguna estrategia se autocertifica

Una ficha **describe** una hipótesis. **No puede declarar** resultados, veredictos ni eficacia.
El cargador (`royoquant_core::library`) **rechaza** cualquier ficha que contenga claves como
`verdict`, `promoted`, `evidence`, `results`, `sharpe`, `cagr`, `returns`, `backtest`, `certified`, `score` o `rating`
en cualquier nivel. La evidencia la produce únicamente el evaluador de RoyoQuant y se guarda aparte
(`lab/evidence/*.json` + ledger SHA-256), con el hash del dataset, la ficha y la versión del motor.

Tres dimensiones distintas, nunca mezcladas:

| Dimensión | Quién la establece | Dónde vive |
| :--- | :--- | :--- |
| **Validez científica de la hipótesis** | Literatura citada + revisión humana | `scientific_status` + `references` (ficha) |
| **Corrección de la implementación** | Pruebas automáticas de conformidad (causalidad, rango de pesos, determinismo, contraste con oráculo Python) | Calculado en ejecución por el motor |
| **Eficacia financiera demostrada** | Evaluador: neto de costos XTB, vs S&P 500 TR y alternativas pasivas, DSR, PBO, fuera de muestra, estrés de costos | `lab/evidence/` + ledger |

## Campos

```jsonc
{
  "schema_version": 1,
  "id": "trend-filter-asset-allocation",          // kebab-case, único, estable
  "name": "Filtro de tendencia de 10 meses (Faber GTAA)",  // español
  "name_original": "Trend-filter asset allocation (10-month SMA)",
  "category": "multi-asset",                       // equities | multi-asset | commodities | currencies | crypto | market-microstructure | options-volatility | royoquant-core
  "level": "principiante",                          // principiante | intermedio | avanzado
  "summary": "Una frase en español claro, sin jerga.",
  "problem": "Qué problema financiero intenta resolver.",
  "foundation": {
    "economic": "Fundamento económico / conductual (por qué podría existir el efecto).",
    "mathematical": "Formulación matemática esencial (puede usar notación simple).",
    "scientific": "Qué dice la evidencia publicada, incluida replicación y decaimiento post-publicación."
  },
  "rules": ["Regla 1 ...", "Regla 2 ..."],
  "applicability_conditions": ["Cuándo tiene sentido aplicarla ..."],
  "failure_modes": ["Circunstancias en que fracasa ..."],
  "costs_and_risks": "Comportamiento esperado tras costos, spreads, deslizamiento, impuestos, rotación y riesgos (cualitativo; NO cifras de rendimiento propias).",
  "data_required": ["Precios diarios ajustados de ETF ..."],
  "practical_applicability": "Aplicabilidad práctica para una persona en Chile.",
  "xtb_chile": {
    "implementable": true,                          // ¿se puede operar manualmente en XTB Chile con instrumentos de contado (acciones/ETF) sin apalancamiento?
    "instruments": ["SPY", "EFA", "IEF", "VNQ", "DBC"],
    "notes": "Frecuencia, tamaño mínimo, conversión USD/CLP, CFD vs contado, etc."
  },
  "benchmarks": ["SPY (S&P 500 TR)", "60/40 SPY/IEF"],   // referencias apropiadas para comparar
  "classification": "patrimonial_xtb",              // ver tabla abajo
  "classification_rationale": "Por qué se clasifica así.",
  "scientific_status": "evidencia_mixta",           // ver tabla abajo
  "educational_value": "Qué aprende el alumno con ella.",
  "learning_activities": ["Actividad práctica sugerida con IA ..."],
  "implementation": {
    "rust_strategy_id": "sma_trend_filter",        // id registrado en el motor Rust, o null
    "params": { "sma_days": 210 },                 // parámetros para la factoría Rust (o {})
    "universe": ["SPY", "EFA", "IEF", "VNQ", "DBC"],   // símbolos Yahoo Finance que necesita (o [])
    "python_reference": "code/strategies/gtaa_trend_filter.py"   // ruta en la fuente original, o null
  },
  "references": ["Faber, M. T. (2007). A Quantitative Approach to Tactical Asset Allocation. Journal of Wealth Management, 9(4)."],
  "provenance": {
    "source": "awesome-claude-trading",             // awesome-claude-trading | royoquant | community | lab
    "source_url": "https://github.com/RitOnchain/awesome-claude-trading/blob/main/strategies/multi-asset/trend-filter-asset-allocation.md",
    "source_commit": "4c1ddb2f9cc33f467e179cd5efd3461968863919",
    "license": "CC BY 4.0 (texto) / MIT (código)",
    "original_author": "RitOnchain",
    "adapted_by": "RoyoQuant",
    "changes": "Traducido, ampliado y reclasificado para el contexto patrimonial USD/CLP y XTB Chile."
  },
  "lineage": {
    "version": "1.0.0",
    "parent": null,                                 // id de la ficha de la que deriva, o null
    "authors": ["RoyoQuant"],
    "created": "2026-12-30",
    "changelog": ["1.0.0 — ficha inicial"]
  },
  "related": ["time-series-momentum", "dual-momentum"]
}
```

### `classification` (clasificación curatorial, NO veredicto de eficacia)

| Valor | Significado |
| :--- | :--- |
| `patrimonial_xtb` | Aplicable a gestión patrimonial y operación manual mediante XTB Chile: contado, sin apalancamiento, baja frecuencia, instrumentos líquidos disponibles. |
| `experimental` | Implementable y estudiable en simulación, pero no apta para patrimonio sin evidencia adicional (cripto, alta rotación, apalancamiento, CFD, ventas en corto). |
| `conceptual` | Ejemplo conceptual: requiere datos o infraestructura no disponibles para una persona (fundamentales point-in-time, opciones, libro de órdenes, latencia). Se estudia, no se opera. |
| `contraejemplo` | Contraejemplo pedagógico: enseña cómo costos, sesgos o sobreajuste destruyen una ventaja aparente. |
| `hipotesis_pendiente` | Hipótesis plausible, pendiente de validación dentro de RoyoQuant. |
| `descartada` | Propuesta descartada, con la razón explícita en `classification_rationale`. |

### `scientific_status`

| Valor | Significado |
| :--- | :--- |
| `replicada_amplia` | Replicada en múltiples mercados, periodos y equipos independientes. |
| `evidencia_mixta` | Evidencia a favor y en contra; depende de periodo, costos o implementación. |
| `debilitada_post_publicacion` | El efecto se redujo o desapareció tras publicarse (McLean & Pontiff, 2016). |
| `estudio_unico` | Respaldada por pocos estudios o uno solo. |
| `sin_evidencia_academica` | Sin respaldo académico serio (folclore de trading, idea nueva). |

## Linaje y crecimiento

- Una variante **nunca sobrescribe** la ficha original: crea un archivo nuevo con `lineage.parent` apuntando al original y `provenance.source` = `community` o `lab`.
- `royoquant-cli library validate` comprueba esquema, unicidad de `id`, existencia del `parent`, ausencia de autocertificación y que `rust_strategy_id` exista en el registro del motor.
- Cada variante evaluada suma un ensayo al contador de multiplicidad de su familia (Deflated Sharpe Ratio), para que probar muchas variantes no "fabrique" una ventaja.

## Atribución

Las fichas con `provenance.source = "awesome-claude-trading"` adaptan contenido de
[awesome-claude-trading](https://github.com/RitOnchain/awesome-claude-trading) por @RitOnchain,
publicado bajo **CC BY 4.0** (texto) y **MIT** (código). Se tradujeron, ampliaron y reclasificaron.
Ver `library/ATTRIBUTION.md`.
