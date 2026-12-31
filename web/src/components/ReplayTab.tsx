import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { Clock, Lock, FastForward, RotateCcw } from 'lucide-react';
import {
  CartesianGrid,
  Legend,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';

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

  const chartData = useMemo(() => {
    if (!snap || snap.visible_dates.length === 0) return [];
    const base = snap.visible_prices[0];
    const step = Math.max(1, Math.floor(snap.visible_dates.length / 150));
    return snap.visible_dates
      .map((date, idx) => {
        const row: Record<string, string | number> = { date };
        snap.symbols.forEach((sym, j) => {
          row[sym] = Number(((snap.visible_prices[idx][j] / Math.max(base[j], 1e-9)) * 100).toFixed(2));
        });
        return row;
      })
      .filter((_, idx, arr) => idx % step === 0 || idx === arr.length - 1);
  }, [snap]);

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
            <div style={{ width: '100%', height: 320 }}>
              <ResponsiveContainer>
                <LineChart data={chartData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="rgba(0,0,0,0.08)" />
                  <XAxis dataKey="date" tick={{ fontSize: 11 }} minTickGap={30} />
                  <YAxis tick={{ fontSize: 11 }} domain={['auto', 'auto']} />
                  <Tooltip />
                  <Legend />
                  {snap.symbols.map((sym, j) => (
                    <Line
                      key={sym}
                      type="monotone"
                      dataKey={sym}
                      stroke={COLORS[j % COLORS.length]}
                      dot={false}
                      strokeWidth={sym === snap.benchmark_symbol ? 2.5 : 1.5}
                    />
                  ))}
                </LineChart>
              </ResponsiveContainer>
            </div>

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
