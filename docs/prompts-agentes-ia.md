# Comandos / Prompts Socráticos para Agentes de IA (Pi, OpenCode, compatibles ACA)

Adaptados bajo licencia **MIT** a partir de `.claude/commands/` de [`awesome-claude-trading`](https://github.com/RitOnchain/awesome-claude-trading) por `@RitOnchain`.

En lugar de asumir `qtlib.py` o cripto con apalancamiento, estos prompts están orientados al laboratorio **RoyoQuant** (`royoquant-cli`, Biblioteca de 54 fichas, Máquina del Tiempo, USD/CLP y XTB Chile).

---

## `/learn <id-estrategia>` — Aprender una estrategia desde cero

```text
Lee la ficha library/catalog/**/<id-estrategia>.json de mi laboratorio RoyoQuant.
Explícamela como a una persona inteligente sin experiencia previa en finanzas ni programación:
1. Qué problema financiero intenta resolver (con un ejemplo numérico simple en USD y CLP).
2. Su fundamento económico, matemático y qué dice la evidencia científica real.
3. Cuándo fracasa y qué costos/sesgos la afectan en XTB Chile (contado, sin apalancamiento).
4. Hazme 3 preguntas de comprensión, UNA a la vez, y espera mi respuesta antes de continuar.
No prometas rentabilidades.
```

## `/quiz <tema>` — Poner a prueba mi criterio

```text
Evalúa mi comprensión sobre <tema> (ej: drawdown, PBO, look-ahead, USD/CLP, rotación, XTB Chile).
Hazme 5 preguntas cortas de una en una, alternando conceptos y mini-casos numéricos.
Después de cada respuesta, corrígeme con amabilidad y explica la trampa más común.
Al final dime qué ficha de library/catalog/ o actividad de la Máquina del Tiempo me conviene repasar.
```

## `/critique <id-estrategia>` — Revisor escéptico (anti-engano)

```text
Actúa como un revisor cuantitativo escéptico. Inspecciona la ficha <id-estrategia> y (si existe) su implementación en crates/royoquant-core/src/strategies.rs.
Enumera las 7 razones más probables por las que una simulación podría verse mejor que la realidad:
1. Anticipación de información futura (look-ahead) y temporalidad de ejecución (lag=0 vs lag=1).
2. Sesgo de supervivencia.
3. Costos reales (spread, FX USD/CLP 0,5%, exceso €100k en XTB Chile, deslizamiento).
4. Sobreajuste y multiplicidad de ensayos (DSR / CSCV PBO).
5. Falta de liquidez o capacidad / ventas en corto no disponibles en contado.
6. Cambio de régimen económico.
7. Comparación injusta frente al S&P 500 TR o una cartera 60/40.
Propón una prueba verificable para cada punto sin inventar resultados.
```

## `/explain <archivo-o-resultado>` — Entender código o salidas sin saber programar

```text
Explícame en español claro y cotidiano qué hace <archivo-o-resultado> dentro de mi repositorio RoyoQuant.
Usa analogías simples, señala qué puedo modificar de forma segura (por ejemplo en data/strategies/)
y qué invariantes NO debo romper (causalidad, límites de RiskFirewall, live_trading_enabled=false, ledger SHA-256).
```

## `/experiment <idea-en-una-frase>` — Crear y evaluar una variante propia

```text
Quiero probar esta hipótesis en dinero virtual: "<idea-en-una-frase>".
1. Crea una ficha NUEVA en data/strategies/<id>.json siguiendo library/SCHEMA.md
   (con lineage.parent apuntando a la ficha base; NUNCA sobrescribas fichas originales ni incluyas claves prohibidas).
2. Ejecuta: cargo run --bin royoquant-cli -- library validate
3. Si mapea a una estrategia Rust existente, evalúala con:
   cargo run --bin royoquant-cli -- library eval <id> --lag 1
4. Compara honestamente contra SPY y 60/40 neto de costos XTB Chile. Si pierde, concluye que fue refutada.
```
