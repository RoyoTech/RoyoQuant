"""
scripts_audit.py — Future-permutation look-ahead test for all 13 strategies
in RitOnchain's awesome-claude-trading.

For each strategy:
  1. Generate a deterministic synthetic price series (and open_ for overnight_vs_intraday).
  2. Pick a cutoff date t_cut roughly at 60% of the sample (not a month-end).
  3. Compute weights / signals (and net returns) on the ORIGINAL prices.
  4. Perturb ALL prices strictly AFTER t_cut (dates > t_cut) by multiplying by
     a random positive walk (plus wild spikes of x5 / x0.2).
  5. Recompute weights / signals (and net returns) on the PERTURBED prices.
  6. Compare all values on dates <= t_cut.
     - If max |diff| == 0 -> NO price look-ahead (CAUSAL).
     - If max |diff| > 0  -> LOOK-AHEAD LEAK DETECTED!
  7. Also test TRUNCATION (dropping all rows > t_cut) specifically to detect
     index-boundary artifacts (e.g. month_ends / turn_of_month days_in).

Usage:
  python scripts_audit.py --awesome-dir <path-to-awesome-claude-trading>
  or set AWESOME_DIR env var.
"""
from __future__ import annotations

import argparse
import os
import pathlib
import sys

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


def perturb_future(px: pd.DataFrame, t_cut: pd.Timestamp, seed: int = 999) -> pd.DataFrame:
    rng = np.random.default_rng(seed)
    out = px.copy()
    mask = out.index > t_cut
    n_fut = int(mask.sum())
    mult = np.exp(rng.normal(0.0, 0.25, size=(n_fut, out.shape[1])))
    # Inject extreme spikes well after t_cut
    if n_fut > 10:
        mult[5, :] *= 5.0
        mult[10, :] *= 0.2
    out.loc[mask] = out.loc[mask].to_numpy() * mult
    return out


# ---------------------------------------------------------------------------
# Strategy weight builders matching code/strategies/*.py line-for-line
# ---------------------------------------------------------------------------

def build_betting_against_beta(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    mkt = px.columns[0]
    r = px.pct_change()
    stocks = [t for t in px.columns if t != mkt]
    beta = r[stocks].rolling(252).cov(r[mkt]).div(r[mkt].rolling(252).var(), axis=0)
    rk = beta.rank(axis=1, pct=True)
    low, high = (rk <= 0.3).astype(float), (rk > 0.7).astype(float)
    low = low.div(low.sum(axis=1), axis=0)
    high = high.div(high.sum(axis=1), axis=0)
    b_low = (low * beta).sum(axis=1)
    b_high = (high * beta).sum(axis=1)
    w = low.div(b_low, axis=0) - high.div(b_high, axis=0)
    w = w.replace([np.inf, -np.inf], 0).fillna(0)
    w = w.div(w.abs().sum(axis=1).replace(0, np.nan), axis=0).fillna(0) * 2
    w = qtlib.rebalance_monthly(w)
    w[mkt] = 0.0
    return w[px.columns]


def build_crypto_trend(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    r = px.pct_change()
    on = (px > px.rolling(50).mean()).astype(float)
    vol = r.ewm(span=30).std() * np.sqrt(365)
    w = (on * 0.40 / vol).clip(upper=1.0) / px.shape[1]
    return w.fillna(0)


def build_dual_momentum(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    us, intl, bonds, bills = px.columns[:4]
    mom = px / px.shift(252) - 1
    w = pd.DataFrame(0.0, index=px.index, columns=px.columns)
    pick = mom[us].ge(mom[intl]).map({True: us, False: intl})
    for t in px.index:
        if pd.isna(mom.at[t, us]) or pd.isna(mom.at[t, intl]):
            continue
        winner = pick.at[t]
        target = winner if mom.at[t, winner] > mom.at[t, bills] else bonds
        w.at[t, target] = 1.0
    return qtlib.rebalance_monthly(w)


def build_gtaa_trend_filter(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    above = (px > px.rolling(210).mean()).astype(float)
    return qtlib.rebalance_monthly(above / px.shape[1])


def build_low_volatility(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    vol = px.pct_change().rolling(252).std()
    return qtlib.rebalance_monthly(qtlib.rank_long_only(-vol, 0.3))


def build_momentum_cross_sectional(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    score = px.shift(21) / px.shift(252) - 1
    return qtlib.rebalance_monthly(qtlib.rank_long_short(score, 0.2))


def build_overnight_vs_intraday(qtlib, px_tuple) -> pd.DataFrame:
    close, open_ = px_tuple
    c, o = close.iloc[:, 0], open_.iloc[:, 0]
    overnight = o / c.shift(1) - 1
    intraday = c / o - 1
    return pd.DataFrame({"overnight": overnight, "intraday": intraday}, index=close.index).fillna(0.0)


def build_pairs_trading(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    y_t, x_t = px.columns[:2]
    ly, lx = np.log(px[y_t]), np.log(px[x_t])
    window, entry, exit_ = 120, 2.0, 0.5
    beta = ly.rolling(window).cov(lx) / lx.rolling(window).var()
    spread = ly - beta * lx
    z = (spread - spread.rolling(window).mean()) / spread.rolling(window).std()
    pos = pd.Series(0.0, index=px.index)
    state = 0.0
    for t in px.index:
        zt = z.at[t]
        if np.isnan(zt):
            pos.at[t] = 0.0
            continue
        if state == 0 and zt > entry:
            state = -1.0
        elif state == 0 and zt < -entry:
            state = 1.0
        elif state != 0 and abs(zt) < exit_:
            state = 0.0
        pos.at[t] = state
    gross = 1 + beta.abs()
    return pd.DataFrame({y_t: pos / gross, x_t: -pos * beta / gross}).fillna(0)


def build_risk_parity(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    r = px.pct_change()
    inv = 1 / r.rolling(126).std()
    return qtlib.rebalance_monthly(inv.div(inv.sum(axis=1), axis=0).fillna(0))


def build_short_term_reversal(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    score = -(px / px.shift(5) - 1)
    w = qtlib.rank_long_short(score, 0.2)
    fridays = w.index[w.index.dayofweek == 4]
    return w.loc[w.index.isin(fridays)].reindex(w.index).ffill().fillna(0.0)


def build_time_series_momentum(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    rets = px.pct_change()
    signal = np.sign(px / px.shift(252) - 1)
    vol = rets.ewm(span=60).std() * np.sqrt(252)
    w = (signal * 0.10 / vol) / px.shape[1]
    return qtlib.rebalance_monthly(w.clip(-1, 1).fillna(0))


def build_turn_of_month(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    idx = px.index
    ym = pd.Series(idx.year * 100 + idx.month, index=idx)
    day_no = ym.groupby(ym).cumcount() + 1
    days_in = ym.map(ym.value_counts())
    own_next = (day_no == days_in - 1) | (day_no == days_in) | (day_no < 3)
    return pd.DataFrame({px.columns[0]: own_next.astype(float)}, index=idx)


def build_volatility_targeting(qtlib, px: pd.DataFrame) -> pd.DataFrame:
    r = px.pct_change()
    vol = r.ewm(span=20).std() * np.sqrt(252)
    return (0.15 / vol).clip(upper=1.5).fillna(0)


STRATEGIES = [
    ("betting_against_beta", ["SPY", "AAPL", "MSFT", "AMZN", "JPM", "XOM", "JNJ", "PG", "KO", "PEP"], "2005-01-01", build_betting_against_beta, False),
    ("crypto_trend", ["BTC-USD", "ETH-USD"], "2017-01-01", build_crypto_trend, False),
    ("dual_momentum", ["SPY", "EFA", "AGG", "BIL"], "2008-01-01", build_dual_momentum, False),
    ("gtaa_trend_filter", ["SPY", "EFA", "IEF", "VNQ", "DBC"], "2007-01-01", build_gtaa_trend_filter, False),
    ("low_volatility", ["AAPL", "MSFT", "AMZN", "JPM", "XOM", "JNJ", "PG", "KO", "PEP", "WMT"], "2005-01-01", build_low_volatility, False),
    ("momentum_cross_sectional", ["XLB", "XLE", "XLF", "XLI", "XLK", "XLP", "XLU", "XLV", "XLY", "IYR"], "2005-01-01", build_momentum_cross_sectional, False),
    ("overnight_vs_intraday", ["SPY"], "2000-01-01", build_overnight_vs_intraday, True),
    ("pairs_trading", ["KO", "PEP"], "2010-01-01", build_pairs_trading, False),
    ("risk_parity", ["SPY", "TLT", "IEF", "GLD", "DBC"], "2007-01-01", build_risk_parity, False),
    ("short_term_reversal", ["AAPL", "MSFT", "AMZN", "GOOGL", "META", "NVDA", "JPM", "XOM", "JNJ", "PG"], "2012-01-01", build_short_term_reversal, False),
    ("time_series_momentum", ["SPY", "EFA", "EEM", "TLT", "IEF", "GLD", "DBC", "UUP", "VNQ", "HYG"], "2008-01-01", build_time_series_momentum, False),
    ("turn_of_month", ["SPY"], "1995-01-01", build_turn_of_month, False),
    ("volatility_targeting", ["SPY"], "2005-01-01", build_volatility_targeting, False),
]


def main():
    p = argparse.ArgumentParser(description="Future-permutation look-ahead audit for all 13 strategies")
    p.add_argument("--awesome-dir", default=None, help="Path to awesome-claude-trading clone (or set AWESOME_DIR)")
    a = p.parse_args()
    qtlib = load_qtlib(a.awesome_dir)

    print("=" * 98)
    print(f" {'Strategy':<28} | {'Price-Perm <=t_cut':<18} | {'Ret <=t_cut':<14} | {'Trunc @mid-mo':<16}")
    print("=" * 98)

    any_price_leak = False
    for name, tickers, start, fn, needs_open in STRATEGIES:
        if needs_open:
            close, open_ = qtlib.synthetic_prices(tickers, start=start, end="2025-12-31", seed=7, with_open=True)
            cut_idx = int(len(close) * 0.60)
            t_cut = close.index[cut_idx]
            close_pert = perturb_future(close, t_cut, seed=999)
            open_pert = perturb_future(open_, t_cut, seed=1000)

            s_orig = fn(qtlib, (close, open_))
            s_pert = fn(qtlib, (close_pert, open_pert))
            diff_w = float((s_orig.loc[:t_cut] - s_pert.loc[:t_cut]).abs().max().max())

            s_trunc = fn(qtlib, (close.loc[:t_cut], open_.loc[:t_cut]))
            diff_trunc = float((s_orig.loc[:t_cut] - s_trunc).abs().max().max())

            ret_str = "N/A (decomp)"
        else:
            px = qtlib.synthetic_prices(tickers, start=start, end="2025-12-31", seed=7)
            # Pick a mid-month cutoff so truncation tests incomplete-month behavior
            cut_idx = int(len(px) * 0.60)
            t_cut = px.index[cut_idx]
            while t_cut.day > 18 or t_cut.day < 10:
                cut_idx += 1
                t_cut = px.index[cut_idx]

            px_pert = perturb_future(px, t_cut, seed=999)
            w_orig = fn(qtlib, px)
            w_pert = fn(qtlib, px_pert)
            diff_w = float((w_orig.loc[:t_cut] - w_pert.loc[:t_cut]).abs().max().max())

            r_orig = qtlib.backtest(px, w_orig, cost_bps=10.0, lag=1)["net"]
            r_pert = qtlib.backtest(px_pert, w_pert, cost_bps=10.0, lag=1)["net"]
            r_diff = float((r_orig.loc[:t_cut] - r_pert.loc[:t_cut]).abs().max())
            ret_str = f"PASS (0)" if r_diff == 0.0 else f"LEAK ({r_diff:.2e})"

            # Truncation test
            w_trunc = fn(qtlib, px.loc[:t_cut])
            diff_trunc = float((w_orig.loc[:t_cut] - w_trunc).abs().max().max())

        perm_str = "PASS (0)" if diff_w == 0.0 else f"LEAK ({diff_w:.2e})"
        trunc_str = "PASS (0)" if diff_trunc == 0.0 else f"DIFF ({diff_trunc:.2f})"
        if diff_w > 0.0:
            any_price_leak = True
        print(f" {name:<28} | {perm_str:<18} | {ret_str:<14} | {trunc_str:<16}")

    print("-" * 98)
    print(f" Result: {'PRICE LOOK-AHEAD FOUND' if any_price_leak else '0/13 strategies leak future PRICES (signal <= t_cut)'}")
    print(" Note: 'DIFF' in Trunc @mid-mo reflects calendar boundary artifacts on an incomplete final month")
    print("       (turn_of_month days_in = ym.value_counts()).")
    print(" Note: This test checks PRICE permutation causality; it does NOT excuse H1 (lag=1 = same-close).")
    sys.exit(1 if any_price_leak else 0)


if __name__ == "__main__":
    main()
