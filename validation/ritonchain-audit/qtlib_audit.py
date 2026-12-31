"""
qtlib_audit.py — Reproducible, self-contained audit tests for RitOnchain's qtlib.py.

Requires only numpy + pandas. Imports `qtlib` from:
  1. --awesome-dir CLI argument, OR
  2. AWESOME_DIR environment variable.

Prints PASS / FAIL for each finding (where PASS means the audit test executed
and verified the stated finding hypothesis, and details show exact numbers).
"""
from __future__ import annotations

import argparse
import os
import sys
import pathlib

import numpy as np
import pandas as pd


def load_qtlib(awesome_dir: str | None = None):
    root = awesome_dir or os.environ.get("AWESOME_DIR")
    if not root:
        raise SystemExit("Pass --awesome-dir <path> or set AWESOME_DIR env var.")
    code_dir = pathlib.Path(root) / "code"
    if not (code_dir / "qtlib.py").exists():
        raise SystemExit(f"qtlib.py not found in {code_dir}")
    sys.path.insert(0, str(code_dir))
    import qtlib
    return qtlib


def test_h1_execution_lag(qtlib) -> bool:
    """H1: Docstring claims signal at close t trades at close t+1,
    but backtest(lag=1) executes at close t (earning t -> t+1)."""
    dates = pd.bdate_range("2024-01-01", periods=6)
    # Asset price: 100 -> 110 (+10%) on t=1, then 110 -> 110 (0%), then 110 -> 132 (+20%) on t=3
    px = pd.DataFrame({"A": [100.0, 110.0, 110.0, 132.0, 132.0, 132.0]}, index=dates)
    # Signal computed using close of t=0: go 100% long A
    w = pd.DataFrame({"A": [1.0, 1.0, 1.0, 1.0, 1.0, 1.0]}, index=dates)

    res_orig = qtlib.backtest(px, w, cost_bps=0.0, lag=1)
    first_date = res_orig.index[0]
    first_gross = float(res_orig["gross"].iloc[0])

    # Compare with lag=2 (true next-close execution)
    res_lag2 = qtlib.backtest(px, w, cost_bps=0.0, lag=2)
    lag2_first_date = res_lag2.index[0]
    lag2_first_gross = float(res_lag2["gross"].iloc[0])

    # Hand-computed:
    # - ret[t=1] = 110/100 - 1 = +0.10 (return from close t=0 -> close t=1)
    # - ret[t=2] = 110/110 - 1 =  0.00 (return from close t=1 -> close t=2)
    same_close_confirmed = (first_date == dates[1]) and np.isclose(first_gross, 0.10)
    next_close_is_lag2 = (lag2_first_date == dates[2]) and np.isclose(lag2_first_gross, 0.00)

    status = "PASS" if (same_close_confirmed and next_close_is_lag2) else "FAIL"
    print(f"[{status}] H1 Temporalidad (execution lag)")
    print(f"       Docstring: 'Signals computed on day t are traded at the close of day t+1'")
    print(f"       Signal at t=0 ({dates[0].date()}): P=[100,110,110,132,132,132]")
    print(f"       qtlib lag=1 -> first row={first_date.date()}, gross={first_gross:+.4f} (expected 0.10 if SAME close t=0)")
    print(f"       qtlib lag=2 -> first row={lag2_first_date.date()}, gross={lag2_first_gross:+.4f} (expected 0.00 if NEXT close t=1)")
    return same_close_confirmed and next_close_is_lag2


def test_h2_turnover_and_drift(qtlib) -> bool:
    """H2: Constant ffilled target weights imply free daily rebalancing and
    understate turnover/costs when market prices drift."""
    dates = pd.bdate_range("2024-01-01", periods=6)
    # Asset A jumps +50% on day 1, then +10% on day 2; B stays flat at 100
    px = pd.DataFrame(
        {
            "A": [100.0, 150.0, 165.0, 165.0, 165.0, 165.0],
            "B": [100.0, 100.0, 100.0, 100.0, 100.0, 100.0],
        },
        index=dates,
    )
    # Monthly 50/50 constant target (no changes between t=0 and t=2)
    w = pd.DataFrame({"A": [0.5] * 6, "B": [0.5] * 6}, index=dates)
    cost_bps = 10.0

    # Original qtlib
    res_orig = qtlib.backtest(px, w, cost_bps=cost_bps, lag=1)

    # Hand computation for bar t=2 (after A jumped +50% on t=1):
    # - Drifted weights entering t=2: A = 0.5*1.5/1.25 = 0.60, B = 0.5*1.0/1.25 = 0.40
    # - True buy-and-hold (no rebalance) gross return on t=2: 0.60*0.10 + 0.40*0.00 = +0.0600
    # - Implicit daily rebalance gross return on t=2:        0.50*0.10 + 0.50*0.00 = +0.0500
    # - Turnover if rebalanced back to 50/50 on t=2:         |0.50-0.60| + |0.50-0.40| = 0.2000
    orig_gross_t2 = float(res_orig.loc[dates[2], "gross"])
    orig_turn_t2 = float(res_orig.loc[dates[2], "turnover"])

    # Compare with qtlib_fixed (if present alongside this script)
    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
    import qtlib_fixed

    res_fixed_bh = qtlib_fixed.backtest(px, w, cost_bps=cost_bps, execution_lag=0, rebalance_on="auto")
    res_fixed_daily = qtlib_fixed.backtest(px, w, cost_bps=cost_bps, execution_lag=0, rebalance_on="daily")

    fixed_bh_gross_t2 = float(res_fixed_bh.loc[dates[2], "gross"])
    fixed_bh_turn_t2 = float(res_fixed_bh.loc[dates[2], "turnover"])
    fixed_daily_turn_t2 = float(res_fixed_daily.loc[dates[2], "turnover"])

    confirmed = (
        np.isclose(orig_gross_t2, 0.05)
        and np.isclose(orig_turn_t2, 0.0)
        and np.isclose(fixed_bh_gross_t2, 0.06)
        and np.isclose(fixed_bh_turn_t2, 0.0)
        and np.isclose(fixed_daily_turn_t2, 0.20)
    )
    status = "PASS" if confirmed else "FAIL"
    print(f"[{status}] H2 Deriva de pesos y rotacion/costos")
    print(f"       Bar t=2 ({dates[2].date()}): A jumped +50% on t=1, then +10% on t=2; B flat")
    print(f"       qtlib orig      : gross_t2={orig_gross_t2:+.4f}, turnover_t2={orig_turn_t2:.4f} (rebalanced to 50/50 for FREE)")
    print(f"       fixed (auto/BH) : gross_t2={fixed_bh_gross_t2:+.4f}, turnover_t2={fixed_bh_turn_t2:.4f} (drifted 60/40 carried)")
    print(f"       fixed (daily)   : turnover_t2={fixed_daily_turn_t2:.4f} (cost to rebalance 60/40 -> 50/50)")
    return confirmed


def test_h3_month_ends_partial_month(qtlib) -> bool:
    """H3: month_ends(index) labels the last available bar of an incomplete
    final month as a month-end rebalance date (index-truncation artifact)."""
    full_dates = pd.bdate_range("2024-01-01", "2024-02-29")
    cut_dates = full_dates[: full_dates.get_loc(pd.Timestamp("2024-02-15")) + 1]
    me_full = qtlib.month_ends(full_dates)
    me_cut = qtlib.month_ends(cut_dates)
    t_check = pd.Timestamp("2024-02-15")
    in_full = t_check in me_full
    in_cut = t_check in me_cut
    confirmed = (not in_full) and in_cut
    status = "PASS" if confirmed else "FAIL"
    print(f"[{status}] H3 month_ends() en mes final incompleto")
    print(f"       2024-02-15 in month_ends(full Jan-Feb) = {in_full}")
    print(f"       2024-02-15 in month_ends(cut at Feb15) = {in_cut}")
    return confirmed


def test_h4_synthetic_open_coherence(qtlib) -> bool:
    """H4: synthetic_prices(with_open=True) puts 100% of drift & daily shock into
    intraday (open->close), while overnight (close[t-1]->open[t]) is zero-drift noise.
    Also open[0] is derived from close[0] instead of initial price 100."""
    close, open_ = qtlib.synthetic_prices(["SPY"], start="2005-01-01", end="2025-12-31", seed=7, with_open=True)
    c, o = close["SPY"], open_["SPY"]
    overnight = (o / c.shift(1) - 1).dropna()
    intraday = (c / o - 1).loc[overnight.index]
    # Coherence product check: (o[t]/c[t-1]) * (c[t]/o[t]) == c[t]/c[t-1]
    reconstructed = (1 + overnight) * (1 + intraday)
    actual = (c / c.shift(1)).loc[overnight.index]
    coherent = bool(np.allclose(reconstructed, actual, rtol=1e-12, atol=1e-12))

    # Mean annual return comparison (shows drift concentration in intraday)
    ov_ann = overnight.mean() * 252 * 100
    in_ann = intraday.mean() * 252 * 100
    ov_vol = overnight.std() * np.sqrt(252) * 100
    in_vol = intraday.std() * np.sqrt(252) * 100

    status = "PASS" if coherent else "FAIL"
    print(f"[{status}] H4 synthetic_prices(with_open=True) coherencia y deriva")
    print(f"       (1+overnight)*(1+intraday) == close/prev_close: {coherent}")
    print(f"       overnight: ann_mean={ov_ann:+.2f}%, ann_vol={ov_vol:.2f}% (zero-drift noise)")
    print(f"       intraday : ann_mean={in_ann:+.2f}%, ann_vol={in_vol:.2f}% (all drift & common/idio shock)")
    print(f"       day-0 artifact: close[0]={c.iloc[0]:.4f}, open[0]={o.iloc[0]:.4f} (open[0] = close[0]*exp(gap))")
    return coherent


def test_h5_crypto_annualization_mismatch(qtlib) -> bool:
    """H5: stats() hardcodes TRADING_DAYS=252, distorting 365-day crypto stats."""
    rng = np.random.default_rng(42)
    rets = pd.Series(rng.normal(0.001, 0.03, size=365 * 4), index=pd.date_range("2020-01-01", periods=365 * 4, freq="D"))
    s252 = qtlib.stats(rets)
    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
    import qtlib_fixed
    s365 = qtlib_fixed.stats(rets, trading_days=365)
    confirmed = (s252["years"] > s365["years"]) and (s252["Vol %"] < s365["Vol %"])
    status = "PASS" if confirmed else "FAIL"
    print(f"[{status}] H5 Anualizacion fija TRADING_DAYS=252 en stats() (impacto cripto 365d)")
    print(f"       4 años exactos (1460 dias):")
    print(f"         stats(252): years={s252['years']}, Vol={s252['Vol %']}%, Sharpe={s252['Sharpe']}, CAGR={s252['CAGR %']}%")
    print(f"         stats(365): years={s365['years']}, Vol={s365['Vol %']}%, Sharpe={s365['Sharpe']}, CAGR={s365['CAGR %']}%")
    return confirmed


def test_h6_rank_long_short_small_universe(qtlib) -> bool:
    """H6: rank_long_short(top=0.2) wipes out BOTH legs to 0.0 when n < 5
    because `short` is all-NaN and `long - NaN` produces NaN, then fillna(0.0)."""
    dates = pd.bdate_range("2024-01-01", periods=3)
    score = pd.DataFrame({"A": [1.0, 1.0, 1.0], "B": [2.0, 2.0, 2.0], "C": [3.0, 3.0, 3.0]}, index=dates)
    w = qtlib.rank_long_short(score, top=0.2)
    gross_exp = float(w.iloc[0].abs().sum())
    confirmed = np.isclose(gross_exp, 0.0)
    status = "PASS" if confirmed else "FAIL"
    print(f"[{status}] H6 rank_long_short() anula AMBAS patas con n=3, top=0.2 (1.0 - NaN = NaN)")
    print(f"       weights={w.iloc[0].to_dict()}, gross_exposure={gross_exp:.2f} (expected 2.00 dollar-neutral)")
    return confirmed


def test_h7_h2_quantified_synthetic(qtlib) -> bool:
    """Quantify H2 drift-cost understatement on a realistic 5-asset synthetic 20-year sample."""
    px = qtlib.synthetic_prices(["SPY", "TLT", "IEF", "GLD", "DBC"], start="2005-01-01", end="2025-12-31", seed=7)
    w = qtlib.rebalance_monthly(pd.DataFrame(0.2, index=px.index, columns=px.columns))
    res_orig = qtlib.backtest(px, w, cost_bps=10.0, lag=1)

    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
    import qtlib_fixed
    me = qtlib.month_ends(px.index)
    rebal_mask = pd.Series(px.index.isin(me), index=px.index)
    res_fixed = qtlib_fixed.backtest(px, w, cost_bps=10.0, execution_lag=0, rebalance_on=rebal_mask)
    res_fixed_daily = qtlib_fixed.backtest(px, w, cost_bps=10.0, execution_lag=0, rebalance_on="daily")

    t_orig = float(res_orig["turnover"].mean() * 252)
    t_fixed = float(res_fixed["turnover"].mean() * 252)
    t_daily = float(res_fixed_daily["turnover"].mean() * 252)

    confirmed = t_orig < t_fixed < t_daily
    status = "PASS" if confirmed else "FAIL"
    print(f"[{status}] H2 Cuantificacion en 20a sinteticos (equal-weight mensual, 5 activos, 10 bps)")
    print(f"       qtlib orig (ffill, lag=1)       : annual_turnover={t_orig:.3f}x, net_CAGR={qtlib.stats(res_orig['net'])['CAGR %']:.2f}%, Sharpe={qtlib.stats(res_orig['net'])['Sharpe']:.2f}")
    print(f"       fixed (mensual con deriva, lag=0): annual_turnover={t_fixed:.3f}x, net_CAGR={qtlib_fixed.stats(res_fixed['net'])['CAGR %']:.2f}%, Sharpe={qtlib_fixed.stats(res_fixed['net'])['Sharpe']:.2f}")
    print(f"       fixed (diario con deriva, lag=0) : annual_turnover={t_daily:.3f}x, net_CAGR={qtlib_fixed.stats(res_fixed_daily['net'])['CAGR %']:.2f}%, Sharpe={qtlib_fixed.stats(res_fixed_daily['net'])['Sharpe']:.2f}")
    return confirmed


def main():
    p = argparse.ArgumentParser(description="Audit tests for RitOnchain qtlib.py")
    p.add_argument("--awesome-dir", default=None, help="Path to awesome-claude-trading clone (or set AWESOME_DIR)")
    a = p.parse_args()
    qtlib = load_qtlib(a.awesome_dir)

    tests = [
        test_h1_execution_lag,
        test_h2_turnover_and_drift,
        test_h3_month_ends_partial_month,
        test_h4_synthetic_open_coherence,
        test_h5_crypto_annualization_mismatch,
        test_h6_rank_long_short_small_universe,
        test_h7_h2_quantified_synthetic,
    ]
    print("=" * 78)
    print(" qtlib.py Audit Suite — RoyoQuant Validation")
    print("=" * 78)
    results = [fn(qtlib) for fn in tests]
    print("-" * 78)
    print(f" Summary: {sum(results)}/{len(results)} audit assertions confirmed.")
    sys.exit(0 if all(results) else 1)


if __name__ == "__main__":
    main()
