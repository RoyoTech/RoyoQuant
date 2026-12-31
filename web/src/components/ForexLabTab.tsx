import React, { useCallback, useEffect, useRef, useState } from 'react';
import { Activity, AlertTriangle, CandlestickChart, Play } from 'lucide-react';
import {
  CandlestickSeries,
  ColorType,
  CrosshairMode,
  LineStyle,
  createChart,
  createSeriesMarkers,
  type CandlestickData,
  type SeriesMarker,
  type Time,
  type UTCTimestamp,
} from 'lightweight-charts';
import ChartAttribution from './ChartAttribution';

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

function CandleChart({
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
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [hover, setHover] = useState<ForexCandle | null>(null);
  const decimals = pair.includes('EUR') ? 4 : 2;
  const shown = hover ?? candles[candles.length - 1];

  useEffect(() => {
    const host = hostRef.current;
    if (!host || candles.length === 0) return;

    // El backend entrega etiquetas relativas ("-5m"…"Fed+6"); se mapean a tiempos
    // sintéticos solo para el eje, sin alterar precios ni el orden de la serie.
    const baseTime = Date.UTC(2026, 0, 5) / 1000;
    const stride = 86_400;
    const labelByTime = new Map<number, string>();
    const data: CandlestickData<Time>[] = candles.map((c, i) => {
      const t = baseTime + i * stride;
      labelByTime.set(t, c.label);
      return { time: t as UTCTimestamp, open: c.open, high: c.high, low: c.low, close: c.close };
    });

    const formatTime = (time: Time) => {
      if (typeof time !== 'number') return String(time);
      const label = labelByTime.get(time);
      if (label) return label;
      const d = new Date(time * 1000);
      return `${String(d.getUTCDate()).padStart(2, '0')}/${String(d.getUTCMonth() + 1).padStart(2, '0')}`;
    };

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
      rightPriceScale: { borderColor: '#e3ddd1', scaleMargins: { top: 0.16, bottom: 0.12 } },
      timeScale: {
        borderColor: '#e3ddd1',
        fixLeftEdge: true,
        fixRightEdge: true,
        tickMarkFormatter: (time: Time) => formatTime(time),
      },
      localization: { locale: 'es-CL', timeFormatter: (time: Time) => formatTime(time) },
      crosshair: { mode: CrosshairMode.Normal },
    });

    const series = chart.addSeries(CandlestickSeries, {
      upColor: '#0b6b55',
      downColor: '#b23a2f',
      wickUpColor: '#0b6b55',
      wickDownColor: '#b23a2f',
      borderVisible: false,
      priceFormat: {
        type: 'price',
        precision: decimals,
        minMove: decimals === 4 ? 0.0001 : 0.01,
      },
    });
    series.setData(data);

    // Niveles de la simulación: entrada, stops y objetivos de ambas puntas.
    const levels: { price: number; color: string; title: string }[] = [
      { price: entryMid, color: '#5d6c65', title: 'Entrada' },
      { price: entryMid * (1 - slPct / 100), color: '#b23a2f', title: 'SL Toro' },
      { price: entryMid * (1 + slPct / 100), color: '#b23a2f', title: 'SL Oso' },
      { price: entryMid * (1 + tpPct / 100), color: '#0b6b55', title: 'TP Toro' },
      { price: entryMid * (1 - tpPct / 100), color: '#0b6b55', title: 'TP Oso' },
    ];
    for (const level of levels) {
      series.createPriceLine({
        price: level.price,
        color: level.color,
        title: level.title,
        lineWidth: 1,
        lineStyle: LineStyle.Dashed,
        axisLabelVisible: true,
      });
    }

    const eventMarkers: SeriesMarker<Time>[] = [];
    candles.forEach((c, i) => {
      if (c.is_event) {
        eventMarkers.push({
          time: (baseTime + i * stride) as UTCTimestamp,
          position: 'aboveBar',
          color: '#c99a3f',
          shape: 'square',
          text: 'Fed',
        });
      }
    });
    if (eventMarkers.length > 0) createSeriesMarkers(series, eventMarkers);

    chart.subscribeCrosshairMove((param) => {
      if (typeof param.time !== 'number') {
        setHover(null);
        return;
      }
      setHover(candles[Math.round((param.time - baseTime) / stride)] ?? null);
    });

    return () => chart.remove();
  }, [candles, entryMid, slPct, tpPct, decimals]);

  return (
    <div>
      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 12, alignItems: 'baseline', fontSize: 12, marginBottom: 6 }} className="tabular">
        <strong>{shown ? shown.label : '—'}</strong>
        <span>O <strong>{shown ? shown.open.toFixed(decimals) : '—'}</strong></span>
        <span>H <strong>{shown ? shown.high.toFixed(decimals) : '—'}</strong></span>
        <span>L <strong>{shown ? shown.low.toFixed(decimals) : '—'}</strong></span>
        <span>C <strong>{shown ? shown.close.toFixed(decimals) : '—'}</strong></span>
        <span className="muted">Entrada {entryMid.toFixed(decimals)}</span>
      </div>
      <div
        ref={hostRef}
        role="img"
        aria-label={`Velas japonesas de ${pair} con entrada, stop-loss y take-profit`}
        style={{ width: '100%', height: 290 }}
      />
      <ChartAttribution note="Velas de simulación · niveles SL/TP · sin datos reales" />
    </div>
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
                Marcadores dorados = momento de la noticia (spread ensanchado 4× + slippage)
              </span>
            </div>
            <CandleChart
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
