"""Portfolio benchmarks that reuse the accounting ledger."""

from __future__ import annotations

from dataclasses import dataclass

import pandas as pd

from src.investing_workbench.domain.execution import OrderFill, OrderSide

from .ledger import PortfolioLedger


@dataclass(frozen=True, slots=True)
class BuyAndHoldBenchmarkPoint:
    """One total-return buy-and-hold portfolio snapshot."""

    timestamp: pd.Timestamp
    equity: float
    cash: float


class BuyAndHoldBenchmarkBuilder:
    """Build total-return references with ledger-consistent corporate actions."""

    def build(
        self,
        data: pd.DataFrame,
        initial_capital: float,
    ) -> list[BuyAndHoldBenchmarkPoint]:
        """Invest at the first close, hold, and credit later dividends to cash."""
        if data.empty:
            return []
        if initial_capital < 0:
            raise ValueError("initial_capital must be non-negative")

        first_timestamp = pd.Timestamp(data.index[0])
        first_close = float(data.iloc[0]["Close"])
        if first_close <= 0:
            raise ValueError("The first close must be positive for a buy-and-hold benchmark")

        ledger = PortfolioLedger(asset="buy-and-hold", initial_cash=initial_capital)
        quantity = initial_capital / first_close
        ledger.apply_buy(
            fill=OrderFill(
                order_id=f"benchmark-buy-{first_timestamp.isoformat()}",
                asset="buy-and-hold",
                side=OrderSide.BUY,
                quantity=quantity,
                fill_price=first_close,
                filled_at=first_timestamp.to_pydatetime(warn=False),
            ),
            layer_id=1,
        )

        points = [self._record_point(ledger, first_timestamp, first_close)]
        for timestamp, row in data.iloc[1:].iterrows():
            resolved_timestamp = pd.Timestamp(timestamp)
            split_factor = float(row.get("Stock Splits", 0.0) or 0.0)
            if split_factor > 0:
                ledger.apply_stock_split(
                    split_factor=split_factor,
                    timestamp=resolved_timestamp,
                )

            dividend_per_share = float(row.get("Dividends", 0.0) or 0.0)
            if dividend_per_share > 0:
                ledger.apply_dividend(
                    dividend_per_share=dividend_per_share,
                    timestamp=resolved_timestamp,
                )

            points.append(
                self._record_point(
                    ledger,
                    resolved_timestamp,
                    float(row["Close"]),
                )
            )
        return points

    def build_series(
        self,
        data: pd.DataFrame,
        initial_capital: float,
        index: pd.Index | None = None,
    ) -> pd.Series:
        """Return an optionally aligned total-return equity series."""
        target_index = pd.DatetimeIndex(index) if index is not None else None
        prepared = self._align_data(data, target_index) if target_index is not None else data.copy()
        points = self.build(prepared, initial_capital)
        series = pd.Series(
            [point.equity for point in points],
            index=pd.DatetimeIndex([point.timestamp for point in points]),
            dtype=float,
        )
        if target_index is None:
            return series
        return series.reindex(target_index).ffill().dropna()

    def _align_data(self, data: pd.DataFrame, index: pd.DatetimeIndex) -> pd.DataFrame:
        if data.empty or index.empty:
            return pd.DataFrame(columns=["Close", "Dividends", "Stock Splits"])

        source = data.copy()
        source.index = pd.DatetimeIndex(source.index)
        source = source.sort_index()
        combined_index = source.index.union(index).sort_values()
        aligned = source.reindex(combined_index)
        aligned["Close"] = pd.to_numeric(aligned["Close"], errors="coerce").ffill()
        for column in ("Dividends", "Stock Splits"):
            if column not in aligned:
                aligned[column] = 0.0
            else:
                aligned[column] = pd.to_numeric(aligned[column], errors="coerce").fillna(0.0)
        return aligned.loc[index.min() : index.max()].dropna(subset=["Close"])

    def _record_point(
        self,
        ledger: PortfolioLedger,
        timestamp: pd.Timestamp,
        market_price: float,
    ) -> BuyAndHoldBenchmarkPoint:
        snapshot = ledger.record_snapshot(timestamp=timestamp, market_price=market_price)
        return BuyAndHoldBenchmarkPoint(
            timestamp=timestamp,
            equity=snapshot.total_equity,
            cash=snapshot.cash,
        )
