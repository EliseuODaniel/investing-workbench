"""Analytics layer for backtest metrics and comparisons."""

from .analyzers import (
    DEFAULT_ANALYZERS,
    DrawdownAnalyzer,
    MetricsInput,
    ReturnsAnalyzer,
    RiskAdjustedAnalyzer,
    TradeStatisticsAnalyzer,
)
from .research_validation import (
    deflated_sharpe_probability,
    expected_maximum_sharpe,
    probability_of_backtest_overfitting,
)
from .service import MetricsService

__all__ = [
    "DEFAULT_ANALYZERS",
    "DrawdownAnalyzer",
    "MetricsInput",
    "MetricsService",
    "ReturnsAnalyzer",
    "RiskAdjustedAnalyzer",
    "TradeStatisticsAnalyzer",
    "deflated_sharpe_probability",
    "expected_maximum_sharpe",
    "probability_of_backtest_overfitting",
]
