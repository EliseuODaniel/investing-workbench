"""Simple test to validate that non-Martingale strategies work with engine.state interface."""

from datetime import datetime

import pandas as pd
import pytest

from src.engine import BacktestEngine
from src.investing_workbench.domain.market_data import CorporateActionEvent, CorporateActionKind
from src.strategies.breakout import BreakoutStrategy
from src.strategies.buy_and_hold import BuyAndHoldStrategy
from src.strategies.dca_hybrid import DCAHybridStrategy
from src.strategies.dca_simple import SimpleDCAStrategy
from src.strategies.martingale_atr import MartingaleATRStrategy
from src.strategies.martingale_trailing_tp import MartingaleTrailingTPStrategy
from src.strategies.martingale_vol_adj import MartingaleVolatilityStrategy
from src.strategies.mean_reversion import MeanReversionStrategy
from src.strategies.trend_ma_cross import TrendMACrossStrategy


def test_buy_and_hold_with_engine_state():
    """Test that BuyAndHoldStrategy works with engine.state interface."""
    # Create strategy and engine
    strategy = BuyAndHoldStrategy(initial_capital=10000.0)
    engine = BacktestEngine(initial_cash=10000.0)

    # Create sample OHLCV data
    dates = pd.date_range(start="2024-01-01", periods=5, freq="D")
    data = pd.DataFrame(
        {
            "Open": [100.0, 101.0, 102.0, 103.0, 104.0],
            "High": [101.0, 102.0, 103.0, 104.0, 105.0],
            "Low": [99.0, 100.0, 101.0, 102.0, 103.0],
            "Close": [100.0, 101.0, 102.0, 103.0, 104.0],
            "Volume": [1000, 1100, 1200, 1300, 1400],
        },
        index=dates,
    )

    # Process first bar - should buy
    strategy.reset()
    first_bar = data.iloc[0]
    strategy.on_bar(first_bar, engine)

    # Verify that trade was executed
    assert len(engine.state.trades) == 1
    assert engine.state.trades[0].action == "BUY"
    assert engine.state.trades[0].price == 100.0
    assert engine.state.cash < 10000.0  # Cash should be reduced

    # Verify strategy trades recorded
    assert len(strategy.trades) == 1
    assert strategy.trades[0]["action"] == "BUY"


def test_dca_simple_with_engine_state():
    """Test that SimpleDCAStrategy works with engine.state interface."""
    # Create strategy and engine
    strategy = SimpleDCAStrategy(
        initial_capital=10000.0,
        dca_amount=1000.0,
        dca_frequency="daily",
        start_immediately=True,
    )
    engine = BacktestEngine(initial_cash=10000.0)

    # Create sample OHLCV data
    dates = pd.date_range(start="2024-01-01", periods=3, freq="D")
    data = pd.DataFrame(
        {
            "Open": [100.0, 101.0, 102.0],
            "High": [101.0, 102.0, 103.0],
            "Low": [99.0, 100.0, 101.0],
            "Close": [100.0, 101.0, 102.0],
            "Volume": [1000, 1100, 1200],
        },
        index=dates,
    )

    # Process bars - should buy on first day
    strategy.reset()
    for i, (_date, row) in enumerate(data.iterrows()):
        strategy.on_bar(row, engine)
        if i == 0:  # First day should buy
            assert len(engine.state.trades) == 1
            assert engine.state.trades[0].action == "BUY"
            assert engine.state.cash < 10000.0

    # Verify strategy trades recorded
    assert len(strategy.trades) >= 1
    assert strategy.trades[0]["action"] == "BUY"


def test_trend_ma_cross_with_engine_state():
    """Test that TrendMACrossStrategy works with engine.state interface."""
    # Create strategy and engine with enough data for MA calculation
    strategy = TrendMACrossStrategy(
        initial_capital=10000.0,
        short_ma_period=3,
        long_ma_period=5,
    )
    engine = BacktestEngine(initial_cash=10000.0)

    # Create sample OHLCV data with enough points for MA
    dates = pd.date_range(start="2024-01-01", periods=10, freq="D")
    data = pd.DataFrame(
        {
            "Open": [100.0, 101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0, 108.0, 109.0],
            "High": [101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0, 108.0, 109.0, 110.0],
            "Low": [99.0, 100.0, 101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0, 108.0],
            "Close": [100.0, 101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0, 108.0, 109.0],
            "Volume": [1000, 1100, 1200, 1300, 1400, 1500, 1600, 1700, 1800, 1900],
        },
        index=dates,
    )

    # Process bars
    strategy.reset()
    for _date, row in data.iterrows():
        strategy.on_bar(row, engine)

    # Verify that the strategy processed bars without errors
    # (We don't expect trades in this simple upward trend since MA cross may not trigger)
    assert len(strategy.price_history) == 10  # Should have recorded all prices
    assert engine.state.cash <= 10000.0  # Cash might be the same or less if trades occurred


def test_engine_state_properties():
    """Test that BacktestEngine properties work correctly."""
    engine = BacktestEngine(initial_cash=10000.0)

    # Test cash property
    assert engine.cash == 10000.0
    assert engine.state.cash == 10000.0
    assert engine.cash == engine.state.cash

    # Test layers property
    assert engine.layers == []
    assert engine.state.layers == []
    assert engine.layers == engine.state.layers

    # Simulate a trade to test state change
    dates = pd.date_range(start="2024-01-01", periods=1, freq="D")
    data = pd.DataFrame(
        {
            "Open": [100.0],
            "High": [101.0],
            "Low": [99.0],
            "Close": [100.0],
            "Volume": [1000],
        },
        index=dates,
    )

    strategy = BuyAndHoldStrategy(initial_capital=10000.0)
    strategy.reset()

    # Execute a trade
    first_bar = data.iloc[0]
    strategy.on_bar(first_bar, engine)

    # Verify properties are still consistent
    assert engine.cash == engine.state.cash
    assert engine.layers == engine.state.layers


def test_split_rebases_breakout_cached_prices_and_position() -> None:
    strategy = BreakoutStrategy(lookback_period=2)
    strategy.price_history = [98.0, 100.0]
    strategy.highs = [99.0, 102.0]
    strategy.lows = [96.0, 97.0]
    strategy.pending_entry = {
        "signal_date": pd.Timestamp("2024-01-02"),
        "signal_price": 102.0,
        "resistance_level": 100.0,
        "breakout_pct": 0.02,
    }
    strategy.positions = [
        {
            "entry_price": 100.0,
            "quantity": 10.0,
            "entry_date": pd.Timestamp("2024-01-02"),
            "stop_loss": 95.0,
            "highest_price": 110.0,
            "layer": 1,
        }
    ]

    strategy.on_corporate_action(
        CorporateActionEvent(
            kind=CorporateActionKind.STOCK_SPLIT,
            timestamp=datetime(2024, 1, 3),
            value=2.0,
        ),
        BacktestEngine(),
    )

    assert strategy.price_history == [49.0, 50.0]
    assert strategy.pending_entry["signal_price"] == 51.0
    assert strategy.positions[0]["quantity"] == 20.0
    assert strategy.positions[0]["stop_loss"] == 47.5


def test_split_rebases_mean_reversion_indicators_and_position() -> None:
    strategy = MeanReversionStrategy(ma_period=2)
    strategy.price_history = [100.0, 90.0]
    strategy.indicators_history = [
        {
            "timestamp": pd.Timestamp("2024-01-02"),
            "price": 90.0,
            "sma": 95.0,
            "std_dev": 5.0,
            "upper_band": 100.0,
            "lower_band": 90.0,
        }
    ]
    strategy.positions = [
        {
            "entry_price": 90.0,
            "quantity": 10.0,
            "entry_date": pd.Timestamp("2024-01-02"),
            "profit_target": 95.0,
            "entry_level": 90.0,
            "mean_level": 95.0,
            "layer": 1,
        }
    ]

    strategy.on_corporate_action(
        CorporateActionEvent(
            kind=CorporateActionKind.STOCK_SPLIT,
            timestamp=datetime(2024, 1, 3),
            value=2.0,
        ),
        BacktestEngine(),
    )

    assert strategy.price_history == [50.0, 45.0]
    assert strategy.indicators_history[0]["sma"] == 47.5
    assert strategy.positions[0]["quantity"] == 20.0
    assert strategy.positions[0]["profit_target"] == pytest.approx(47.5)


def test_split_rebases_martingale_price_and_atr_state() -> None:
    event = CorporateActionEvent(
        kind=CorporateActionKind.STOCK_SPLIT,
        timestamp=datetime(2024, 1, 3),
        value=2.0,
    )
    engine = BacktestEngine()

    hybrid = DCAHybridStrategy(moving_average_period=2)
    hybrid.price_history = [100.0, 110.0]
    hybrid.on_corporate_action(event, engine)
    assert hybrid.price_history == [50.0, 55.0]

    atr = MartingaleATRStrategy(atr_period=2)
    atr.price_history = [100.0, 102.0]
    atr.high_history = [101.0, 103.0]
    atr.low_history = [99.0, 101.0]
    atr.current_atr = 4.0
    atr.last_buy_price = 100.0
    atr.atr_history = [{"atr": 4.0, "atr_pct": 4.0, "price": 100.0}]
    atr.on_corporate_action(event, engine)
    assert atr.price_history == [50.0, 51.0]
    assert atr.high_history == [50.5, 51.5]
    assert atr.low_history == [49.5, 50.5]
    assert atr.current_atr == 2.0
    assert atr.last_buy_price == 50.0
    assert atr.atr_history[0] == {"atr": 2.0, "atr_pct": 4.0, "price": 50.0}

    volatility = MartingaleVolatilityStrategy()
    volatility.price_history = [100.0, 104.0]
    volatility.current_atr = 6.0
    volatility.on_corporate_action(event, engine)
    assert volatility.price_history == [50.0, 52.0]
    assert volatility.current_atr == 3.0


def test_split_rebases_active_martingale_trailing_stops() -> None:
    strategy = MartingaleTrailingTPStrategy()
    strategy.last_buy_price = 100.0
    strategy.layer_trailing_stops = {1: 115.0, 2: 92.0}

    strategy.on_corporate_action(
        CorporateActionEvent(
            kind=CorporateActionKind.STOCK_SPLIT,
            timestamp=datetime(2024, 1, 3),
            value=2.0,
        ),
        BacktestEngine(),
    )

    assert strategy.last_buy_price == 50.0
    assert strategy.layer_trailing_stops == {1: 57.5, 2: 46.0}
