import React, { useCallback, useEffect, useMemo, useState } from 'react';
import {
  Activity,
  BookOpen,
  Briefcase,
  CandlestickChart,
  CheckCircle2,
  Clock,
  FlaskConical,
  Globe2,
  LayoutDashboard,
  RefreshCw,
  Scale,
  ShieldCheck,
  XCircle,
} from 'lucide-react';
import LibraryTab from './components/LibraryTab';
import ReplayTab from './components/ReplayTab';
import ForexLabTab from './components/ForexLabTab';
import {
  Area,
  AreaChart,
  CartesianGrid,
  Legend,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import type {
  CryptoLabReport,
  ExperimentRecord,
  LedgerEntry,
  LedgerVerification,
  ManualFill,
  MmSimReport,
  OverviewResponse,
  PolymarketItem,
  Recommendation,
} from './types';

type TabId = 'overview' | 'library' | 'replay' | 'forex' | 'counterfactuals' | 'research' | 'desk' | 'markets' | 'risk';

const pct = (v: number, digits = 2) => `${v >= 0 ? '+' : ''}${(v * 100).toFixed(digits)}%`;
const fmtUsd = (v: number) =>
  new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', maximumFractionDigits: 0 }).format(v);
const fmtClp = (v: number) =>
  new Intl.NumberFormat('es-CL', { style: 'currency', currency: 'CLP', maximumFractionDigits: 0 }).format(v);

function verdictLabel(v: string) {
  switch (v) {
    case 'promoted': return 'Promoted';
    case 'watch': return 'Watch';
    case 'rejected_overfit': return 'Rejected (Overfit)';
    case 'inferior_to_benchmark': return 'Inferior vs S&P 500';
    case 'benchmark': return 'Benchmark';
    default: return v;
  }
}

export default function App() {
  const [tab, setTab] = useState<TabId>('overview');
  const [currency, setCurrency] = useState<'USD' | 'CLP'>('USD');
  const [overview, setOverview] = useState<OverviewResponse | null>(null);
  const [experiments, setExperiments] = useState<ExperimentRecord[]>([]);
  const [recommendations, setRecommendations] = useState<Recommendation[]>([]);
  const [manualFills, setManualFills] = useState<ManualFill[]>([]);
  const [ledgerEntries, setLedgerEntries] = useState<LedgerEntry[]>([]);
  const [ledgerVerify, setLedgerVerify] = useState<LedgerVerification | null>(null);
  const [polymarket, setPolymarket] = useState<{ live: boolean; markets: PolymarketItem[]; error?: string } | null>(null);
  const [cryptoLab, setCryptoLab] = useState<CryptoLabReport | null>(null);
  const [mmSim, setMmSim] = useState<MmSimReport | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Portfolio form state
  const [capitalInput, setCapitalInput] = useState('10000');
  const [feeModelInput, setFeeModelInput] = useState('xtb_chile');

  // Manual fill form
  const [fillSym, setFillSym] = useState('SPY');
  const [fillSide, setFillSide] = useState('BUY');
  const [fillShares, setFillShares] = useState('2');
  const [fillPrice, setFillPrice] = useState('580');
  const [fillFee, setFillFee] = useState('0');
  const [fillNote, setFillNote] = useState('');

  const loadCore = useCallback(async () => {
    try {
      setError(null);
      const [ovRes, expRes, recRes, ledRes] = await Promise.all([
        fetch('/api/overview'),
        fetch('/api/experiments'),
        fetch('/api/recommendations'),
        fetch('/api/ledger'),
      ]);
      if (!ovRes.ok) throw new Error(`API HTTP ${ovRes.status}`);
      const ov: OverviewResponse = await ovRes.json();
      const ex = await expRes.json();
      const rc = await recRes.json();
      const ld = await ledRes.json();
      setOverview(ov);
      setCapitalInput(String(ov.portfolio.initial_capital_usd));
      setFeeModelInput(ov.portfolio.fee_model);
      setExperiments(ex.experiments || []);
      setRecommendations(rc.recommendations || []);
      setManualFills(rc.manual_fills || []);
      setLedgerEntries(ld.entries || []);
      setLedgerVerify(ld.verification || null);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed connecting to RoyoQuant backend');
    }
  }, []);

  const loadLabs = useCallback(async () => {
    try {
      const [pmRes, crRes, mmRes] = await Promise.all([
        fetch('/api/polymarket'),
        fetch('/api/labs/crypto-breakout'),
        fetch('/api/labs/market-making'),
      ]);
      setPolymarket(await pmRes.json());
      setCryptoLab(await crRes.json());
      setMmSim(await mmRes.json());
    } catch {
      // Non-fatal
    }
  }, []);

  useEffect(() => {
    loadCore();
  }, [loadCore]);

  useEffect(() => {
    if (tab === 'markets' && !cryptoLab) {
      loadLabs();
    }
  }, [tab, cryptoLab, loadLabs]);

  const fmtMoney = useCallback(
    (usd: number, fx?: number) => {
      if (currency === 'USD') return fmtUsd(usd);
      const rate = fx ?? overview?.dataset_meta.end_usd_clp ?? 950;
      return fmtClp(usd * rate);
    },
    [currency, overview],
  );

  const runAction = async (label: string, fn: () => Promise<void>) => {
    setBusy(label);
    try {
      await fn();
      await loadCore();
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Action failed');
    } finally {
      setBusy(null);
    }
  };

  const chartData = useMemo(() => {
    if (!overview) return [];
    const byId = new Map(overview.suite.backtests.map((b) => [b.strategy_id, b]));
    const cover = byId.get('cover_universal');
    const regime = byId.get('regime_adaptive');
    const orig = byId.get('buy_and_hold');
    const mom = byId.get('momentum_trend');
    const base = cover ?? orig;
    if (!base) return [];
    const step = Math.max(1, Math.floor(base.equity_curve.length / 180));
    return base.equity_curve
      .filter((_, idx) => idx % step === 0 || idx === base.equity_curve.length - 1)
      .map((pt, i) => {
        const origIdx = Math.min(i * step, base.equity_curve.length - 1);
        const fx = currency === 'CLP' ? (pt.equity_clp / Math.max(pt.equity_usd, 1)) : 1;
        return {
          date: pt.date,
          sp500: Math.round((pt.benchmark_equity_usd || 0) * fx),
          cover: Math.round((cover?.equity_curve[origIdx]?.equity_usd || 0) * fx),
          regime: Math.round((regime?.equity_curve[origIdx]?.equity_usd || 0) * fx),
          original: Math.round((orig?.equity_curve[origIdx]?.equity_usd || 0) * fx),
          momentum: Math.round((mom?.equity_curve[origIdx]?.equity_usd || 0) * fx),
          drawdown: Number(((regime?.equity_curve[origIdx]?.drawdown || 0) * 100).toFixed(2)),
        };
      });
  }, [overview, currency]);

  const coverBt = overview?.suite.backtests.find((b) => b.strategy_id === 'cover_universal');
  const regimeBt = overview?.suite.backtests.find((b) => b.strategy_id === 'regime_adaptive');
  const spRow = overview?.suite.rows.find((r) => r.id === 'sp500_benchmark');

  const navItems: { id: TabId; label: string; icon: React.ReactNode }[] = [
    { id: 'overview', label: 'Overview', icon: <LayoutDashboard size={17} /> },
    { id: 'library', label: 'Biblioteca (55)', icon: <BookOpen size={17} /> },
    { id: 'replay', label: 'Máquina del Tiempo', icon: <Clock size={17} /> },
    { id: 'forex', label: 'Forex & Fed Lab', icon: <CandlestickChart size={17} /> },
    { id: 'counterfactuals', label: 'Counterfactuals', icon: <Scale size={17} /> },
    { id: 'research', label: 'Research Lab', icon: <FlaskConical size={17} /> },
    { id: 'desk', label: 'XTB Manual Desk', icon: <Briefcase size={17} /> },
    { id: 'markets', label: 'Markets & Labs', icon: <Globe2 size={17} /> },
    { id: 'risk', label: 'Risk & Ledger', icon: <ShieldCheck size={17} /> },
  ];

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-title">
            <span className="brand-dot" />
            <span>RoyoQuant</span>
          </div>
          <div className="brand-motto">Investigar, aprender y demostrar.</div>
        </div>
        <nav className="nav-list">
          {navItems.map((n) => (
            <button
              key={n.id}
              className={`nav-btn ${tab === n.id ? 'active' : ''}`}
              onClick={() => setTab(n.id)}
            >
              {n.icon}
              <span>{n.label}</span>
            </button>
          ))}
        </nav>
        <div className="sidebar-footer">
          <div>Mode: <strong>Simulation / Manual XTB</strong></div>
          <div>Live Trading: <strong className="pos">Disabled (Safe)</strong></div>
          <div>
            Ledger:{' '}
            <strong className={ledgerVerify?.valid ? 'pos' : 'neg'}>
              {ledgerVerify?.valid ? `Verified (${ledgerVerify.total_entries})` : 'Check failed'}
            </strong>
          </div>
          <div>API Spend: <strong>$0 / mo</strong></div>
        </div>
      </aside>

      <div className="main-area">
        <header className="topbar">
          <div>
            <div className="topbar-title">
              {overview?.portfolio.name ?? 'RoyoQuant Research Terminal'}
            </div>
            <div className="topbar-sub">
              {overview?.dataset_meta.provenance_note ?? 'Connecting to Rust quantitative engine...'}
            </div>
          </div>
          <div className="topbar-actions">
            <div className="seg">
              <button className={currency === 'USD' ? 'active' : ''} onClick={() => setCurrency('USD')}>
                USD
              </button>
              <button className={currency === 'CLP' ? 'active' : ''} onClick={() => setCurrency('CLP')}>
                CLP
              </button>
            </div>
            <button
              className="btn"
              disabled={!!busy}
              onClick={() =>
                runAction('refresh', async () => {
                  await fetch('/api/data/refresh', { method: 'POST' });
                })
              }
            >
              <RefreshCw size={14} className={busy === 'refresh' ? 'spin' : ''} />
              {busy === 'refresh' ? 'Refreshing...' : 'Refresh Market Data'}
            </button>
            <button
              className="btn btn-primary"
              disabled={!!busy}
              onClick={() =>
                runAction('research', async () => {
                  await fetch('/api/research/run', { method: 'POST' });
                })
              }
            >
              <FlaskConical size={14} />
              {busy === 'research' ? 'Running...' : 'Run Research Cycle'}
            </button>
          </div>
        </header>

        <main className="content">
          {error && (
            <div className="banner" style={{ borderLeftColor: '#b23a2f', background: '#f8e3df', color: '#8f2e25' }}>
              <XCircle size={18} color="#b23a2f" />
              <div>
                <strong>Error:</strong> {error}
              </div>
            </div>
          )}

          {!overview ? (
            <div className="card">Loading RoyoQuant quantitative state...</div>
          ) : (
            <>
              {tab === 'overview' && (
                <>
                  <div className="banner">
                    <Activity size={18} color="#0b6b55" style={{ flexShrink: 0, marginTop: 2 }} />
                    <div>
                      <strong>Honest Scientific Verdict:</strong> {overview.suite.honest_summary}
                    </div>
                  </div>

                  <div className="kpi-grid">
                    <div className="card">
                      <div className="kpi-label">Cover Universal Equity</div>
                      <div className="kpi-value tabular">
                        {fmtMoney(coverBt?.metrics.final_equity_usd ?? overview.portfolio.initial_capital_usd)}
                      </div>
                      <div className="kpi-meta tabular">
                        <span className={(coverBt?.metrics.total_return ?? 0) >= 0 ? 'pos' : 'neg'}>
                          {pct(coverBt?.metrics.total_return ?? 0)} USD
                        </span>
                        {' · '}
                        CLP: {pct(coverBt?.metrics.total_return_clp ?? 0)} (FX {pct(coverBt?.metrics.fx_return_clp ?? 0)})
                      </div>
                    </div>

                    <div className="card">
                      <div className="kpi-label">S&P 500 TR Benchmark</div>
                      <div className="kpi-value tabular">
                        {fmtMoney(spRow?.final_equity_usd ?? overview.portfolio.initial_capital_usd)}
                      </div>
                      <div className="kpi-meta tabular">
                        {pct(spRow?.total_return ?? 0)} · Sharpe {(spRow?.sharpe ?? 0).toFixed(2)} · MDD {pct(spRow?.max_drawdown ?? 0)}
                      </div>
                    </div>

                    <div className="card">
                      <div className="kpi-label">Adaptive Ensemble OOS Sharpe</div>
                      <div className="kpi-value tabular">{(regimeBt?.oos_sharpe ?? 0).toFixed(2)}</div>
                      <div className="kpi-meta tabular">
                        DSR: {((regimeBt?.metrics.deflated_sharpe_ratio ?? 0) * 100).toFixed(1)}% · Max DD {pct(regimeBt?.metrics.max_drawdown ?? 0)}
                      </div>
                    </div>

                    <div className="card">
                      <div className="kpi-label">Overfitting Risk (CSCV PBO)</div>
                      <div className={`kpi-value tabular ${overview.suite.pbo_across_strategies > 0.5 ? 'neg' : 'pos'}`}>
                        {(overview.suite.pbo_across_strategies * 100).toFixed(1)}%
                      </div>
                      <div className="kpi-meta tabular">
                        {overview.suite.num_trials} strategy trials · {overview.experiments_count} logged runs
                      </div>
                    </div>
                  </div>

                  <div className="grid-2">
                    <div className="card">
                      <div className="card-header">
                        <div>
                          <h3 className="card-title">Parallel Equity Curves ({currency})</h3>
                          <div className="card-sub">
                            {overview.dataset_meta.start_date} → {overview.dataset_meta.end_date} ({overview.dataset_meta.num_days} trading days)
                          </div>
                        </div>
                      </div>
                      <ResponsiveContainer width="100%" height={300}>
                        <LineChart data={chartData}>
                          <CartesianGrid stroke="rgba(22,35,30,0.07)" strokeDasharray="3 3" />
                          <XAxis dataKey="date" stroke="#5d6c65" fontSize={11} minTickGap={30} />
                          <YAxis stroke="#5d6c65" fontSize={11} domain={['auto', 'auto']} />
                          <Tooltip
                            contentStyle={{ background: '#16231e', border: 'none', borderRadius: 10, color: '#f7f4ec' }}
                            labelStyle={{ color: '#e6bb6c' }}
                          />
                          <Legend />
                          <Line type="monotone" dataKey="sp500" name="S&P 500 TR" stroke="#c99a3f" strokeWidth={2.2} dot={false} strokeDasharray="4 4" />
                          <Line type="monotone" dataKey="cover" name="Cover Universal" stroke="#0b6b55" strokeWidth={2.2} dot={false} />
                          <Line type="monotone" dataKey="regime" name="Adaptive Ensemble" stroke="#5661a8" strokeWidth={2.0} dot={false} />
                          <Line type="monotone" dataKey="original" name="Original Buy&Hold" stroke="#8fb8aa" strokeWidth={1.7} dot={false} />
                        </LineChart>
                      </ResponsiveContainer>
                    </div>

                    <div className="card">
                      <div className="card-header">
                        <div>
                          <h3 className="card-title">Adaptive Ensemble Drawdown (%)</h3>
                          <div className="card-sub">Underwater risk profile</div>
                        </div>
                      </div>
                      <ResponsiveContainer width="100%" height={300}>
                        <AreaChart data={chartData}>
                          <CartesianGrid stroke="rgba(22,35,30,0.07)" strokeDasharray="3 3" />
                          <XAxis dataKey="date" stroke="#5d6c65" fontSize={11} minTickGap={30} />
                          <YAxis stroke="#5d6c65" fontSize={11} />
                          <Tooltip
                            contentStyle={{ background: '#16231e', border: 'none', borderRadius: 10, color: '#f7f4ec' }}
                            labelStyle={{ color: '#e6bb6c' }}
                          />
                          <Area type="monotone" dataKey="drawdown" name="Drawdown %" stroke="#b23a2f" fill="rgba(178,58,47,0.16)" />
                        </AreaChart>
                      </ResponsiveContainer>
                    </div>
                  </div>

                  <div className="card">
                    <div className="card-header">
                      <div>
                        <h3 className="card-title">Universe Latest Prices (FX: 1 USD = {overview.dataset_meta.end_usd_clp.toFixed(1)} CLP)</h3>
                      </div>
                    </div>
                    <div className="pill-list">
                      {overview.latest_prices.map((lp) => (
                        <div className="ticker-pill tabular" key={lp.symbol}>
                          <strong>{lp.symbol}</strong>
                          <span>${lp.price_usd.toLocaleString(undefined, { maximumFractionDigits: 2 })}</span>
                          <span className={lp.daily_change >= 0 ? 'pos' : 'neg'}>{pct(lp.daily_change)}</span>
                        </div>
                      ))}
                    </div>
                  </div>
                </>
              )}

              {tab === 'counterfactuals' && (
                <>
                  <div className="card">
                    <div className="card-header">
                      <div>
                        <h3 className="card-title">Configure Virtual Portfolio</h3>
                        <div className="card-sub">Re-evaluates every counterfactual on identical capital, dates, and fee model</div>
                      </div>
                    </div>
                    <div className="form-row">
                      <div className="field">
                        <label>Initial Capital (USD)</label>
                        <input
                          type="number"
                          min={100}
                          value={capitalInput}
                          onChange={(e) => setCapitalInput(e.target.value)}
                        />
                      </div>
                      <div className="field">
                        <label>Fee Model (ACA Pluggable)</label>
                        <select value={feeModelInput} onChange={(e) => setFeeModelInput(e.target.value)}>
                          <option value="xtb_chile">XTB Chile (0% ≤€100k/mo + 0.5% FX)</option>
                          <option value="zero_fee">Zero-Fee Theoretical</option>
                          <option value="crypto_perp">Crypto Perps (4.5 bps + 5 bps slip)</option>
                        </select>
                      </div>
                      <button
                        className="btn btn-primary"
                        disabled={!!busy}
                        onClick={() =>
                          runAction('portfolio', async () => {
                            await fetch('/api/portfolio', {
                              method: 'POST',
                              headers: { 'Content-Type': 'application/json' },
                              body: JSON.stringify({
                                initial_capital_usd: Number(capitalInput) || 10000,
                                fee_model: feeModelInput,
                              }),
                            });
                          })
                        }
                      >
                        Apply & Recompute Suite
                      </button>
                    </div>
                  </div>

                  <div className="card">
                    <div className="card-header">
                      <div>
                        <h3 className="card-title">Parallel Counterfactual Portfolio Comparison</h3>
                        <div className="card-sub">
                          Initial Capital: {fmtMoney(overview.suite.initial_capital_usd)} · Same period & FX rate
                        </div>
                      </div>
                    </div>
                    <div className="table-wrap">
                      <table>
                        <thead>
                          <tr>
                            <th>Portfolio / Strategy</th>
                            <th>Family</th>
                            <th>Final Equity ({currency})</th>
                            <th>Total Return</th>
                            <th>CAGR</th>
                            <th>Sharpe</th>
                            <th>Max DD</th>
                            <th>Fees</th>
                            <th>Δ vs S&P 500</th>
                            <th>Verdict</th>
                          </tr>
                        </thead>
                        <tbody className="tabular">
                          {overview.suite.rows.map((r) => (
                            <tr key={r.id}>
                              <td>
                                <strong>{r.label}</strong>
                                <div className="muted" style={{ fontSize: '0.73rem' }}>{r.purpose}</div>
                              </td>
                              <td>{r.family}</td>
                              <td>{fmtMoney(r.final_equity_usd)}</td>
                              <td className={r.total_return >= 0 ? 'pos' : 'neg'}>{pct(r.total_return)}</td>
                              <td className={r.cagr >= 0 ? 'pos' : 'neg'}>{pct(r.cagr)}</td>
                              <td>{r.sharpe.toFixed(2)}</td>
                              <td className="neg">{pct(r.max_drawdown)}</td>
                              <td>{fmtUsd(r.total_fees_usd)}</td>
                              <td className={r.delta_vs_sp500_usd >= 0 ? 'pos' : 'neg'}>
                                {r.delta_vs_sp500_usd >= 0 ? '+' : ''}{fmtMoney(r.delta_vs_sp500_usd)}
                              </td>
                              <td>
                                <span className={`badge badge-${r.verdict}`}>{verdictLabel(r.verdict)}</span>
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </div>
                </>
              )}

              {tab === 'research' && (
                <div className="card">
                  <div className="card-header">
                    <div>
                      <h3 className="card-title">Autonomous Scientific Experiment Log</h3>
                      <div className="card-sub">
                        Records ALL hypotheses—promoted, watchlisted, rejected, and inferior to S&P 500—to prevent survivorship bias.
                      </div>
                    </div>
                    <span className="badge badge-benchmark">
                      CSCV PBO: {(overview.suite.pbo_across_strategies * 100).toFixed(1)}%
                    </span>
                  </div>
                  <div className="table-wrap">
                    <table>
                      <thead>
                        <tr>
                          <th>Strategy</th>
                          <th>IS Sharpe</th>
                          <th>OOS Sharpe</th>
                          <th>DSR</th>
                          <th>PBO</th>
                          <th>Excess vs S&P</th>
                          <th>Verdict</th>
                          <th>Conclusion</th>
                        </tr>
                      </thead>
                      <tbody className="tabular">
                        {experiments.slice().reverse().map((ex) => (
                          <tr key={ex.id}>
                            <td><strong>{ex.strategy_id}</strong></td>
                            <td>{ex.is_sharpe.toFixed(2)}</td>
                            <td>{ex.oos_sharpe.toFixed(2)}</td>
                            <td>{(ex.dsr * 100).toFixed(1)}%</td>
                            <td>{(ex.pbo * 100).toFixed(1)}%</td>
                            <td className={ex.excess_return_vs_bench >= 0 ? 'pos' : 'neg'}>
                              {pct(ex.excess_return_vs_bench)}
                            </td>
                            <td>
                              <span className={`badge badge-${ex.verdict}`}>{verdictLabel(ex.verdict)}</span>
                            </td>
                            <td style={{ maxWidth: 340, fontSize: '0.76rem' }}>{ex.conclusion}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>
              )}

              {tab === 'desk' && (
                <>
                  <div className="kpi-grid">
                    {recommendations.map((rec) => (
                      <div className="card" key={rec.id} style={{ gridColumn: 'span 1' }}>
                        <div className="card-header">
                          <div>
                            <h3 className="card-title">{rec.strategy_name}</h3>
                            <div className="card-sub">Est. XTB Fee: {fmtUsd(rec.total_estimated_fee_usd)} · Turnover {pct(rec.expected_turnover, 1)}</div>
                          </div>
                          <span
                            className={`badge ${
                              rec.status === 'accepted'
                                ? 'badge-promoted'
                                : rec.status === 'rejected'
                                ? 'badge-inferior_to_benchmark'
                                : 'badge-watch'
                            }`}
                          >
                            {rec.status}
                          </span>
                        </div>
                        <p style={{ fontSize: '0.8rem', margin: '0 0 8px' }}>{rec.rationale}</p>
                        <p className="muted" style={{ fontSize: '0.74rem', margin: '0 0 10px' }}>{rec.uncertainty_note}</p>
                        <div style={{ marginBottom: 10 }}>
                          {rec.legs.slice(0, 5).map((leg) => (
                            <div
                              key={leg.symbol}
                              className="tabular"
                              style={{ display: 'flex', justifyContent: 'space-between', fontSize: '0.78rem', padding: '3px 0' }}
                            >
                              <span>
                                <strong className={leg.action === 'BUY' ? 'pos' : 'neg'}>{leg.action}</strong> {leg.symbol}
                              </span>
                              <span>
                                {(leg.current_weight * 100).toFixed(1)}% → {(leg.target_weight * 100).toFixed(1)}% ({fmtUsd(Math.abs(leg.delta_usd))})
                              </span>
                            </div>
                          ))}
                        </div>
                        <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
                          {rec.risk_approved ? (
                            <span className="pos" style={{ fontSize: '0.73rem', display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                              <CheckCircle2 size={14} /> Risk Firewall Approved
                            </span>
                          ) : (
                            <span className="neg" style={{ fontSize: '0.73rem' }}>
                              Firewall Warnings: {rec.risk_notes.join(' | ')}
                            </span>
                          )}
                        </div>
                        {rec.status === 'pending' && (
                          <div style={{ display: 'flex', gap: 8, marginTop: 12 }}>
                            <button
                              className="btn btn-emerald"
                              disabled={!!busy}
                              onClick={() =>
                                runAction('decide', async () => {
                                  await fetch(`/api/recommendations/${rec.id}/decide`, {
                                    method: 'POST',
                                    headers: { 'Content-Type': 'application/json' },
                                    body: JSON.stringify({ status: 'accepted' }),
                                  });
                                })
                              }
                            >
                              Accept Proposal
                            </button>
                            <button
                              className="btn btn-rose"
                              disabled={!!busy}
                              onClick={() =>
                                runAction('decide', async () => {
                                  await fetch(`/api/recommendations/${rec.id}/decide`, {
                                    method: 'POST',
                                    headers: { 'Content-Type': 'application/json' },
                                    body: JSON.stringify({ status: 'rejected' }),
                                  });
                                })
                              }
                            >
                              Reject (Keep Tracking)
                            </button>
                          </div>
                        )}
                      </div>
                    ))}
                  </div>

                  <div className="card">
                    <div className="card-header">
                      <div>
                        <h3 className="card-title">Reconcile Manual XTB Fill</h3>
                        <div className="card-sub">Log trades you manually executed on XTB Chile</div>
                      </div>
                    </div>
                    <div className="form-row">
                      <div className="field">
                        <label>Symbol</label>
                        <input value={fillSym} onChange={(e) => setFillSym(e.target.value)} style={{ width: 95 }} />
                      </div>
                      <div className="field">
                        <label>Side</label>
                        <select value={fillSide} onChange={(e) => setFillSide(e.target.value)}>
                          <option value="BUY">BUY</option>
                          <option value="SELL">SELL</option>
                        </select>
                      </div>
                      <div className="field">
                        <label>Shares</label>
                        <input type="number" value={fillShares} onChange={(e) => setFillShares(e.target.value)} style={{ width: 90 }} />
                      </div>
                      <div className="field">
                        <label>Price (USD)</label>
                        <input type="number" value={fillPrice} onChange={(e) => setFillPrice(e.target.value)} style={{ width: 100 }} />
                      </div>
                      <div className="field">
                        <label>Fee (USD)</label>
                        <input type="number" value={fillFee} onChange={(e) => setFillFee(e.target.value)} style={{ width: 85 }} />
                      </div>
                      <div className="field" style={{ flex: 1 }}>
                        <label>Note</label>
                        <input value={fillNote} onChange={(e) => setFillNote(e.target.value)} placeholder="Optional rationale" />
                      </div>
                      <button
                        className="btn btn-primary"
                        disabled={!!busy}
                        onClick={() =>
                          runAction('fill', async () => {
                            await fetch('/api/manual-fills', {
                              method: 'POST',
                              headers: { 'Content-Type': 'application/json' },
                              body: JSON.stringify({
                                broker: 'XTB Chile',
                                symbol: fillSym,
                                side: fillSide,
                                shares: Number(fillShares),
                                price_usd: Number(fillPrice),
                                fee_usd: Number(fillFee),
                                note: fillNote,
                              }),
                            });
                            setFillNote('');
                          })
                        }
                      >
                        Record Fill
                      </button>
                    </div>
                    {manualFills.length > 0 && (
                      <div className="table-wrap" style={{ marginTop: 14 }}>
                        <table>
                          <thead>
                            <tr><th>Date</th><th>Broker</th><th>Side</th><th>Symbol</th><th>Shares</th><th>Price</th><th>Fee</th><th>Note</th></tr>
                          </thead>
                          <tbody className="tabular">
                            {manualFills.map((f) => (
                              <tr key={f.id}>
                                <td>{f.executed_at.slice(0, 10)}</td>
                                <td>{f.broker}</td>
                                <td className={f.side === 'BUY' ? 'pos' : 'neg'}>{f.side}</td>
                                <td><strong>{f.symbol}</strong></td>
                                <td>{f.shares}</td>
                                <td>${f.price_usd.toFixed(2)}</td>
                                <td>${f.fee_usd.toFixed(2)}</td>
                                <td className="muted">{f.note}</td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    )}
                  </div>
                </>
              )}

              {tab === 'markets' && (
                <>
                  <div className="card">
                    <div className="card-header">
                      <div>
                        <h3 className="card-title">Polymarket Collective Intelligence (Read-Only)</h3>
                        <div className="card-sub">Live implied probabilities from Gamma API — zero wallet or order signing</div>
                      </div>
                      <button className="btn" onClick={loadLabs}>Reload</button>
                    </div>
                    {!polymarket ? (
                      <div className="muted">Loading Polymarket markets...</div>
                    ) : polymarket.markets.length === 0 ? (
                      <div className="muted">Polymarket unavailable: {polymarket.error ?? 'offline'}</div>
                    ) : (
                      <div className="table-wrap">
                        <table>
                          <thead>
                            <tr><th>Question</th><th>Yes Probability</th><th>Volume</th><th>Liquidity</th></tr>
                          </thead>
                          <tbody className="tabular">
                            {polymarket.markets.slice(0, 10).map((m) => (
                              <tr key={m.id}>
                                <td>
                                  <a href={m.url} target="_blank" rel="noreferrer" style={{ color: '#93c5fd', textDecoration: 'none' }}>
                                    {m.question}
                                  </a>
                                </td>
                                <td>{m.yes_probability != null ? `${(m.yes_probability * 100).toFixed(1)}%` : '—'}</td>
                                <td>{fmtUsd(m.volume_usd)}</td>
                                <td>{fmtUsd(m.liquidity_usd)}</td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    )}
                  </div>

                  <div className="grid-2">
                    <div className="card">
                      <div className="card-header">
                        <div>
                          <h3 className="card-title">Crypto 15m Breakout Stress-Test Lab</h3>
                          <div className="card-sub">SOL / SUI / HYPE · Vol ≥2.5× · SL 1.5% / TP 2.5% · Simulation only</div>
                        </div>
                      </div>
                      {cryptoLab && (
                        <>
                          <p className="muted" style={{ fontSize: '0.76rem', marginTop: 0 }}>{cryptoLab.scientific_note}</p>
                          <div className="table-wrap">
                            <table>
                              <thead>
                                <tr><th>Lev</th><th>Win%</th><th>PF</th><th>Final Equity</th><th>Return</th><th>Max DD</th><th>Status</th></tr>
                              </thead>
                              <tbody className="tabular">
                                {cryptoLab.scenarios.map((s) => (
                                  <tr key={s.leverage}>
                                    <td><strong>{s.leverage}x</strong></td>
                                    <td>{(s.win_rate * 100).toFixed(1)}%</td>
                                    <td>{s.profit_factor.toFixed(2)}</td>
                                    <td>{fmtUsd(s.final_equity_usd)}</td>
                                    <td className={s.total_return >= 0 ? 'pos' : 'neg'}>{pct(s.total_return)}</td>
                                    <td className="neg">{pct(s.max_drawdown)}</td>
                                    <td>
                                      <span className={`badge ${s.liquidated ? 'badge-inferior_to_benchmark' : 'badge-watch'}`}>
                                        {s.liquidated ? 'LIQUIDATED' : 'SURVIVED'}
                                      </span>
                                    </td>
                                  </tr>
                                ))}
                              </tbody>
                            </table>
                          </div>
                        </>
                      )}
                    </div>

                    <div className="card">
                      <div className="card-header">
                        <div>
                          <h3 className="card-title">Avellaneda-Stoikov Market Making Sim</h3>
                          <div className="card-sub">
                            {mmSim
                              ? `PnL: ${fmtUsd(mmSim.final_pnl_usd)} · Fills: ${mmSim.fills_bid}B / ${mmSim.fills_ask}A · Max |q|: ${mmSim.max_abs_inventory}`
                              : 'Loading...'}
                          </div>
                        </div>
                      </div>
                      {mmSim && (
                        <ResponsiveContainer width="100%" height={240}>
                          <LineChart data={mmSim.points}>
                            <CartesianGrid stroke="rgba(22,35,30,0.07)" strokeDasharray="3 3" />
                            <XAxis dataKey="step" stroke="#5d6c65" fontSize={11} />
                            <YAxis stroke="#5d6c65" fontSize={11} domain={['auto', 'auto']} />
                            <Tooltip contentStyle={{ background: '#16231e', border: 'none', borderRadius: 10, color: '#f7f4ec' }} labelStyle={{ color: '#e6bb6c' }} />
                            <Line type="monotone" dataKey="mid_price" name="Mid Price" stroke="#8fb8aa" strokeWidth={2} dot={false} />
                            <Line type="monotone" dataKey="reservation_price" name="Reservation Price" stroke="#0b6b55" strokeWidth={2} dot={false} />
                          </LineChart>
                        </ResponsiveContainer>
                      )}
                    </div>
                  </div>
                </>
              )}

              {tab === 'risk' && (
                <>
                  <div className="card">
                    <div className="card-header">
                      <div>
                        <h3 className="card-title">Independent Risk Firewall</h3>
                        <div className="card-sub">Hard deterministic limits enforced outside LLM / research agents</div>
                      </div>
                      <button
                        className={`btn ${overview.risk_limits.kill_switch_active ? 'btn-emerald' : 'btn-rose'}`}
                        disabled={!!busy}
                        onClick={() =>
                          runAction('killswitch', async () => {
                            await fetch('/api/risk-limits', {
                              method: 'POST',
                              headers: { 'Content-Type': 'application/json' },
                              body: JSON.stringify({
                                ...overview.risk_limits,
                                kill_switch_active: !overview.risk_limits.kill_switch_active,
                              }),
                            });
                          })
                        }
                      >
                        {overview.risk_limits.kill_switch_active ? 'Release Kill Switch' : 'Activate Kill Switch'}
                      </button>
                    </div>
                    <div className="kpi-grid tabular">
                      <div>
                        <div className="kpi-label">Max Single Position</div>
                        <div className="kpi-value">{(overview.risk_limits.max_single_position_weight * 100).toFixed(0)}%</div>
                      </div>
                      <div>
                        <div className="kpi-label">Drawdown Circuit Breaker</div>
                        <div className="kpi-value neg">{(overview.risk_limits.max_drawdown_breaker * 100).toFixed(0)}%</div>
                      </div>
                      <div>
                        <div className="kpi-label">Max Leverage</div>
                        <div className="kpi-value">{overview.risk_limits.max_leverage.toFixed(1)}x</div>
                      </div>
                      <div>
                        <div className="kpi-label">Live Trading Authority</div>
                        <div className="kpi-value pos">LOCKED OFF</div>
                      </div>
                    </div>
                  </div>

                  <div className="card">
                    <div className="card-header">
                      <div>
                        <h3 className="card-title">SHA-256 Hash-Chained Audit Ledger</h3>
                        <div className="card-sub">{ledgerVerify?.message}</div>
                      </div>
                      <span className={`badge ${ledgerVerify?.valid ? 'badge-promoted' : 'badge-inferior_to_benchmark'}`}>
                        {ledgerVerify?.valid ? 'CHAIN INTACT' : 'TAMPER DETECTED'}
                      </span>
                    </div>
                    <div className="table-wrap">
                      <table>
                        <thead>
                          <tr><th>#</th><th>Timestamp</th><th>Event</th><th>Summary</th><th>SHA-256 Hash</th></tr>
                        </thead>
                        <tbody className="tabular">
                          {ledgerEntries.map((e) => (
                            <tr key={e.index}>
                              <td>{e.index}</td>
                              <td style={{ whiteSpace: 'nowrap' }}>{e.timestamp.slice(0, 19).replace('T', ' ')}</td>
                              <td><span className="badge badge-benchmark">{e.event_type}</span></td>
                              <td>{e.summary}</td>
                              <td className="muted" style={{ fontFamily: 'monospace', fontSize: '0.73rem' }}>
                                {e.hash.slice(0, 16)}…
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </div>
                </>
              )}

              {tab === 'library' && <LibraryTab currency={currency} />}

              {tab === 'replay' && <ReplayTab currency={currency} />}

              {tab === 'forex' && <ForexLabTab />}
            </>
          )}
        </main>
      </div>
    </div>
  );
}
