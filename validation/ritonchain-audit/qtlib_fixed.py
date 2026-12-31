"""
qtlib_fixed: minimal corrected version of backtest() from RitOnchain's qtlib.py.

Attribution:
  Based on awesome-claude-trading by @RitOnchain
  (https://github.com/RitOnchain/awesome-claude-trading, commit 4c1ddb2f9cc33f467e179cd5efd3461968863919)
  Original file: code/qtlib.py — licensed under the MIT License.

  MIT License
  Copyright (c) 2026 RitOnchain (https://x.com/RitOnchain)

  Permission is hereby granted, free of charge, to any person obtaining a copy
  of this software and associated documentation files (the "Software"), to deal
  in the Software without restriction, including without limitation the rights
  to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
  copies of the Software, and to permit persons to whom the Software is
  furnished to do so, subject to the following conditions:

  The above copyright notice and this permission notice shall be included in all
  copies or substantial portions of the Software.

  THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
  IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
  FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
  AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
  LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
  OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
  SOFTWARE.

Changes made in this corrected version:
  1. Explicit `execution_lag` parameter (replaces ambiguous `lag`):
     - `execution_lag=0`: signal computed at close of day t is executed at the
       SAME close t (first return earned is t -> t+1, recorded on row t+1).
       This matches the actual behavior of original `qtlib.backtest(lag=1)`.
     - `execution_lag=1` (default): signal computed at close of day t is
       executed at the close of day t+1 (first return earned is t+1 -> t+2,
       recorded on row t+2). This matches the original qtlib docstring.
  2. Drift-aware portfolio simulation and turnover/cost accounting:
     - Between rebalance events, asset weights drift naturally with market
       returns: w_end = w_exec * (1 + r) / (1 + sum(w_exec * r)).
     - No implicit zero-cost daily rebalancing back to target weights.
     - Turnover at each rebalance is sum(|target - w_drifted|), capturing the
       real trading required after market drift (both for periodic rebalancing
       and for daily rebalancing via `rebalance_on="daily"`).
  3. Optional `rebalance_on` control:
     - `"auto"` (default): rebalance when target weights change (or on the
       first nonzero target row). Also detects sparse (un-ffilled) target
       DataFrames automatically.
     - `"daily"`: rebalance back to target on every bar (still charging
       drift-induced turnover).
     - `pd.Series` (bool): explicit mask indexed by signal-decision dates
       (`True` on dates t where a rebalance decision is taken).
  4. Optional `trading_days` parameter in `stats()` so 365-day crypto series
     are not silently annualized with 252.
"""
from __future__ import annotations

import math

import numpy as np
import pandas as pd

TRADING_DAYS = 252


def backtest(
    prices: pd.DataFrame,
    weights: pd.DataFrame,
    cost_bps: float = 10.0,
    execution_lag: int = 1,
    rebalance_on: str | pd.Series | None = "auto",
) -> pd.DataFrame:
    """Daily portfolio returns with explicit execution lag and weight drift.

    Parameters
    ----------
    prices : pd.DataFrame
        Close prices indexed by date [date x ticker].
    weights : pd.DataFrame
        Target weights decided at the close of each signal date t.
    cost_bps : float, default 10.0
        Transaction cost in basis points per unit of one-way turnover
        (sum of absolute weight changes).
    execution_lag : int, default 1
        Number of bars between signal close t and execution close:
          - 0: trade at close t      (first return earned: t   -> t+1, row t+1)
          - 1: trade at close t + 1  (first return earned: t+1 -> t+2, row t+2)
    rebalance_on : {"auto", "daily"} or bool pd.Series, default "auto"
        When to rebalance back to the target weights:
          - "auto": rebalance on sparse non-NaN rows (if input has NaNs), or
            whenever the target vector changes from the prior bar (for dense
            ffilled inputs), plus the first active bar.
          - "daily": rebalance to target at every bar close, paying turnover
            against the drifted weights from the prior bar.
          - bool pd.Series: True on signal decision dates t; execution occurs
            at close of t + execution_lag (affects return row t + execution_lag + 1).
    """
    if execution_lag < 0:
        raise ValueError(f"execution_lag must be >= 0, got {execution_lag}")

    prices = prices.sort_index()
    cols = prices.columns
    idx = prices.index
    n, k = len(idx), len(cols)

    # Align weights without forward-filling first to detect sparse inputs
    w_raw = weights.reindex(index=idx, columns=cols)
    is_sparse = w_raw.isna().any().any() and not w_raw.notna().all().all()
    w_filled = w_raw.ffill().fillna(0.0)

    # Effective shift from signal row t to the return row that first earns it:
    # row i carries return P[i]/P[i-1] - 1, earned from position set at close i-1.
    # For execution_lag=0: position set at close t -> earns row t+1 -> shift = 1.
    # For execution_lag=1: position set at close t+1 -> earns row t+2 -> shift = 2.
    shift_n = 1 + execution_lag
    target_df = w_filled.shift(shift_n).fillna(0.0)
    asset_rets = prices.pct_change().fillna(0.0)

    # Determine which return rows trigger a rebalance at the preceding close
    if isinstance(rebalance_on, pd.Series):
        sig_mask = rebalance_on.reindex(idx).fillna(False).astype(bool)
        rebal_mask = sig_mask.shift(shift_n).fillna(False).astype(bool).to_numpy()
    elif rebalance_on == "daily":
        rebal_mask = target_df.abs().sum(axis=1).gt(0).to_numpy()
    elif rebalance_on in ("auto", None):
        if is_sparse:
            sig_mask = w_raw.notna().any(axis=1)
            rebal_mask = sig_mask.shift(shift_n).fillna(False).astype(bool).to_numpy()
        else:
            changed = target_df.ne(target_df.shift(1).fillna(0.0)).any(axis=1)
            rebal_mask = changed.to_numpy()
    else:
        raise ValueError(f"Unsupported rebalance_on={rebalance_on!r}")

    target_arr = target_df.to_numpy(dtype=float)
    rets_arr = asset_rets.to_numpy(dtype=float)

    gross_arr = np.zeros(n, dtype=float)
    cost_arr = np.zeros(n, dtype=float)
    turn_arr = np.zeros(n, dtype=float)
    held_arr = np.zeros((n, k), dtype=float)

    w_prev = np.zeros(k, dtype=float)  # drifted weights entering bar i close (before rebalance)
    active_started = False

    for i in range(n):
        if not active_started and np.abs(target_arr[i]).sum() > 0:
            do_rebal = True
            active_started = True
        else:
            do_rebal = bool(rebal_mask[i]) and active_started

        if do_rebal:
            w_exec = target_arr[i].copy()
            turn = float(np.abs(w_exec - w_prev).sum())
        else:
            w_exec = w_prev.copy()
            turn = 0.0

        r = rets_arr[i]
        gross = float(np.dot(w_exec, r))
        cost = turn * cost_bps / 10_000.0

        held_arr[i] = w_exec
        gross_arr[i] = gross
        turn_arr[i] = turn
        cost_arr[i] = cost

        # Drift weights through bar i's market return (cash earns 0%)
        port_mult = 1.0 + gross
        if port_mult > 0.0:
            w_prev = w_exec * (1.0 + r) / port_mult
        else:
            w_prev = np.zeros(k, dtype=float)

    out = pd.DataFrame(
        {
            "gross": gross_arr,
            "cost": cost_arr,
            "net": gross_arr - cost_arr,
            "turnover": turn_arr,
        },
        index=idx,
    )
    out.attrs["held_weights"] = pd.DataFrame(held_arr, index=idx, columns=cols)
    out.attrs["execution_lag"] = execution_lag
    out.attrs["rebalance_on"] = rebalance_on if isinstance(rebalance_on, str) else "custom_mask"

    nz = np.abs(held_arr).sum(axis=1) > 0
    if nz.any():
        first_pos = int(np.argmax(nz))
        return out.iloc[first_pos:]
    return out


def stats(rets: pd.Series, trading_days: int = TRADING_DAYS) -> dict:
    """Summary statistics with configurable annualization factor."""
    rets = rets.dropna()
    if len(rets) < 20:
        return {}
    equity = (1 + rets).cumprod()
    years = len(rets) / trading_days
    cagr = equity.iloc[-1] ** (1 / years) - 1 if equity.iloc[-1] > 0 else -1.0
    vol = rets.std() * math.sqrt(trading_days)
    sharpe = rets.mean() / rets.std() * math.sqrt(trading_days) if rets.std() > 0 else 0.0
    dd = equity / equity.cummax() - 1
    t_stat = sharpe * math.sqrt(years)
    return {
        "years": round(years, 1),
        "CAGR %": round(100 * cagr, 2),
        "Vol %": round(100 * vol, 2),
        "Sharpe": round(sharpe, 2),
        "t-stat": round(t_stat, 2),
        "MaxDD %": round(100 * dd.min(), 2),
        "Hit rate %": round(100 * (rets > 0).mean(), 1),
    }
