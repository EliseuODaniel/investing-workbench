"""Martingale strategy with trailing take-profit implementation."""

from typing import Dict, Optional

import pandas as pd

from src.investing_workbench.domain.market_data import CorporateActionEvent, CorporateActionKind

from ..engine import Layer
from .base import MartingaleStrategy


class MartingaleTrailingTPStrategy(MartingaleStrategy):
    """Martingale strategy with trailing take-profit.

    Features:
    - Fixed Martingale entry logic
    - Trailing take-profit for each layer
    - Individual trailing stops per layer
    - LIFO exit with trailing protection
    """

    def __init__(self, trailing_percent: float = 0.05, **kwargs):
        """Initialize trailing take-profit Martingale strategy.

        Args:
            trailing_percent: Trailing stop percentage (e.g., 0.05 = 5%)
            **kwargs: Base Martingale parameters
        """
        super().__init__("Trailing TP Martingale", **kwargs)
        self.trailing_percent = trailing_percent
        self.last_buy_price: Optional[float] = None
        self.layer_trailing_stops: Dict[int, float] = {}  # layer_id -> trailing_stop_price

    def on_corporate_action(self, event: CorporateActionEvent, engine) -> None:
        """Rebase active stop orders before matching the post-split candle."""
        super().on_corporate_action(event, engine)
        if event.kind != CorporateActionKind.STOCK_SPLIT or event.value <= 0:
            return
        self.layer_trailing_stops = {
            layer_id: stop_price / event.value
            for layer_id, stop_price in self.layer_trailing_stops.items()
        }

    def on_bar(self, row: pd.Series, engine) -> None:
        """Process current bar and generate trading signals.

        Args:
            row: Current OHLCV bar
            state: Current backtest state
        """
        open_price = float(row["Open"])
        high_price = float(row["High"])
        low_price = float(row["Low"])
        timestamp = row.name

        # Initial buy if no positions
        if not engine.state.layers:
            self._execute_initial_buy(timestamp, open_price, engine)
            return

        # Stops carried from the prior bar are matched before today's high can
        # move them. This avoids assuming a favorable intrabar high/low order.
        if self._check_trailing_stops(low_price, open_price, timestamp, engine):
            return

        # Today's high updates stop levels only for subsequent bars.
        self._update_trailing_stops(high_price, engine)

        # Check for layer addition (buy signal)
        if self.can_add_layer(engine):
            last_layer = engine.state.layers[-1]
            target_buy_price = self.get_next_buy_price(last_layer.entry_price)
            if low_price <= target_buy_price:
                fill_price = self.limit_fill_price(
                    side="buy", limit_price=target_buy_price, open_price=open_price
                )
                self._execute_layer_buy(timestamp, fill_price, engine)

    def _execute_initial_buy(self, timestamp, price: float, engine) -> None:
        """Execute initial position entry.

        Args:
            timestamp: Trade timestamp
            price: Execution price
            engine: Backtest engine instance
        """
        exec_price = self.execution_price(price, "buy", engine)
        if engine.state.cash >= self.base_bet:
            quantity = self.calculate_position_size(self.base_bet, exec_price)
            if engine.buy(timestamp, exec_price, quantity):
                self.last_buy_price = price

    def _execute_layer_buy(self, timestamp, price: float, engine) -> None:
        """Execute additional layer buy.

        Args:
            timestamp: Trade timestamp
            price: Target buy price
            engine: Backtest engine instance
        """
        current_layers = len(engine.state.layers)
        bet_amount = self.calculate_next_bet_size(current_layers)

        exec_price = self.execution_price(price, "buy", engine)
        if engine.state.cash >= bet_amount:
            quantity = self.calculate_position_size(bet_amount, exec_price)
            if engine.buy(timestamp, exec_price, quantity):
                self.last_buy_price = price

    def _update_trailing_stops(self, high_price: float, engine) -> None:
        """Update trailing stops for all open layers.

        Args:
            high_price: Current bar high price
            engine: Backtest engine instance
        """
        for layer in engine.state.layers:
            activation_price = layer.entry_price * (1 + self.take_profit)
            current_stop = self.layer_trailing_stops.get(layer.layer_id)
            if current_stop is None and high_price < activation_price:
                continue

            # A high observed in this candle can activate or raise the stop,
            # but the new level is eligible only from the following candle.
            trail_price = high_price * (1 - self.trailing_percent)
            self.layer_trailing_stops[layer.layer_id] = max(
                activation_price,
                current_stop or activation_price,
                trail_price,
            )

    def _check_trailing_stops(self, low_price: float, open_price: float, timestamp, engine) -> bool:
        """Check if any trailing stops have been triggered.

        Args:
            low_price: Current bar low price
            timestamp: Trade timestamp
            engine: Backtest engine instance
        """
        # Check layers in reverse order for LIFO
        layers_to_check = list(reversed(engine.state.layers))

        for layer in layers_to_check:
            if layer.layer_id in self.layer_trailing_stops:
                trailing_stop = self.layer_trailing_stops[layer.layer_id]

                # Check if trailing stop was hit
                if low_price <= trailing_stop:
                    raw_fill = self.stop_fill_price(
                        side="sell", stop_price=trailing_stop, open_price=open_price
                    )
                    exec_price = self.execution_price(raw_fill, "sell", engine)
                    self._execute_trailing_sell(timestamp, exec_price, layer, engine)

                    # Remove trailing stop for this layer
                    del self.layer_trailing_stops[layer.layer_id]
                    return True  # Only sell one layer per bar (LIFO)
        return False

    def _execute_trailing_sell(self, timestamp, price: float, layer: Layer, engine) -> None:
        """Execute trailing stop sell.

        Args:
            timestamp: Trade timestamp
            price: Trailing stop execution price
            layer: Layer to sell
            engine: Backtest engine instance
        """
        if engine.sell(timestamp, price, layer.quantity, layer.layer_id):
            # Update last buy price reference
            if len(engine.state.layers) > 0:
                self.last_buy_price = engine.state.layers[-1].entry_price
            else:
                self.last_buy_price = None

    def get_metrics(self) -> dict:
        """Get strategy-specific metrics.

        Returns:
            Dictionary with trailing TP metrics
        """
        base_metrics = super().get_metrics()
        trailing_metrics = {
            "trailing_percent": self.trailing_percent,
            "active_trailing_stops": len(self.layer_trailing_stops),
        }
        base_metrics.update(trailing_metrics)
        return base_metrics
