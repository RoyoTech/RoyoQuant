# Atribución y Licencias de Terceros — Biblioteca RoyoQuant

La biblioteca abierta de estrategias de RoyoQuant (`library/`) incluye fichas curadas originales de RoyoTech (licencia **MIT**) y adaptaciones de recursos educativos abiertos, respetando sus licencias y atribución explícita.

## `awesome-claude-trading`

- **Autor original:** `@RitOnchain` (`https://x.com/RitOnchain`)
- **Repositorio:** `https://github.com/RitOnchain/awesome-claude-trading`
- **Commit de referencia:** `4c1ddb2f9cc33f467e179cd5efd3461968863919` (2026-12-09)
- **Licencia original:**
  - **Contenido escrito** (Markdown, texto, tablas y prompts): **Creative Commons Attribution 4.0 International (CC BY 4.0)** — `https://creativecommons.org/licenses/by/4.0/`
  - **Código fuente** (`code/`, `.claude/`): **MIT License**
- **Qué se adaptó:**
  - Las 44 guías de estrategias en `strategies/` fueron traducidas al español, ampliadas con fundamento económico/matemático/científico (incluyendo literatura de replicación y decaimiento post-publicación), modos de fallo, aplicabilidad práctica para una persona en Chile (XTB Chile, contado, USD/CLP) y reclasificadas con criterios pedagógicos (`patrimonial_xtb`, `experimental`, `conceptual`, `contraejemplo`, `hipotesis_pendiente`, `descartada`).
  - Se removieron afirmaciones de rendimiento sin respaldo y se prohibió por código cualquier clave de autocertificación dentro de las fichas.
  - Los scripts Python (`code/qtlib.py` y `code/strategies/*.py`) **no** se incorporan como oráculos sin correcciones; ver la auditoría independiente en [`validation/ritonchain-audit/REPORT.md`](../validation/ritonchain-audit/REPORT.md).

## `opentick`

- **Autor original:** `@RitOnchain`
- **Repositorio:** `https://github.com/RitOnchain/opentick`
- **Commit de referencia:** `5ca2a77fc4cc3e97cfd19509753653a6c237b265` (2026-12-20)
- **Licencia original:** **MIT License**
- **Qué se adoptó:** únicamente conceptos de diseño (contabilidad en punto fijo para evitar deriva de redondeo y máquina de estados para reproducción histórica). **No** se incorporó el código en Rattle ni la interfaz cripto con apalancamiento 10×; el motor de reproducción histórica anti-leakage de RoyoQuant (`crates/royoquant-core/src/replay.rs`) fue escrito desde cero en Rust con truncamiento estricto del lado del servidor.

## `hft.md`

- **Sitio:** `https://hft.md`
- **Licencia:** No se encontró repositorio público ni licencia abierta explícita.
- **Uso en RoyoQuant:** **Solo enlaces externos** como material complementario opcional. No se ha copiado ni embebido código, texto ni visualizaciones 3D de `hft.md`.

## RoyoQuant (`royoquant-core`)

- **Autor:** RoyoTech
- **Licencia:** **MIT License** (ver [`LICENSE`](../LICENSE)).
- Todas las fichas bajo `library/catalog/royoquant-core/` y las implementaciones en Rust son originales de RoyoQuant.
