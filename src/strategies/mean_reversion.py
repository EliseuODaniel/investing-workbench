"""Mean Reversion Strategy - Trade based on price returning to mean/bands."""

from typing import Any, Dict, Optional

import pandas as pd

from src.investing_workbench.domain.market_data import CorporateActionEvent, CorporateActionKind

from .base import BaseStrategy


class MeanReversionStrategy(BaseStrategy):
    """Mean reversion strategy implementation.

    Buys when price drops below moving mean/bands by threshold.
    Sells when price returns to mean or above mean by profit target.
    Can use simple moving average or Bollinger Bands.
    """

    def __init__(
        self,
        initial_capital: float = 30000.0,
        ma_period: int = 20,  # Moving average period
        use_bollinger: bool = False,  # Use Bollinger Bands instead of simple MA
        bb_std_dev: float = 2.0,  # Standard deviations for Bollinger Bands
        entry_threshold: float = 0.05,  # Entry threshold (5% below mean)
        profit_target: float = 0.03,  # Profit target (3% above mean)
        position_size_pct: float = 0.3,  # Use 30% of available cash
        min_cash_reserve: float = 1000.0,
        max_positions: int = 3,  # Max concurrent reversion positions
        slippage: float = 0.0005,
    ):
        """Initialize Mean Reversion strategy.

        Args:
            initial_capital: Initial capital
            ma_period: Moving average period
            use_bollinger: Use Bollinger Bands instead of simple MA
            bb_std_dev: Standard deviations for Bollinger Bands
            entry_threshold: Entry threshold as percentage below mean/bands
            profit_target: Profit target as percentage above mean
            position_size_pct: Percentage of cash to use per position
            min_cash_reserve: Minimum cash to keep in reserve
            max_positions: Maximum concurrent positions
        """
        super().__init__(
            f"Mean Reversion ({ma_period}d {'BB' if use_bollinger else 'MA'})", initial_capital
        )
        self.ma_period = ma_period
        self.use_bollinger = use_bollinger
        self.bb_std_dev = bb_std_dev
        self.entry_threshold = entry_threshold
        self.profit_target = profit_target
        self.position_size_pct = position_size_pct
        self.min_cash_reserve = min_cash_reserve
        self.max_positions = max_positions
        self.slippage = slippage

        # Track state
        self.price_history = []
        self.positions = []  # Track multiple reversion positions
        self.trade_count = 0
        self.indicators_history = []
        self.pending_entry: Optional[Dict[str, Any]] = None
        self.pending_exit_layers: set[int] = set()

    def on_bar(self, row: pd.Series, engine) -> None:
        """Process each bar for mean reversion logic.

        Args:
            row: Current OHLCV data row
            engine: Backtest engine instance
        """
        current_date = row.name
        current_open = float(row["Open"])
        current_price = float(row["Close"])
        self._execute_pending_orders(current_date, current_open, engine)

        # Store price data
        self.price_history.append(current_price)

        # Need enough data for MA calculation
        if len(self.price_history) < self.ma_period:
            return

        # Calculate indicators
        prices = pd.Series(self.price_history)
        sma = prices.tail(self.ma_period).mean()
        std_dev = prices.tail(self.ma_period).std()

        if self.use_bollinger:
            upper_band = sma + (self.bb_std_dev * std_dev)
            lower_band = sma - (self.bb_std_dev * std_dev)
            mean_level = lower_band  # Entry when below lower band
        else:
            upper_band = sma * (1 + self.profit_target)  # Simple profit target
            lower_band = sma * (1 - self.entry_threshold)  # Entry threshold
            mean_level = sma

        # Store indicators for analysis
        self.indicators_history.append(
            {
                "timestamp": current_date,
                "price": current_price,
                "sma": sma,
                "std_dev": std_dev,
                "upper_band": upper_band,
                "lower_band": lower_band if self.use_bollinger else None,
            }
        )

        # Manage existing positions
        self._check_exits(current_date, current_price, engine)

        # Check for new entry opportunities
        self._check_entries(current_date, current_price, lower_band, mean_level, engine)

    def _check_entries(self, timestamp, price, entry_level, mean_level, engine):
        """Check for new mean reversion entry opportunities."""
        if self.pending_entry is not None or len(self.positions) >= self.max_positions:
            return

        # Check if we have enough cash
        available_cash = max(engine.state.cash - self.min_cash_reserve, 0)
        if available_cash <= 0:
            return

        # Check if price is sufficiently below entry level
        if price < entry_level:
            # Calculate how far below entry (stronger signal = bigger position)
            deviation_pct = (entry_level - price) / entry_level
            position_boost = min(
                1.5, 1 + deviation_pct
            )  # Boost position size for strong deviations

            self.pending_entry = {
                "signal_date": timestamp,
                "signal_price": price,
                "entry_level": entry_level,
                "mean_level": mean_level,
                "position_boost": position_boost,
                "deviation_pct": deviation_pct,
            }

    def on_corporate_action(self, event: CorporateActionEvent, engine) -> None:
        """Rebase mean-reversion indicators and positions after a split."""
        if event.kind != CorporateActionKind.STOCK_SPLIT:
            return

        split_factor = event.value
        self.adjust_price_series_for_split(self.price_history, split_factor)
        for item in self.indicators_history:
            for key in ("price", "sma", "std_dev", "upper_band", "lower_band"):
                if item.get(key) is not None:
                    item[key] /= split_factor
        if self.pending_entry is not None:
            for key in ("signal_price", "entry_level", "mean_level"):
                self.pending_entry[key] /= split_factor
        for position in self.positions:
            position["quantity"] *= split_factor
            for key in ("entry_price", "profit_target", "entry_level", "mean_level"):
                position[key] /= split_factor

    def _check_exits(self, timestamp, price, engine):
        """Check for mean reversion exits."""
        for position in self.positions:
            # Exit when price reaches mean or profit target
            if price >= float(position["profit_target"]):
                self.pending_exit_layers.add(int(position["layer"]))

    def _execute_pending_orders(self, timestamp, open_price: float, engine) -> None:
        """Fill completed-bar mean-reversion signals at the next open."""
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
                        "signal": "MEAN_REVERSION_SELL",
                        "reason": (
                            "Mean-reversion exit confirmed on the prior close and filled "
                            f"at the next open after {holding_days} days"
                        ),
                    }
                )
            self.positions = remaining_positions
            self.pending_exit_layers.clear()

        signal = self.pending_entry
        self.pending_entry = None
        if signal is None or len(self.positions) >= self.max_positions:
            return
        available_cash = max(engine.state.cash - self.min_cash_reserve, 0.0)
        cash_to_use = available_cash * self.position_size_pct * signal["position_boost"]
        exec_price = self.execution_price(open_price, "buy", engine)
        quantity = engine.quantity_for_buy_budget(exec_price, cash_to_use)
        layer_id = max((int(item["layer"]) for item in self.positions), default=0) + 1
        if quantity <= 0 or not engine.buy(
            timestamp=timestamp,
            price=exec_price,
            quantity=quantity,
            layer_id=layer_id,
        ):
            return
        profit_target_price = (
            signal["mean_level"]
            if self.use_bollinger
            else signal["mean_level"] * (1 + self.profit_target)
        )
        position = {
            "entry_price": exec_price,
            "quantity": quantity,
            "entry_date": timestamp,
            "profit_target": profit_target_price,
            "entry_level": signal["entry_level"],
            "mean_level": signal["mean_level"],
            "layer": layer_id,
        }
        self.positions.append(position)
        self.trade_count += 1
        strategy_type = "Bollinger Bands" if self.use_bollinger else "Simple MA"
        self.trades.append(
            {
                "timestamp": timestamp,
                "action": "BUY",
                "price": exec_price,
                "quantity": quantity,
                "layer": layer_id,
                "signal": "MEAN_REVERSION_BUY",
                "reason": (
                    f"{strategy_type} signal at {signal['signal_price']:.2f}; "
                    "filled at the next open"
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
            "strategy_name": (
                f"Mean Reversion ({self.ma_period}d " f"{'BB' if self.use_bollinger else 'MA'})"
            ),
            "signals": [],
            "active_positions": len(self.positions),
            "total_trades": self.trade_count,
            "current_sma": 0.0,
            "current_upper_band": 0.0,
            "current_lower_band": 0.0,
            "price_history_length": len(self.price_history),
        }

        if len(self.indicators_history) > 0:
            latest = self.indicators_history[-1]
            signals["current_sma"] = latest["sma"]
            signals["current_upper_band"] = latest["upper_band"]
            signals["current_lower_band"] = latest.get("lower_band")

        return signals

    def reset(self) -> None:
        """Reset strategy state for new backtest."""
        super().reset()
        self.price_history = []
        self.positions = []
        self.trade_count = 0
        self.indicators_history = []
        self.pending_entry = None
        self.pending_exit_layers = set()
