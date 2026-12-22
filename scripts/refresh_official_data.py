"""Refresh and sanitize local Investing Workbench market caches from official public sources.

Sources:
- BCB SGS 11: Daily SELIC -> data/selic_daily.csv (decimal daily rate)
- BCB SGS 12: Daily CDI -> data/fixed_income_indexes/cdi.csv (cumulative index level)
- BCB/IBGE SGS 433: Monthly IPCA (2020-present) -> data/ipca_monthly.csv (year,month,rate decimal)
- Yahoo Finance v8:
  - Clean BTC-BRL reconstructed from BTC-USD * USDBRL=X -> data/btc_brl.parquet (zero USD/BRL glitches)
  - Liquid B3 equities, ETFs, FIIs, and global benchmarks -> data/*.parquet & data/investments/*.parquet
  - Strict anti-corruption guard: refuses to overwrite healthy local caches with flatlined (>=15d)
    or glitch-jump (>60%/day) Yahoo series (protecting e.g. b5p211.parquet).
"""

from __future__ import annotations

import os
import sys
from datetime import date, timedelta
from pathlib import Path
from typing import Any

import httpx
import numpy as np
import pandas as pd

ROOT = Path(__file__).resolve().parent.parent
DATA_DIR = ROOT / "data"
INV_DIR = DATA_DIR / "investments"
FI_DIR = DATA_DIR / "fixed_income_indexes"

HEADERS = {"User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) InvestingWorkbench/2.0"}


def fetch_bcb_sgs(client: httpx.Client, series_id: int, start: date, end: date) -> pd.DataFrame:
    """Fetch a BCB SGS series in <= 9-year chunks (BCB limits single queries to 10 years)."""
    chunks: list[dict[str, Any]] = []
    cur = start
    while cur <= end:
        nxt = min(date(cur.year + 9, cur.month, min(cur.day, 28)), end)
        url = (
            f"https://api.bcb.gov.br/dados/serie/bcdata.sgs.{series_id}/dados"
            f"?formato=json&dataInicial={cur.strftime('%d/%m/%Y')}&dataFinal={nxt.strftime('%d/%m/%Y')}"
        )
        resp = client.get(url)
        resp.raise_for_status()
        payload = resp.json()
        if isinstance(payload, list):
            chunks.extend(payload)
        cur = nxt + timedelta(days=1)

    df = pd.DataFrame(chunks)
    if df.empty:
        return pd.DataFrame(columns=["date", "rate"])
    df["date"] = pd.to_datetime(df["data"], format="%d/%m/%Y")
    df["rate"] = df["valor"].astype(float) / 100.0
    df = df[["date", "rate"]].drop_duplicates(subset=["date"], keep="last").sort_values("date")
    return df.reset_index(drop=True)


def atomic_write_csv(df: pd.DataFrame, target: Path) -> None:
    target.parent.mkdir(parents=True, exist_ok=True)
    tmp = target.with_suffix(target.suffix + ".tmp")
    df.to_csv(tmp, index=False)
    os.replace(tmp, target)


def atomic_write_parquet(df: pd.DataFrame, target: Path) -> None:
    target.parent.mkdir(parents=True, exist_ok=True)
    tmp = target.with_suffix(target.suffix + ".tmp")
    df.to_parquet(tmp, compression="snappy")
    os.replace(tmp, target)


def check_series_quality(df: pd.DataFrame, col: str = "Close") -> tuple[bool, str]:
    if df.empty or len(df) < 20:
        return False, f"sparse ({len(df)} rows)"
    s = df[col].astype(float)
    eq = s == s.shift(1)
    max_flat = int(eq.groupby((~eq).cumsum()).sum().max()) if len(s) > 1 else 0
    rets = s.pct_change().dropna()
    max_jump = float(rets.abs().max()) if len(rets) else 0.0
    if max_flat >= 15:
        return False, f"flatline ({max_flat} consecutive identical closes)"
    if max_jump > 0.60:
        return False, f"extreme jump ({max_jump * 100:.1f}%)"
    return True, f"ok (rows={len(df)}, max_flat={max_flat}, max_jump={max_jump*100:.1f}%)"


def fetch_yahoo_ohlcv(
    client: httpx.Client,
    ticker: str,
    start_ts: int = 1577836800,  # 2020-01-01
    end_ts: int = 1798761600,    # 2027-01-01
) -> pd.DataFrame:
    url = (
        f"https://query1.finance.yahoo.com/v8/finance/chart/{ticker}"
        f"?period1={start_ts}&period2={end_ts}&interval=1d&events=div,splits"
    )
    resp = client.get(url)
    resp.raise_for_status()
    result = resp.json()["chart"]["result"][0]
    timestamps = result.get("timestamp") or []
    quote = result["indicators"]["quote"][0]
    adj_list = result["indicators"].get("adjclose", [{}])[0].get("adjclose")

    idx = pd.to_datetime(timestamps, unit="s").normalize()
    df = pd.DataFrame(
        {
            "Open": quote.get("open"),
            "High": quote.get("high"),
            "Low": quote.get("low"),
            "Close": quote.get("close"),
            "Volume": quote.get("volume"),
            "Adj Close": adj_list if adj_list is not None else quote.get("close"),
        },
        index=idx,
    )
    df.index.name = "Date"
    df = df.dropna(subset=["Close"])
    df["Open"] = df["Open"].fillna(df["Close"])
    df["High"] = df["High"].fillna(df["Close"])
    df["Low"] = df["Low"].fillna(df["Close"])
    df["Volume"] = df["Volume"].fillna(0.0)
    df["Adj Close"] = df["Adj Close"].fillna(df["Close"])
    df["Dividends"] = 0.0
    df["Stock Splits"] = 0.0

    events = result.get("events") or {}
    for ev in (events.get("dividends") or {}).values():
        dt = pd.to_datetime(ev["date"], unit="s").normalize()
        if dt in df.index:
            df.loc[dt, "Dividends"] = float(ev.get("amount", 0.0))
    for ev in (events.get("splits") or {}).values():
        dt = pd.to_datetime(ev["date"], unit="s").normalize()
        num = float(ev.get("numerator", 0.0))
        den = float(ev.get("denominator", 1.0)) or 1.0
        if dt in df.index and num > 0:
            df.loc[dt, "Stock Splits"] = num / den

    df = df[~df.index.duplicated(keep="last")].sort_index()
    return df


def refresh_macro(client: httpx.Client, today: date) -> None:
    print("=== 1. Refreshing BCB Official Macro Series ===")
    # SELIC daily (keep 2005-12-30..today)
    selic_path = DATA_DIR / "selic_daily.csv"
    existing_selic = pd.read_csv(selic_path) if selic_path.exists() else pd.DataFrame(columns=["date", "rate"])
    if not existing_selic.empty:
        existing_selic["date"] = pd.to_datetime(existing_selic["date"])
        start_selic = max(date(2020, 1, 1), existing_selic["date"].max().date() - timedelta(days=5))
    else:
        start_selic = date(2005, 12, 30)
    new_selic = fetch_bcb_sgs(client, 11, start_selic, today)
    merged_selic = (
        pd.concat([existing_selic[["date", "rate"]], new_selic], ignore_index=True)
        .drop_duplicates(subset=["date"], keep="last")
        .sort_values("date")
    )
    merged_selic["date"] = merged_selic["date"].dt.strftime("%Y-%m-%d")
    atomic_write_csv(merged_selic, selic_path)
    s2026 = merged_selic[merged_selic["date"] >= "2026-01-01"]["rate"].astype(float)
    print(f"  selic_daily.csv: {len(merged_selic)} rows, end={merged_selic['date'].iloc[-1]}, 2026_YTD={(np.prod(1+s2026)-1)*100:.2f}%")

    # CDI index (data/fixed_income_indexes/cdi.csv)
    cdi_path = FI_DIR / "cdi.csv"
    if cdi_path.exists():
        cdi_df = pd.read_csv(cdi_path)
        cdi_df["date"] = pd.to_datetime(cdi_df["date"])
        cdi_df = cdi_df.sort_values("date").drop_duplicates(subset=["date"], keep="last")
        last_dt = cdi_df["date"].max().date()
        last_val = float(cdi_df["close"].iloc[-1])
        new_cdi = fetch_bcb_sgs(client, 12, last_dt + timedelta(days=1), today)
        if not new_cdi.empty:
            levels = []
            cur_val = last_val
            for row in new_cdi.itertuples():
                cur_val *= 1.0 + float(row.rate)
                levels.append({"date": row.date, "close": cur_val})
            cdi_df = pd.concat([cdi_df, pd.DataFrame(levels)], ignore_index=True)
            cdi_df = cdi_df.drop_duplicates(subset=["date"], keep="last").sort_values("date")
        cdi_df["date"] = cdi_df["date"].dt.strftime("%Y-%m-%d")
        atomic_write_csv(cdi_df, cdi_path)
        print(f"  cdi.csv: {len(cdi_df)} rows, end={cdi_df['date'].iloc[-1]}")

    # IPCA monthly (2020-01 .. today)
    ipca_path = DATA_DIR / "ipca_monthly.csv"
    ipca_df = fetch_bcb_sgs(client, 433, date(2020, 1, 1), today)
    ipca_out = pd.DataFrame(
        {
            "year": ipca_df["date"].dt.year.astype(int),
            "month": ipca_df["date"].dt.month.astype(int),
            "rate": ipca_df["rate"].astype(float),
        }
    )
    atomic_write_csv(ipca_out, ipca_path)
    i2020 = (np.prod(1.0 + ipca_out[ipca_out["year"] == 2020]["rate"]) - 1.0) * 100.0
    i2026 = (np.prod(1.0 + ipca_out[ipca_out["year"] == 2026]["rate"]) - 1.0) * 100.0
    print(f"  ipca_monthly.csv: {len(ipca_out)} rows ({ipca_out['year'].min()}-{ipca_out['month'].iloc[0]:02d} -> {ipca_out['year'].max()}-{ipca_out['month'].iloc[-1]:02d}), 2020={i2020:.2f}%, 2026_YTD={i2026:.2f}%")


def refresh_clean_btc_brl(client: httpx.Client) -> None:
    print("\n=== 2. Rebuilding Clean data/btc_brl.parquet (BTC-USD * USDBRL=X) ===")
    btc_usd = fetch_yahoo_ohlcv(client, "BTC-USD")
    usd_brl = fetch_yahoo_ohlcv(client, "USDBRL=X")
    fx = usd_brl["Close"].reindex(btc_usd.index).ffill().bfill()
    clean = pd.DataFrame(
        {
            "Open": btc_usd["Open"] * fx,
            "High": btc_usd["High"] * fx,
            "Low": btc_usd["Low"] * fx,
            "Close": btc_usd["Close"] * fx,
            "Volume": btc_usd["Volume"],
            "Adj Close": btc_usd["Close"] * fx,
            "Dividends": 0.0,
            "Stock Splits": 0.0,
        },
        index=btc_usd.index,
    ).dropna(subset=["Close"])
    clean.index.name = "Date"
    ok, msg = check_series_quality(clean)
    if not ok:
        raise RuntimeError(f"Reconstructed BTC-BRL failed quality gate: {msg}")
    atomic_write_parquet(clean, DATA_DIR / "btc_brl.parquet")
    print(f"  btc_brl.parquet: {msg}, {clean.index.min().date()} -> {clean.index.max().date()}, last=R$ {clean['Close'].iloc[-1]:,.2f}")


def refresh_market_parquets(client: httpx.Client) -> None:
    print("\n=== 3. Refreshing Liquid B3 & Global Parquets (with Anti-Flatline Gate) ===")
    # (yahoo_ticker, list of target paths, benchmark_price_only)
    targets: list[tuple[str, list[Path], bool]] = [
        ("^BVSP", [DATA_DIR / "BVSP_benchmark.parquet"], True),
        ("SPY", [DATA_DIR / "SPY_benchmark.parquet"], True),
        ("BOVA11.SA", [DATA_DIR / "bova11_sa.parquet", INV_DIR / "bova11.parquet"], False),
        ("IVVB11.SA", [INV_DIR / "ivvb11.parquet"], False),
        ("WEGE3.SA", [DATA_DIR / "wege3_sa.parquet", INV_DIR / "wege3.parquet"], False),
        ("PETR4.SA", [DATA_DIR / "petr4_sa.parquet", INV_DIR / "petr4.parquet"], False),
        ("VALE3.SA", [DATA_DIR / "vale3_sa.parquet", INV_DIR / "vale3.parquet"], False),
        ("ITUB4.SA", [DATA_DIR / "itub4_sa.parquet", INV_DIR / "itub4.parquet"], False),
        ("BBDC4.SA", [DATA_DIR / "bbdc4_sa.parquet"], False),
        ("BBAS3.SA", [DATA_DIR / "bbas3_sa.parquet", INV_DIR / "bbas3.parquet"], False),
        ("SANB11.SA", [DATA_DIR / "sanb11_sa.parquet"], False),
        ("ITSA4.SA", [DATA_DIR / "itsa4_sa.parquet", INV_DIR / "itsa4.parquet"], False),
        ("ABEV3.SA", [DATA_DIR / "abev3_sa.parquet"], False),
        ("GGBR4.SA", [DATA_DIR / "ggbr4_sa.parquet"], False),
        ("CSNA3.SA", [DATA_DIR / "csna3_sa.parquet"], False),
        ("SUZB3.SA", [DATA_DIR / "suzb3_sa.parquet"], False),
        ("PRIO3.SA", [DATA_DIR / "prio3_sa.parquet"], False),
        ("HGLG11.SA", [INV_DIR / "hglg11.parquet"], False),
        ("KNRI11.SA", [INV_DIR / "knri11.parquet"], False),
        ("XPML11.SA", [INV_DIR / "xpml11.parquet"], False),
        ("MXRF11.SA", [INV_DIR / "mxrf11.parquet"], False),
        ("QUAL", [INV_DIR / "qual.parquet"], False),
        ("KXI", [INV_DIR / "kxi.parquet"], False),
        ("USDBRL=X", [INV_DIR / "usdbrl_x.parquet"], False),
    ]
    for ticker, paths, bench_only in targets:
        try:
            df = fetch_yahoo_ohlcv(client, ticker)
            ok, msg = check_series_quality(df)
            if not ok:
                print(f"  SKIP {ticker}: quality gate rejected ({msg})")
                continue
            out_df = pd.DataFrame({"price": df["Close"]}, index=df.index) if bench_only else df
            for p in paths:
                atomic_write_parquet(out_df, p)
            print(f"  OK   {ticker:10s} -> {len(paths)} file(s) | {df.index.min().date()} -> {df.index.max().date()} | last={df['Close'].iloc[-1]:.2f} | {msg}")
        except Exception as exc:
            print(f"  ERR  {ticker}: {exc}")


def main() -> int:
    today = date.today()
    with httpx.Client(timeout=30.0, headers=HEADERS) as client:
        refresh_macro(client, today)
        refresh_clean_btc_brl(client)
        refresh_market_parquets(client)
    print("\nRefresh completed cleanly.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
