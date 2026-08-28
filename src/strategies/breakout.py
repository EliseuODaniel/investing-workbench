"""Breakout Strategy - Trade based on price breakouts from n-day highs."""

from typing import Any, Dict, Optional

import pandas as pd

from src.investing_workbench.domain.market_data import CorporateActionEvent, CorporateActionKind

from .base import BaseStrategy


class BreakoutStrategy(BaseStrategy):
    """Breakout strategy implementation.

    Buys when price breaks above n-day high.
    Uses trailing stop loss for exits.
    Includes position sizing based on breakout strength.
    """

    def __init__(
        self,
        initial_capital: float = 30000.0,
        lookback_period: int = 20,  # Number of days for high/low calculation
        breakout_threshold: float = 0.001,  # Minimum breakout % (0.1% default)
        trailing_stop_pct: float = 0.05,  # 5% trailing stop
        position_size_pct: float = 0.5,  # Use 50% of available cash per position
        min_cash_reserve: float = 1000.0,
        max_positions: int = 1,  # Max concurrent positions
        slippage: float = 0.0005,
    ):
        """Initialize Breakout strategy.

        Args:
            initial_capital: Starting capital amount
            lookback_period: Period for calculating high/low levels
            breakout_threshold: Minimum percentage above high to consider breakout
            trailing_stop_pct: Trailing stop loss percentage
            position_size_pct: Percentage of cash to use per position
            min_cash_reserve: Minimum cash to keep in reserve
            max_positions: Maximum number of concurrent positions
        """
        super().__init__(f"Breakout ({lookback_period}d)", initial_capital)
        self.lookback_period = lookback_period
        self.breakout_threshold = breakout_threshold
        self.trailing_stop_pct = trailing_stop_pct
        self.position_size_pct = position_size_pct
        self.min_cash_reserve = min_cash_reserve
        self.max_positions = max_positions
        self.slippage = slippage

        # Track state
        self.price_history = []
        self.highs = []
        self.lows = []
        self.positions = []  # Track multiple positions
        self.trade_count = 0
        self.pending_entry: Optional[Dict[str, Any]] = None
        self.pending_exit_layers: set[int] = set()

    def on_bar(self, row: pd.Series, engine) -> None:
        """Process each bar for breakout logic.

        Args:
            row: Current OHLCV data row
            engine: Backtest engine instance
        """
        current_date = row.name
        current_open = float(row["Open"])
        current_price = float(row["Close"])
        current_high = float(row["High"])
        current_low = float(row["Low"])

        # Signals based on a completed candle can only trade at the next
        # available price. Execute yesterday's intents before reading today's
        # close to keep signal and fill timestamps causally separated.
        self._execute_pending_orders(current_date, current_open, engine)

        # Need enough data for lookback
        if len(self.price_history) < self.lookback_period:
            self.price_history.append(current_price)
            self.highs.append(current_high)
            self.lows.append(current_low)
            return

        # Calculate resistance/support exclusively from completed prior bars.
        recent_prices = pd.Series(self.price_history[-self.lookback_period :])
        recent_highs = pd.Series(self.highs[-self.lookback_period :])
        rolling_high = max(recent_highs.max(), recent_prices.max())

        # Generate intents at the close. They are filled at the next open.
        self._check_breakouts(current_date, current_price, rolling_high, engine)
        self._update_stops(current_date, current_price, engine)

        self.price_history.append(current_price)
        self.highs.append(current_high)
        self.lows.append(current_low)
        history_limit = self.lookback_period * 2
        if len(self.price_history) > history_limit:
            self.price_history = self.price_history[-history_limit:]
        if len(self.highs) > history_limit:
            self.highs = self.highs[-history_limit:]
        if len(self.lows) > history_limit:
            self.lows = self.lows[-history_limit:]

    def _check_breakouts(self, timestamp, price, resistance_level, engine):
        """Check for new breakout opportunities."""
        if self.pending_entry is not None or len(self.positions) >= self.max_positions:
            return

        # Check if we have enough cash
        available_cash = max(engine.state.cash - self.min_cash_reserve, 0)
        if available_cash <= 0:
            return

        # Calculate breakout strength
        breakout_pct = (price - resistance_level) / resistance_level

        # Only trade if breakout is significant enough
        if breakout_pct < self.breakout_threshold:
            return

        self.pending_entry = {
            "signal_date": timestamp,
            "signal_price": price,
            "resistance_level": resistance_level,
            "breakout_pct": breakout_pct,
        }

    def on_corporate_action(self, event: CorporateActionEvent, engine) -> None:
        """Rebase breakout decision state after a stock split."""
        if event.kind != CorporateActionKind.STOCK_SPLIT:
            return

        split_factor = event.value
        self.adjust_price_series_for_split(self.price_history, split_factor)
        self.adjust_price_series_for_split(self.highs, split_factor)
        self.adjust_price_series_for_split(self.lows, split_factor)
        if self.pending_entry is not None:
            for key in ("signal_price", "resistance_level"):
                self.pending_entry[key] /= split_factor
        for position in self.positions:
            position["quantity"] *= split_factor
            for key in ("entry_price", "stop_loss", "highest_price"):
                position[key] /= split_factor

    def _update_stops(self, timestamp, price, engine):
        """Update trailing stops and check for exits."""
        for position in self.positions:
            # Update trailing stop if price moved up
            if price > position["highest_price"]:
                new_stop = price * (1 - self.trailing_stop_pct)
                if new_stop > position["stop_loss"]:
                    position["stop_loss"] = new_stop
                    position["highest_price"] = price

            # Check if stop loss triggered
            if price <= position["stop_loss"]:
                self.pending_exit_layers.add(int(position["layer"]))

    def _execute_pending_orders(self, timestamp, open_price: float, engine) -> None:
        """Fill prior-close signals at the current bar open."""
        if self.pending_exit_layers:
            remaining_positions = []
            for position in self.positions:
                layer_id = int(position["layer"])
                if layer_id not in self.pending_exit_layers:
                    remaining_positions.append(position)
                    continue
                exec_price = self.execution_price(open_price, "sell", engine)
                if not engine.sell(
                    timestamp=timestamp,
                    price=exec_price,
                    quantity=position["quantity"],
                    layer_id=layer_id,
                ):
                    remaining_positions.append(position)
                    continue
                pnl = (exec_price - position["entry_price"]) * position["quantity"]
                holding_days = (timestamp - position["entry_date"]).days
                self.trades.append(
                    {
                        "timestamp": timestamp,
                        "action": "SELL",
                        "price": exec_price,
                        "quantity": position["quantity"],
                        "layer": layer_id,
                        "pnl": pnl,
                        "signal": "BREAKOUT_STOP",
                        "reason": (
                            "Stop confirmed on the prior close and filled at the next open; "
                            f"P&L: {pnl:.2f} after {holding_days} days"
                        ),
                    }
                )
            self.positions = remaining_positions
            self.pending_exit_layers.clear()

        if self.pending_entry is None or len(self.positions) >= self.max_positions:
            return

        available_cash = max(engine.state.cash - self.min_cash_reserve, 0.0)
        cash_to_use = available_cash * self.position_size_pct
        exec_price = self.execution_price(open_price, "buy", engine)
        quantity = engine.quantity_for_buy_budget(exec_price, cash_to_use)
        layer_id = max((int(item["layer"]) for item in self.positions), default=0) + 1
        signal = self.pending_entry
        self.pending_entry = None
        if quantity <= 0 or not engine.buy(
            timestamp=timestamp,
            price=exec_price,
            quantity=quantity,
            layer_id=layer_id,
        ):
            return

        stop_loss = exec_price * (1 - self.trailing_stop_pct)
        position = {
            "entry_price": exec_price,
            "quantity": quantity,
            "entry_date": timestamp,
            "stop_loss": stop_loss,
            "highest_price": exec_price,
            "layer": layer_id,
        }
        self.positions.append(position)
        self.trade_count += 1
        self.trades.append(
            {
                "timestamp": timestamp,
                "action": "BUY",
                "price": exec_price,
                "quantity": quantity,
                "layer": layer_id,
                "signal": "BREAKOUT_BUY",
                "reason": (
                    f"Prior-close breakout at {signal['signal_price']:.2f} "
                    f"(+{signal['breakout_pct']:.2%}) over "
                    f"{signal['resistance_level']:.2f}; filled at next open"
                ),
            }
        )

    def get_signals(self, data: pd.DataFrame) -> Dict[str, Any]:
        """Get strategy signals for analysis.

        Args:
            data: Historical price data

        Returns:
            Dictionary with analysis results
        """
        signals = {
            "strategy_name": f"Breakout ({self.lookback_period}d)",
            "signals": [],
            "active_positions": len(self.positions),
            "total_trades": self.trade_count,
            "current_resistance": 0.0,
            "current_support": 0.0,
            "price_history_length": len(self.price_history),
        }

        if len(self.price_history) >= self.lookback_period:
            recent_prices = pd.Series(self.price_history[-self.lookback_period :])
            signals["current_resistance"] = recent_prices.max()
            signals["current_support"] = recent_prices.min()

        return signals

    def reset(self) -> None:
        """Reset strategy state for new backtest."""
        super().reset()
        self.price_history = []
        self.highs = []
        self.lows = []
        self.positions = []
        self.trade_count = 0
        self.pending_entry = None
        self.pending_exit_layers = set()
