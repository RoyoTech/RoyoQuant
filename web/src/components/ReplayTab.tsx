import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Clock, Lock, FastForward, RotateCcw } from 'lucide-react';
import {
  ColorType,
  CrosshairMode,
  LineSeries,
  LineStyle,
  createChart,
  type ISeriesApi,
  type LineData,
  type MouseEventParams,
  type Time,
} from 'lightweight-charts';
import ChartAttribution from './ChartAttribution';

interface ReplaySnapshot {
  session_id: string;
  symbols: string[];
  benchmark_symbol: string;
  cutoff_index: number;
  total_days: number;
  cutoff_date: string;
  finished: boolean;
  visible_dates: string[];
  visible_prices: number[][];
  visible_usd_clp: number[];
  student_equity_usd: number;
  benchmark_equity_usd: number;
  equal_weight_equity_usd: number;
  current_weights: number[];
  total_fees_usd: number;
  decisions: { index: number; date: string; target_weights: number[]; rationale: string }[];
}

const fmtUsd = (v: number) =>
  new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', maximumFractionDigits: 0 }).format(v);

const fmtClp = (v: number) =>
  new Intl.NumberFormat('es-CL', { style: 'currency', currency: 'CLP', maximumFractionDigits: 0 }).format(v);

const COLORS = ['#0b6b55', '#c99a3f', '#1f5a7a', '#8c3b2b', '#5b4b8a', '#4f6d4a'];

function ClosesChart({ snap }: { snap: ReplaySnapshot }) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const seriesRef = useRef<{ sym: string; series: ISeriesApi<'Line'> }[]>([]);
  const [hoverDate, setHoverDate] = useState<string | null>(null);
  const [hoverValues, setHoverValues] = useState<Record<string, number> | null>(null);

  // Cierres visibles, sin muestreo ni imputación: base 100 en el primer cierre visible.
  const normalized = useMemo(() => {
    const base = snap.visible_prices[0] ?? [];
    return snap.symbols.map((sym, j) => ({
      sym,
      points: snap.visible_dates.map((date, idx) => ({
        time: date as Time,
        value: Number(
          ((snap.visible_prices[idx][j] / Math.max(base[j] ?? 1, 1e-9)) * 100).toFixed(2),
        ),
      })),
    }));
  }, [snap.symbols, snap.visible_dates, snap.visible_prices]);

  const seriesKey = snap.symbols.join('|');

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const chart = createChart(host, {
      autoSize: true,
      layout: {
        background: { type: ColorType.Solid, color: '#fffdf9' },
        textColor: '#33443d',
        fontFamily: 'var(--sans)',
        attributionLogo: true,
      },
      grid: {
        vertLines: { color: 'rgba(22, 35, 30, 0.06)' },
        horzLines: { color: 'rgba(22, 35, 30, 0.08)' },
      },
      rightPriceScale: { borderColor: '#e3ddd1', scaleMargins: { top: 0.12, bottom: 0.12 } },
      timeScale: { borderColor: '#e3ddd1', fixLeftEdge: true, fixRightEdge: true },
      crosshair: { mode: CrosshairMode.Normal },
      localization: { locale: 'es-CL' },
    });

    const refs = snap.symbols.map((sym, j) => {
      const series = chart.addSeries(LineSeries, {
        color: COLORS[j % COLORS.length],
        lineWidth: sym === snap.benchmark_symbol ? 3 : 2,
        title: sym,
        priceLineVisible: sym === snap.benchmark_symbol,
        lastValueVisible: sym === snap.benchmark_symbol,
      });
      if (j === 0) {
        series.createPriceLine({
          price: 100,
          color: 'rgba(22, 35, 30, 0.35)',
          lineWidth: 1,
          lineStyle: LineStyle.Dotted,
          axisLabelVisible: false,
          title: 'Base 100',
        });
      }
      return { sym, series };
    });
    seriesRef.current = refs;

    const onCrosshairMove = (param: MouseEventParams<Time>) => {
      if (!param.time || !param.point) {
        setHoverDate(null);
        setHoverValues(null);
        return;
      }
      const values: Record<string, number> = {};
      for (const { sym, series } of refs) {
        const point = param.seriesData.get(series) as LineData<Time> | undefined;
        if (point && 'value' in point) values[sym] = point.value;
      }
      setHoverDate(typeof param.time === 'string' ? param.time : null);
      setHoverValues(values);
    };
    chart.subscribeCrosshairMove(onCrosshairMove);

    return () => {
      seriesRef.current = [];
      chart.remove();
    };
  }, [seriesKey, snap.benchmark_symbol]);

  useEffect(() => {
    if (!hostRef.current) return;
    for (const { sym, series } of seriesRef.current) {
      const entry = normalized.find((n) => n.sym === sym);
      if (entry) series.setData(entry.points);
    }
  }, [normalized]);

  return (
    <div>
      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 14, alignItems: 'baseline', fontSize: 12, marginBottom: 6 }}>
        {snap.symbols.map((sym, j) => {
          const points = normalized.find((n) => n.sym === sym)?.points ?? [];
          const value = hoverValues?.[sym] ?? points[points.length - 1]?.value;
          return (
            <span key={sym} style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
              <span style={{ width: 9, height: 9, borderRadius: 2, background: COLORS[j % COLORS.length] }} />
              {sym} <strong className="tabular">{value == null ? '—' : value.toFixed(2)}</strong>
            </span>
          );
        })}
        <span className="muted">{hoverDate ?? 'Pasa el cursor sobre el gráfico'}</span>
      </div>
      <div
        ref={hostRef}
        role="img"
        aria-label="Cierres históricos visibles normalizados a base 100 por símbolo"
        style={{ width: '100%', height: 320 }}
      />
      <ChartAttribution note="Cierres visibles · base 100 · sin datos futuros" />
    </div>
  );
}

export default function ReplayTab({ currency }: { currency: 'USD' | 'CLP' }) {
  const [snap, setSnap] = useState<ReplaySnapshot | null>(null);
  const [weights, setWeights] = useState<number[]>([]);
  const [rationale, setRationale] = useState('');
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);

  const startSession = useCallback(async () => {
    setBusy(true);
    setMsg(null);
    try {
      const res = await fetch('/api/replay/session', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ fee_bps: 53.0 }),
      });
      if (res.ok) {
        const s: ReplaySnapshot = await res.json();
        setSnap(s);
        setWeights(s.current_weights.map((w) => Number((w * 100).toFixed(1))));
      }
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    startSession();
  }, [startSession]);

  const lockDecision = async () => {
    if (!snap) return;
    setBusy(true);
    setMsg(null);
    try {
      const sum = weights.reduce((a, b) => a + b, 0);
      if (sum > 100.01) {
        setMsg('La suma de pesos no puede superar 100% (sin apalancamiento). El resto queda en efectivo.');
        return;
      }
      const res = await fetch(`/api/replay/${snap.session_id}/decide`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          weights: weights.map((w) => Math.max(0, w) / 100),
          rationale,
        }),
      });
      const json = await res.json();
      if (!res.ok) {
        setMsg(json.error || 'Error al registrar decisión');
      } else {
        setSnap(json);
        setRationale('');
        setMsg(`Decisión bloqueada en ${json.cutoff_date}. Ahora avanza el tiempo para ver qué ocurrió.`);
      }
    } finally {
      setBusy(false);
    }
  };

  const stepForward = async (days: number) => {
    if (!snap) return;
    setBusy(true);
    setMsg(null);
    try {
      const res = await fetch(`/api/replay/${snap.session_id}/step`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ days }),
      });
      if (res.ok) {
        const s: ReplaySnapshot = await res.json();
        setSnap(s);
        setWeights(s.current_weights.map((w) => Number((w * 100).toFixed(1))));
      }
    } finally {
      setBusy(false);
    }
  };

  const fx = snap?.visible_usd_clp[snap.visible_usd_clp.length - 1] || 950;
  const fmtMoney = (usd: number) => (currency === 'CLP' ? fmtClp(usd * fx) : fmtUsd(usd));
  const totalPct = weights.reduce((a, b) => a + b, 0);
  const cashPct = Math.max(0, 100 - totalPct);

  return (
    <div>
      <div className="panel" style={{ marginBottom: 16 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 12 }}>
          <div>
            <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}>
              <Clock size={20} /> Máquina del Tiempo (Reproducción Anti-Leakage)
            </h2>
            <p className="muted" style={{ margin: '4px 0 0' }}>
              El servidor trunca físicamente los datos posteriores a la fecha actual: <strong>ninguna vela futura llega a tu navegador</strong>. Decide solo con lo que sabías ese día, avanza el calendario y compárate con el S&amp;P 500.
            </p>
          </div>
          <button className="btn" onClick={startSession} disabled={busy} style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            <RotateCcw size={14} /> Reiniciar sesión
          </button>
        </div>

        {snap && (
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, minmax(0, 1fr))', gap: 12, marginTop: 14 }}>
            <div className="kpi-card">
              <div className="muted" style={{ fontSize: 12 }}>Fecha visible (corte)</div>
              <div style={{ fontSize: 20, fontWeight: 700 }}>{snap.cutoff_date}</div>
              <div className="muted" style={{ fontSize: 11 }}>Día {snap.cutoff_index + 1} de {snap.total_days}</div>
            </div>
            <div className="kpi-card">
              <div className="muted" style={{ fontSize: 12 }}>Tu cartera ({currency})</div>
              <div style={{ fontSize: 20, fontWeight: 700 }}>{fmtMoney(snap.student_equity_usd)}</div>
              <div className="muted" style={{ fontSize: 11 }}>Costos pagados: {fmtMoney(snap.total_fees_usd)}</div>
            </div>
            <div className="kpi-card">
              <div className="muted" style={{ fontSize: 12 }}>Benchmark ({snap.benchmark_symbol})</div>
              <div style={{ fontSize: 20, fontWeight: 700 }}>{fmtMoney(snap.benchmark_equity_usd)}</div>
              <div className="muted" style={{ fontSize: 11 }}>Diferencia: {fmtMoney(snap.student_equity_usd - snap.benchmark_equity_usd)}</div>
            </div>
            <div className="kpi-card">
              <div className="muted" style={{ fontSize: 12 }}>Equiponderada (B&amp;H)</div>
              <div style={{ fontSize: 20, fontWeight: 700 }}>{fmtMoney(snap.equal_weight_equity_usd)}</div>
              <div className="muted" style={{ fontSize: 11 }}>Decisiones tomadas: {snap.decisions.length}</div>
            </div>
          </div>
        )}
      </div>

      {snap && (
        <div style={{ display: 'grid', gridTemplateColumns: 'minmax(0, 1.45fr) minmax(0, 1fr)', gap: 16 }}>
          <div className="panel">
            <h3 style={{ marginTop: 0 }}>Precios históricos visibles (Base 100 al inicio)</h3>
            <ClosesChart key={snap.session_id} snap={snap} />

            <div style={{ display: 'flex', gap: 10, marginTop: 14, flexWrap: 'wrap', alignItems: 'center' }}>
              <button className="btn primary" disabled={busy || snap.finished} onClick={() => stepForward(21)} style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                <FastForward size={14} /> Avanzar 1 mes (21d)
              </button>
              <button className="btn" disabled={busy || snap.finished} onClick={() => stepForward(63)}>
                Avanzar 3 meses (63d)
              </button>
              <button className="btn" disabled={busy || snap.finished} onClick={() => stepForward(5)}>
                Avanzar 1 semana (5d)
              </button>
              {snap.finished && <span className="pill ok">¡Llegaste al presente! Compara tus decisiones vs S&amp;P 500.</span>}
            </div>
          </div>

          <div className="panel">
            <h3 style={{ marginTop: 0, display: 'flex', alignItems: 'center', gap: 6 }}>
              <Lock size={16} /> Tu decisión hoy ({snap.cutoff_date})
            </h3>
            <p className="muted" style={{ fontSize: 12 }}>
              Asigna porcentajes (long-only, sin apalancamiento). Lo que sobre queda en efectivo (0%). Se cobra costo realista de XTB Chile (~0,53% por rotación).
            </p>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              {snap.symbols.map((sym, j) => (
                <label key={sym} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, fontSize: 13 }}>
                  <strong>{sym}</strong>
                  <input
                    type="number"
                    min={0}
                    max={100}
                    step={5}
                    value={weights[j] ?? 0}
                    onChange={(e) => {
                      const next = [...weights];
                      next[j] = Number(e.target.value) || 0;
                      setWeights(next);
                    }}
                    style={{ width: 90, textAlign: 'right' }}
                  />
                </label>
              ))}
              <div style={{ fontSize: 12, display: 'flex', justifyContent: 'space-between', paddingTop: 4, borderTop: '1px solid rgba(0,0,0,0.08)' }}>
                <span>Invertido: <strong>{totalPct.toFixed(1)}%</strong></span>
                <span>Efectivo: <strong>{cashPct.toFixed(1)}%</strong></span>
              </div>
              <input
                type="text"
                placeholder="¿Por qué tomas esta decisión hoy? (se guarda en tu diario)"
                value={rationale}
                onChange={(e) => setRationale(e.target.value)}
              />
              <button className="btn primary" disabled={busy || snap.finished} onClick={lockDecision}>
                Registrar y bloquear decisión
              </button>
              {msg && <div style={{ fontSize: 12, marginTop: 4 }}>{msg}</div>}
            </div>

            {snap.decisions.length > 0 && (
              <div style={{ marginTop: 14, borderTop: '1px solid rgba(0,0,0,0.08)', paddingTop: 10 }}>
                <h4 style={{ margin: '0 0 6px' }}>Diario de decisiones</h4>
                <ul style={{ fontSize: 12, paddingLeft: 18, margin: 0 }}>
                  {snap.decisions.slice(-5).reverse().map((d, i) => (
                    <li key={i}>
                      <strong>{d.date}</strong>: {d.rationale || 'Sin nota'}
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
