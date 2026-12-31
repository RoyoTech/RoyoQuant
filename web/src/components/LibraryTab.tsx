import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { BookOpen, Play, Search, ShieldAlert } from 'lucide-react';

interface StrategyCard {
  id: string;
  name: string;
  name_original?: string | null;
  category: string;
  level: string;
  summary: string;
  problem: string;
  foundation: { economic: string; mathematical: string; scientific: string };
  rules: string[];
  applicability_conditions: string[];
  failure_modes: string[];
  costs_and_risks: string;
  data_required: string[];
  practical_applicability: string;
  xtb_chile: { implementable: boolean; instruments: string[]; notes: string };
  benchmarks: string[];
  classification: string;
  classification_rationale: string;
  scientific_status: string;
  educational_value: string;
  learning_activities: string[];
  implementation: {
    rust_strategy_id: string | null;
    params: Record<string, unknown>;
    universe: string[];
    python_reference?: string | null;
  };
  references: string[];
  provenance: {
    source: string;
    source_url: string;
    license: string;
    original_author: string;
    adapted_by: string;
    changes: string;
  };
  lineage: { version: string; parent: string | null; authors: string[]; created: string };
  related: string[];
  origin_tier: string;
}

interface LibraryResponse {
  cards: StrategyCard[];
  report: {
    total_cards: number;
    runnable_in_rust: number;
    valid: boolean;
    issues: { file: string; card_id?: string | null; message: string }[];
  };
}

interface EvalResult {
  card_id: string;
  result: {
    strategy_id: string;
    strategy_name: string;
    is_sharpe: number;
    oos_sharpe: number;
    verdict: string;
    verdict_reason: string;
    metrics: {
      total_return: number;
      total_return_clp: number;
      excess_return_vs_bench: number;
      max_drawdown: number;
      total_fees_usd: number;
      deflated_sharpe_ratio: number;
    };
  };
}

const CLASS_LABEL: Record<string, string> = {
  patrimonial_xtb: 'Patrimonial XTB',
  experimental: 'Experimental',
  conceptual: 'Conceptual',
  contraejemplo: 'Contraejemplo',
  hipotesis_pendiente: 'Hipótesis pendiente',
  descartada: 'Descartada',
};

const SCI_LABEL: Record<string, string> = {
  replicada_amplia: 'Replicada amplia',
  evidencia_mixta: 'Evidencia mixta',
  debilitada_post_publicacion: 'Debilitada post-pub.',
  estudio_unico: 'Estudio único',
  sin_evidencia_academica: 'Sin evidencia',
};

export default function LibraryTab({ currency }: { currency: 'USD' | 'CLP' }) {
  const [data, setData] = useState<LibraryResponse | null>(null);
  const [query, setQuery] = useState('');
  const [catFilter, setCatFilter] = useState('all');
  const [classFilter, setClassFilter] = useState('all');
  const [onlyRunnable, setOnlyRunnable] = useState(false);
  const [selected, setSelected] = useState<StrategyCard | null>(null);
  const [evalBusy, setEvalBusy] = useState(false);
  const [evalResult, setEvalResult] = useState<EvalResult | null>(null);
  const [evalError, setEvalError] = useState<string | null>(null);

  const load = useCallback(async () => {
    const res = await fetch('/api/library');
    if (res.ok) {
      const json: LibraryResponse = await res.json();
      setData(json);
    }
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  const categories = useMemo(() => {
    const s = new Set((data?.cards || []).map((c) => c.category));
    return ['all', ...Array.from(s).sort()];
  }, [data]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (data?.cards || []).filter((c) => {
      if (catFilter !== 'all' && c.category !== catFilter) return false;
      if (classFilter !== 'all' && c.classification !== classFilter) return false;
      if (onlyRunnable && !c.implementation.rust_strategy_id) return false;
      if (!q) return true;
      return (
        c.name.toLowerCase().includes(q) ||
        c.id.toLowerCase().includes(q) ||
        c.summary.toLowerCase().includes(q) ||
        c.problem.toLowerCase().includes(q)
      );
    });
  }, [data, query, catFilter, classFilter, onlyRunnable]);

  const runEval = async (card: StrategyCard) => {
    setEvalBusy(true);
    setEvalError(null);
    setEvalResult(null);
    try {
      const res = await fetch(`/api/library/${encodeURIComponent(card.id)}/evaluate`, {
        method: 'POST',
      });
      const json = await res.json();
      if (!res.ok) {
        setEvalError(json.error || `HTTP ${res.status}`);
      } else {
        setEvalResult(json);
      }
    } catch (e) {
      setEvalError(String(e));
    } finally {
      setEvalBusy(false);
    }
  };

  return (
    <div>
      <div className="panel" style={{ marginBottom: 16 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 12 }}>
          <div>
            <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}>
              <BookOpen size={20} /> Biblioteca Abierta de Estrategias
            </h2>
            <p className="muted" style={{ margin: '4px 0 0' }}>
              Ninguna ficha puede autocertificarse: la validez científica, la corrección del código y la eficacia financiera se evalúan por separado (ejecución realista <code>lag=1</code>, costos XTB Chile).
            </p>
          </div>
          {data && (
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              <span className="pill">{data.report.total_cards} fichas</span>
              <span className="pill">{data.report.runnable_in_rust} ejecutables en Rust</span>
              <span className={`pill ${data.report.valid ? 'ok' : 'warn'}`}>
                {data.report.valid ? 'Esquema válido' : `${data.report.issues.length} avisos`}
              </span>
            </div>
          )}
        </div>

        <div style={{ display: 'flex', gap: 10, marginTop: 14, flexWrap: 'wrap', alignItems: 'center' }}>
          <div style={{ position: 'relative', flex: '1 1 220px' }}>
            <Search size={14} style={{ position: 'absolute', left: 10, top: 10, opacity: 0.6 }} />
            <input
              type="text"
              placeholder="Buscar estrategia, problema o id…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              style={{ width: '100%', padding: '7px 10px 7px 30px' }}
            />
          </div>
          <select value={catFilter} onChange={(e) => setCatFilter(e.target.value)}>
            {categories.map((cat) => (
              <option key={cat} value={cat}>
                {cat === 'all' ? 'Todas las categorías' : cat}
              </option>
            ))}
          </select>
          <select value={classFilter} onChange={(e) => setClassFilter(e.target.value)}>
            <option value="all">Todas las clasificaciones</option>
            {Object.entries(CLASS_LABEL).map(([k, v]) => (
              <option key={k} value={k}>{v}</option>
            ))}
          </select>
          <label style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 13 }}>
            <input
              type="checkbox"
              checked={onlyRunnable}
              onChange={(e) => setOnlyRunnable(e.target.checked)}
            />
            Solo ejecutables en Rust
          </label>
        </div>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: selected ? 'minmax(0, 1fr) minmax(0, 1.15fr)' : '1fr', gap: 16 }}>
        <div className="panel" style={{ maxHeight: 680, overflowY: 'auto' }}>
          <table className="data-table">
            <thead>
              <tr>
                <th>Estrategia</th>
                <th>Clasificación</th>
                <th>Evidencia</th>
                <th>Rust</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((c) => (
                <tr
                  key={c.id}
                  onClick={() => {
                    setSelected(c);
                    setEvalResult(null);
                    setEvalError(null);
                  }}
                  style={{
                    cursor: 'pointer',
                    background: selected?.id === c.id ? 'rgba(11, 107, 85, 0.08)' : undefined,
                  }}
                >
                  <td>
                    <div style={{ fontWeight: 600 }}>{c.name}</div>
                    <div className="muted" style={{ fontSize: 12 }}>{c.category} · {c.level}</div>
                  </td>
                  <td><span className="pill">{CLASS_LABEL[c.classification] || c.classification}</span></td>
                  <td style={{ fontSize: 12 }}>{SCI_LABEL[c.scientific_status] || c.scientific_status}</td>
                  <td style={{ fontSize: 12 }}>
                    {c.implementation.rust_strategy_id ? (
                      <strong className="pos">✓ {c.implementation.rust_strategy_id}</strong>
                    ) : (
                      <span className="muted">Conceptual</span>
                    )}
                  </td>
                </tr>
              ))}
              {filtered.length === 0 && (
                <tr>
                  <td colSpan={4} className="muted" style={{ textAlign: 'center', padding: 24 }}>
                    Sin fichas que coincidan con el filtro.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>

        {selected && (
          <div className="panel" style={{ maxHeight: 680, overflowY: 'auto' }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 10 }}>
              <div>
                <h3 style={{ margin: 0 }}>{selected.name}</h3>
                <div className="muted" style={{ fontSize: 12, marginTop: 2 }}>
                  <code>{selected.id}</code> · v{selected.lineage.version} · {selected.provenance.source} ({selected.provenance.license})
                </div>
              </div>
              <button className="btn" onClick={() => setSelected(null)}>Cerrar</button>
            </div>

            <p style={{ marginTop: 10 }}>{selected.summary}</p>

            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginBottom: 12 }}>
              <span className="pill">{CLASS_LABEL[selected.classification] || selected.classification}</span>
              <span className="pill">{SCI_LABEL[selected.scientific_status] || selected.scientific_status}</span>
              <span className="pill">
                XTB Chile contado: {selected.xtb_chile.implementable ? 'Sí' : 'No'}
              </span>
            </div>

            {selected.implementation.rust_strategy_id && (
              <div style={{ padding: 12, borderRadius: 8, background: 'rgba(11, 107, 85, 0.07)', marginBottom: 14 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                  <div style={{ fontSize: 13 }}>
                    Implementación Rust: <code>{selected.implementation.rust_strategy_id}</code> (ejecución realista <code>lag=1</code>)
                  </div>
                  <button
                    className="btn primary"
                    disabled={evalBusy}
                    onClick={() => runEval(selected)}
                    style={{ display: 'flex', alignItems: 'center', gap: 6 }}
                  >
                    <Play size={14} /> {evalBusy ? 'Evaluando…' : 'Evaluar con datos reales'}
                  </button>
                </div>
                {evalError && (
                  <div className="neg" style={{ marginTop: 8, fontSize: 13 }}>
                    <ShieldAlert size={14} /> {evalError}
                  </div>
                )}
                {evalResult && (
                  <div style={{ marginTop: 10, fontSize: 13, borderTop: '1px solid rgba(0,0,0,0.08)', paddingTop: 10 }}>
                    <div><strong>Veredicto honesto:</strong> <code>{evalResult.result.verdict}</code> — {evalResult.result.verdict_reason}</div>
                    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 8, marginTop: 8 }}>
                      <div><span className="muted">Retorno ({currency})</span><br /><strong>{((currency === 'CLP' ? evalResult.result.metrics.total_return_clp : evalResult.result.metrics.total_return) * 100).toFixed(2)}%</strong></div>
                      <div><span className="muted">Exceso vs SPY</span><br /><strong>{(evalResult.result.metrics.excess_return_vs_bench * 100).toFixed(2)}%</strong></div>
                      <div><span className="muted">Sharpe OOS</span><br /><strong>{evalResult.result.oos_sharpe.toFixed(2)}</strong></div>
                      <div><span className="muted">Max DD / Fees</span><br /><strong>{(evalResult.result.metrics.max_drawdown * 100).toFixed(2)}% / ${evalResult.result.metrics.total_fees_usd.toFixed(0)}</strong></div>
                    </div>
                  </div>
                )}
              </div>
            )}

            <h4>Problema que busca resolver</h4>
            <p style={{ fontSize: 14 }}>{selected.problem}</p>

            <h4>Fundamento (económico, matemático y científico)</h4>
            <ul style={{ fontSize: 13, lineHeight: 1.55 }}>
              <li><strong>Económico:</strong> {selected.foundation.economic}</li>
              <li><strong>Matemático:</strong> {selected.foundation.mathematical}</li>
              <li><strong>Evidencia científica:</strong> {selected.foundation.scientific}</li>
            </ul>

            <h4>Cuándo fracasa y riesgos</h4>
            <ul style={{ fontSize: 13, lineHeight: 1.55 }}>
              {selected.failure_modes.map((m, i) => <li key={i}>{m}</li>)}
            </ul>
            <p style={{ fontSize: 13 }}><strong>Costos y riesgos:</strong> {selected.costs_and_risks}</p>

            <h4>XTB Chile y aplicabilidad práctica</h4>
            <p style={{ fontSize: 13 }}>{selected.practical_applicability} — {selected.xtb_chile.notes}</p>
            <p style={{ fontSize: 12 }} className="muted"><strong>Por qué se clasifica así:</strong> {selected.classification_rationale}</p>

            <h4>Valor educativo y actividades con IA</h4>
            <p style={{ fontSize: 13 }}>{selected.educational_value}</p>
            <ul style={{ fontSize: 13, lineHeight: 1.55 }}>
              {selected.learning_activities.map((a, i) => <li key={i}>{a}</li>)}
            </ul>

            <h4>Referencias y atribución</h4>
            <ul style={{ fontSize: 12, lineHeight: 1.5 }}>
              {selected.references.map((r, i) => <li key={i}>{r}</li>)}
            </ul>
            <p className="muted" style={{ fontSize: 12 }}>
              Fuente: <a href={selected.provenance.source_url} target="_blank" rel="noreferrer">{selected.provenance.source}</a> · Autor original: {selected.provenance.original_author} · Licencia: {selected.provenance.license}
            </p>
          </div>
        )}
      </div>
    </div>
  );
}
