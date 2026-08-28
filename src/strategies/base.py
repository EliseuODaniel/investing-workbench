"""Base strategy interface for trading strategies."""

from abc import ABC, abstractmethod
from typing import Any, Dict, List, Optional

import pandas as pd

from src.investing_workbench.domain.market_data import CorporateActionEvent, CorporateActionKind


class Strategy(ABC):
    """Abstract base class for trading strategies."""

    def __init__(self, name: str, **kwargs):
        """Initialize strategy with configuration.

        Args:
            name: Strategy name for identification
            **kwargs: Strategy-specific parameters
        """
        self.name = name
        self.config = kwargs

    @abstractmethod
    def on_bar(self, row: pd.Series, engine) -> None:
        """Process a single bar/candle.

        Args:
            row: OHLCV data for current bar
            engine: Backtest engine instance
        """
        pass

    def get_metrics(self) -> Dict[str, Any]:
        """Get strategy-specific metrics.

        Returns:
            Dictionary with strategy metrics
        """
        return {"name": self.name, "config": self.config}

    def on_corporate_action(self, event: CorporateActionEvent, engine) -> None:
        """Receive a normalized corporate action before the current bar is processed.

        The ledger remains the accounting source of truth. Legacy strategies that
        cache quantities or price references override this hook only to keep their
        decision state aligned with the ledger.
        """
        return None

    @staticmethod
    def adjust_price_series_for_split(values: List[float], split_factor: float) -> None:
        """Rebase cached pre-split prices onto the post-split price scale."""
        if split_factor <= 0:
            return
        for index, value in enumerate(values):
            values[index] = float(value) / split_factor

    def execution_price(self, price: float, side: str, engine) -> float:
        """Apply strategy slippage only when the engine has no central model.

        Legacy strategies historically adjusted their requested price while the
        engine could apply slippage again. Central engine assumptions now take
        precedence so a configured cost is never charged twice.
        """
        normalized_side = side.lower()
        if normalized_side not in {"buy", "sell"}:
            raise ValueError("side must be either 'buy' or 'sell'")
        engine_rate = float(getattr(engine, f"{normalized_side}_slippage", 0.0) or 0.0)
        if engine_rate > 0:
            return float(price)
        strategy_rate = float(getattr(self, "slippage", 0.0) or 0.0)
        direction = 1.0 if normalized_side == "buy" else -1.0
        return float(price) * (1.0 + direction * strategy_rate)

    @staticmethod
    def limit_fill_price(*, side: str, limit_price: float, open_price: float) -> float:
        """Return a conservative OHLC fill for a previously known limit."""
        normalized_side = side.lower()
        if normalized_side == "buy":
            return min(float(open_price), float(limit_price))
        if normalized_side == "sell":
            return max(float(open_price), float(limit_price))
        raise ValueError("side must be either 'buy' or 'sell'")

    @staticmethod
    def stop_fill_price(*, side: str, stop_price: float, open_price: float) -> float:
        """Return a gap-aware OHLC fill after a stop is touched."""
        normalized_side = side.lower()
        if normalized_side == "sell":
            return min(float(open_price), float(stop_price))
        if normalized_side == "buy":
            return max(float(open_price), float(stop_price))
        raise ValueError("side must be either 'buy' or 'sell'")


class BaseStrategy(Strategy):
    """Base class for non-Martingale trading strategies with common state management."""

    def __init__(self, name: str, initial_capital: float = 30000.0, **kwargs):
        """Initialize base strategy with common state.

        Args:
            name: Strategy name for identification
            initial_capital: Starting capital amount
            **kwargs: Strategy-specific parameters
        """
        super().__init__(name, **kwargs)
        self.initial_capital = initial_capital

        # Common state for all strategies
        self.trades: List[Dict[str, Any]] = []
        self.price_history: List[float] = []
        self.equity_history: List[Dict[str, Any]] = []
        self.cash_history: List[Dict[str, Any]] = []
        self.position_history: List[Dict[str, Any]] = []

    def add_trade(
        self,
        timestamp,
        action: str,
        price: float,
        quantity: float,
        layer: int = 1,
        signal: str = "",
        reason: str = "",
        pnl: float = 0.0,
    ):
        """Add a trade record.

        Args:
            timestamp: Trade timestamp
            action: 'BUY' or 'SELL'
            price: Trade price
            quantity: Trade quantity
            layer: Layer number
            signal: Signal that triggered the trade
            reason: Reason for the trade
            pnl: Profit/loss for the trade
        """
        trade = {
            "timestamp": timestamp,
            "action": action,
            "price": price,
            "quantity": quantity,
            "layer": layer,
            "signal": signal,
            "reason": reason,
            "pnl": pnl,
        }
        self.trades.append(trade)

    def record_equity_state(self, timestamp, equity: float, cash: float, btc: float):
        """Record current equity state.

        Args:
            timestamp: Current timestamp
            equity: Total portfolio value
            cash: Available cash
            btc: Bitcoin holdings
        """
        self.equity_history.append(
            {"timestamp": timestamp, "equity": equity, "cash": cash, "btc": btc}
        )

    def reset(self):
        """Reset strategy state for new backtest."""
        self.trades = []
        self.price_history = []
        self.equity_history = []
        self.cash_history = []
        self.position_history = []

    def get_metrics(self) -> Dict[str, Any]:
        """Get strategy-specific metrics."""
        return {
            "name": self.name,
            "config": self.config,
            "total_trades": len(self.trades),
            "strategy": self.get_signals(),
        }

    def get_signals(self, data: Optional[pd.DataFrame] = None) -> Dict[str, Any]:
        """Get strategy signals for analysis.

        Args:
            data: Historical price data (optional)

        Returns:
            Dictionary with analysis results
        """
        return {
            "strategy_name": self.name,
            "signals": [],
            "total_trades": len(self.trades),
            "trades": self.trades,
            "price_history_length": len(self.price_history),
        }


class MartingaleStrategy(Strategy):
    """Base class for Martingale-type strategies."""

    def __init__(
        self,
        name: str = "Martingale",
        base_bet: float = 500.0,
        multiplier: float = 2.0,
        drop_step: float = 0.10,
        take_profit: float = 0.15,
        max_layers: int = 10,
        slippage: float = 0.0005,
        **kwargs,
    ):
        """Initialize Martingale strategy.

        Args:
            name: Strategy name
            base_bet: Initial bet amount
            multiplier: Position size multiplier for each layer
            drop_step: Price drop percentage to trigger new layer
            take_profit: Profit target percentage for layer exits
            max_layers: Maximum number of concurrent layers
            slippage: Execution slippage applied to price (as fraction, e.g., 0.0005 = 5 bps)
            **kwargs: Additional parameters
        """
        super().__init__(name, **kwargs)
        self.base_bet = base_bet
        self.multiplier = multiplier
        self.drop_step = drop_step
        self.take_profit = take_profit
        self.max_layers = max_layers
        self.slippage = slippage

    def on_corporate_action(self, event: CorporateActionEvent, engine) -> None:
        """Rebase common cached price references after a stock split."""
        if event.kind != CorporateActionKind.STOCK_SPLIT or event.value <= 0:
            return
        price_history = getattr(self, "price_history", None)
        if isinstance(price_history, list):
            self.adjust_price_series_for_split(price_history, event.value)
        last_buy_price = getattr(self, "last_buy_price", None)
        if last_buy_price is not None:
            self.last_buy_price = float(last_buy_price) / event.value

    def calculate_next_bet_size(self, current_layers: int) -> float:
        """Calculate bet size for next layer.

        Args:
            current_layers: Number of currently open layers

        Returns:
            Bet amount for next layer
        """
        return self.base_bet * (self.multiplier**current_layers)

    def get_next_buy_price(self, last_layer_price: float) -> float:
        """Calculate price target for next layer buy.

        Args:
            last_layer_price: Entry price of last layer

        Returns:
            Target buy price for next layer
        """
        return last_layer_price * (1 - self.drop_step)

    def get_target_sell_price(self, layer_entry_price: float) -> float:
        """Calculate target sell price for a layer.

        Args:
            layer_entry_price: Entry price of the layer

        Returns:
            Target sell price (take profit)
        """
        return layer_entry_price * (1 + self.take_profit)

    def can_add_layer(self, engine) -> bool:
        """Check if new layer can be added.

        Args:
            engine: Backtest engine instance

        Returns:
            True if new layer can be added
        """
        return len(engine.state.layers) < self.max_layers

    def calculate_position_size(self, bet_amount: float, price: float) -> float:
        """Calculate position size in base asset.

        Args:
            bet_amount: Amount to invest in quote currency
            price: Asset price

        Returns:
            Quantity of base asset to buy
        """
        return bet_amount / price
