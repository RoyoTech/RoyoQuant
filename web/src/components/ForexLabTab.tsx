import React, { useCallback, useEffect, useState } from 'react';
import { Activity, AlertTriangle, CandlestickChart, Play } from 'lucide-react';

interface ForexCandle {
  index: number;
  label: string;
  open: number;
  high: number;
  low: number;
  close: number;
  is_event: boolean;
}

interface ForexLegOutcome {
  side: string;
  entry_price: number;
  planned_stop: number;
  planned_tp: number;
  exit_price: number;
  exit_reason: string;
  exit_candle: number;
  pnl_usd: number;
  slippage_cost_usd: number;
  spread_cost_usd: number;
}

interface ForexStraddleReport {
  config: {
    pair: string;
    scenario: string;
    capital_per_leg_usd: number;
    leverage: number;
    stop_loss_pct: number;
    take_profit_pct: number;
  };
  entry_mid: number;
  notional_per_leg_usd: number;
  candles: ForexCandle[];
  ideal_long: ForexLegOutcome;
  ideal_short: ForexLegOutcome;
  ideal_net_pnl_usd: number;
  real_long: ForexLegOutcome;
  real_short: ForexLegOutcome;
  real_net_pnl_usd: number;
  planned_max_loss_one_leg_usd: number;
  lesson_summary: string;
  double_stop_out: boolean;
  disclaimer: string;
}

const fmtUsd = (v: number) =>
  `${v >= 0 ? '+' : ''}${new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', maximumFractionDigits: 2 }).format(v)}`;

const SCENARIOS = [
  { id: 'whipsaw', label: 'Doble golpe (Whipsaw Fed)' },
  { id: 'gap_up', label: 'Salto / Gap sobre el Stop' },
  { id: 'clean_trend', label: 'Tendencia limpia' },
  { id: 'quiet_chop', label: 'Noticia descontada (lateral)' },
];

function CandleChartSvg({
  candles,
  entryMid,
  slPct,
  tpPct,
  pair,
}: {
  candles: ForexCandle[];
  entryMid: number;
  slPct: number;
  tpPct: number;
  pair: string;
}) {
  const W = 720;
  const H = 290;
  const padL = 62;
  const padR = 16;
  const padT = 18;
  const padB = 34;

  const slLong = entryMid * (1 - slPct / 100);
  const slShort = entryMid * (1 + slPct / 100);
  const tpLong = entryMid * (1 + tpPct / 100);
  const tpShort = entryMid * (1 - tpPct / 100);

  const vals = candles.flatMap((c) => [c.high, c.low]).concat([slLong, slShort, tpLong, tpShort]);
  const minP = Math.min(...vals);
  const maxP = Math.max(...vals);
  const span = Math.max(maxP - minP, entryMid * 0.002);
  const y = (p: number) => padT + ((maxP - p) / span) * (H - padT - padB);
  const stepX = (W - padL - padR) / Math.max(candles.length, 1);
  const decimals = pair.includes('EUR') ? 4 : 2;

  return (
    <svg viewBox={`0 0 ${W} ${H}`} style={{ width: '100%', height: 'auto', display: 'block' }}>
      <rect x={0} y={0} width={W} height={H} rx={10} fill="#faf8f3" stroke="#e3ddd1" />
      {/* Event highlight band */}
      {candles
        .filter((c) => c.is_event)
        .map((c) => (
          <rect
            key={`ev-${c.index}`}
            x={padL + c.index * stepX}
            y={padT}
            width={stepX}
            height={H - padT - padB}
            fill="rgba(201, 154, 63, 0.14)"
          />
        ))}
      {/* Horizontal reference lines: Entry, SL, TP */}
      <line x1={padL} x2={W - padR} y1={y(entryMid)} y2={y(entryMid)} stroke="#5d6c65" strokeDasharray="4 4" />
      <text x={padL - 6} y={y(entryMid) + 4} textAnchor="end" fontSize={10} fill="#33443d">
        {entryMid.toFixed(decimals)}
      </text>

      <line x1={padL} x2={W - padR} y1={y(slLong)} y2={y(slLong)} stroke="#b23a2f" strokeDasharray="3 3" />
      <line x1={padL} x2={W - padR} y1={y(slShort)} y2={y(slShort)} stroke="#b23a2f" strokeDasharray="3 3" />
      <text x={W - padR - 4} y={y(slShort) - 4} textAnchor="end" fontSize={9.5} fill="#8f2e25">
        SL Oso {slShort.toFixed(decimals)}
      </text>
      <text x={W - padR - 4} y={y(slLong) + 11} textAnchor="end" fontSize={9.5} fill="#8f2e25">
        SL Toro {slLong.toFixed(decimals)}
      </text>

      <line x1={padL} x2={W - padR} y1={y(tpLong)} y2={y(tpLong)} stroke="#0b6b55" strokeDasharray="5 3" />
      <line x1={padL} x2={W - padR} y1={y(tpShort)} y2={y(tpShort)} stroke="#0b6b55" strokeDasharray="5 3" />

      {/* Candlesticks */}
      {candles.map((c) => {
        const cx = padL + c.index * stepX + stepX / 2;
        const bull = c.close >= c.open;
        const color = bull ? '#0b6b55' : '#b23a2f';
        const bodyTop = y(Math.max(c.open, c.close));
        const bodyH = Math.max(Math.abs(y(c.open) - y(c.close)), 2);
        const bw = Math.max(stepX * 0.56, 8);
        return (
          <g key={c.index}>
            <line x1={cx} x2={cx} y1={y(c.high)} y2={y(c.low)} stroke={color} strokeWidth={1.6} />
            <rect x={cx - bw / 2} y={bodyTop} width={bw} height={bodyH} fill={color} rx={1.5} />
            <text x={cx} y={H - 12} textAnchor="middle" fontSize={9.5} fill="#5d6c65">
              {c.label}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

export default function ForexLabTab() {
  const [pair, setPair] = useState('USD/CLP');
  const [scenario, setScenario] = useState('whipsaw');
  const [capital, setCapital] = useState(1000);
  const [leverage, setLeverage] = useState(5);
  const [slPct, setSlPct] = useState(0.45);
  const [tpPct, setTpPct] = useState(1.2);
  const [report, setReport] = useState<ForexStraddleReport | null>(null);
  const [busy, setBusy] = useState(false);

  const runSim = useCallback(async () => {
    setBusy(true);
    try {
      const res = await fetch('/api/labs/forex-straddle', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          pair,
          scenario,
          capital_per_leg_usd: capital,
          leverage,
          stop_loss_pct: slPct,
          take_profit_pct: tpPct,
          realistic_mode: true,
        }),
      });
      if (res.ok) {
        setReport(await res.json());
      }
    } finally {
      setBusy(false);
    }
  }, [pair, scenario, capital, leverage, slPct, tpPct]);

  useEffect(() => {
    runSim();
  }, [runSim]);

  return (
    <div>
      <div className="panel" style={{ marginBottom: 16 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 12 }}>
          <div>
            <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}>
              <CandlestickChart size={20} /> Forex &amp; Reunión de la Fed — Lab Toro/Oso con Stops
            </h2>
            <p className="muted" style={{ margin: '4px 0 0' }}>
              Practica <strong>velas japonesas</strong>, <strong>Stop-Loss</strong>, <strong>Take-Profit</strong>, <strong>apalancamiento</strong> y noticias macro (Fed). Comprueba si apostar a ambos lados con stops realmente garantiza ganar más que perder.
            </p>
          </div>
          <button className="btn primary" onClick={runSim} disabled={busy} style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            <Play size={14} /> Simular escenario
          </button>
        </div>

        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(150px, 1fr))', gap: 10, marginTop: 14 }}>
          <label style={{ fontSize: 12 }}>
            <span className="muted">Par de monedas</span>
            <select value={pair} onChange={(e) => setPair(e.target.value)} style={{ width: '100%', marginTop: 4 }}>
              <option value="USD/CLP">USD/CLP (Dólar / Peso)</option>
              <option value="EUR/USD">EUR/USD (Euro / Dólar)</option>
            </select>
          </label>
          <label style={{ fontSize: 12 }}>
            <span className="muted">Escenario reunión Fed</span>
            <select value={scenario} onChange={(e) => setScenario(e.target.value)} style={{ width: '100%', marginTop: 4 }}>
              {SCENARIOS.map((s) => (
                <option key={s.id} value={s.id}>{s.label}</option>
              ))}
            </select>
          </label>
          <label style={{ fontSize: 12 }}>
            <span className="muted">Capital por punta (USD)</span>
            <input type="number" min={100} max={50000} step={100} value={capital} onChange={(e) => setCapital(Number(e.target.value) || 1000)} style={{ width: '100%', marginTop: 4 }} />
          </label>
          <label style={{ fontSize: 12 }}>
            <span className="muted">Apalancamiento ({leverage}x)</span>
            <input type="range" min={1} max={20} step={1} value={leverage} onChange={(e) => setLeverage(Number(e.target.value))} style={{ width: '100%', marginTop: 10 }} />
          </label>
          <label style={{ fontSize: 12 }}>
            <span className="muted">Stop-Loss ({slPct.toFixed(2)}%)</span>
            <input type="range" min={0.15} max={2.0} step={0.05} value={slPct} onChange={(e) => setSlPct(Number(e.target.value))} style={{ width: '100%', marginTop: 10 }} />
          </label>
          <label style={{ fontSize: 12 }}>
            <span className="muted">Take-Profit ({tpPct.toFixed(2)}%)</span>
            <input type="range" min={0.3} max={4.0} step={0.1} value={tpPct} onChange={(e) => setTpPct(Number(e.target.value))} style={{ width: '100%', marginTop: 10 }} />
          </label>
        </div>
      </div>

      {report && (
        <>
          <div className="panel" style={{ marginBottom: 16 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 10, flexWrap: 'wrap', gap: 8 }}>
              <h3 style={{ margin: 0 }}>Velas japonesas alrededor del anuncio Fed ({report.config.pair})</h3>
              <span className="muted" style={{ fontSize: 12 }}>
                Franja dorada = momento de la noticia (spread ensanchado 4× + slippage)
              </span>
            </div>
            <CandleChartSvg
              candles={report.candles}
              entryMid={report.entry_mid}
              slPct={slPct}
              tpPct={tpPct}
              pair={report.config.pair}
            />
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: 16, marginBottom: 16 }}>
            <div className="panel">
              <h3 style={{ marginTop: 0, display: 'flex', alignItems: 'center', gap: 6 }}>
                <Activity size={16} /> Mundo ideal (sin fricción)
              </h3>
              <div style={{ fontSize: 26, fontWeight: 700, color: report.ideal_net_pnl_usd >= 0 ? '#0b6b55' : '#b23a2f' }}>
                {fmtUsd(report.ideal_net_pnl_usd)}
              </div>
              <div className="muted" style={{ fontSize: 12, marginTop: 4 }}>
                Toro: {fmtUsd(report.ideal_long.pnl_usd)} ({report.ideal_long.exit_reason}) · Oso: {fmtUsd(report.ideal_short.pnl_usd)} ({report.ideal_short.exit_reason})
              </div>
            </div>

            <div className="panel" style={{ borderLeft: report.real_net_pnl_usd < 0 ? '4px solid #b23a2f' : '4px solid #0b6b55' }}>
              <h3 style={{ marginTop: 0, display: 'flex', alignItems: 'center', gap: 6 }}>
                <AlertTriangle size={16} /> Mundo real (spread 4× + slippage)
              </h3>
              <div style={{ fontSize: 26, fontWeight: 700, color: report.real_net_pnl_usd >= 0 ? '#0b6b55' : '#b23a2f' }}>
                {fmtUsd(report.real_net_pnl_usd)}
              </div>
              <div className="muted" style={{ fontSize: 12, marginTop: 4 }}>
                Toro: {fmtUsd(report.real_long.pnl_usd)} ({report.real_long.exit_reason}) · Oso: {fmtUsd(report.real_short.pnl_usd)} ({report.real_short.exit_reason})
              </div>
              <div className="muted" style={{ fontSize: 11.5, marginTop: 4 }}>
                Costos ocultos: spread {fmtUsd(-(report.real_long.spread_cost_usd + report.real_short.spread_cost_usd))} · slippage {fmtUsd(-(report.real_long.slippage_cost_usd + report.real_short.slippage_cost_usd))}
              </div>
            </div>
          </div>

          <div className="panel">
            <strong>Lección del experimento:</strong> {report.lesson_summary}
            <div className="muted" style={{ fontSize: 12, marginTop: 6 }}>{report.disclaimer}</div>
          </div>
        </>
      )}
    </div>
  );
}
