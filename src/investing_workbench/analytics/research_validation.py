"""Selection-bias diagnostics for strategy research."""

from __future__ import annotations

from itertools import combinations
from math import e
from typing import Any

import numpy as np
import pandas as pd
from scipy.stats import norm

EULER_MASCHERONI = 0.5772156649015329


def expected_maximum_sharpe(sharpe_ratios: list[float]) -> float:
    """Estimate the Sharpe hurdle induced by selecting the best observed trial."""
    trial_count = len(sharpe_ratios)
    if trial_count <= 1:
        return 0.0
    standard_deviation = float(np.std(sharpe_ratios, ddof=1))
    if not np.isfinite(standard_deviation) or standard_deviation == 0.0:
        return 0.0
    first = norm.ppf(1.0 - (1.0 / trial_count))
    second = norm.ppf(1.0 - (1.0 / (trial_count * e)))
    weighted_quantile = (1.0 - EULER_MASCHERONI) * first + EULER_MASCHERONI * second
    return float(standard_deviation * weighted_quantile)


def deflated_sharpe_probability(
    *,
    observed_annual_sharpe: float,
    benchmark_annual_sharpe: float,
    observations: int,
    skewness: float,
    kurtosis: float,
    periods_per_year: float = 252.0,
) -> float | None:
    """Return DSR probability after selection and non-normality adjustments."""
    if observations < 2 or periods_per_year <= 0:
        return None
    scale = float(np.sqrt(periods_per_year))
    observed = observed_annual_sharpe / scale
    benchmark = benchmark_annual_sharpe / scale
    denominator_squared = 1.0 - (skewness * observed) + (((kurtosis - 1.0) / 4.0) * observed**2)
    if denominator_squared <= 0 or not np.isfinite(denominator_squared):
        return None
    statistic = (observed - benchmark) * np.sqrt(observations - 1) / np.sqrt(denominator_squared)
    return float(norm.cdf(statistic))


def probability_of_backtest_overfitting(
    returns: pd.DataFrame,
    *,
    requested_partitions: int = 8,
) -> dict[str, Any]:
    """Estimate PBO with combinatorially symmetric cross-validation (CSCV)."""
    aligned = returns.replace([np.inf, -np.inf], np.nan).dropna(how="any")
    observation_count, strategy_count = aligned.shape
    if strategy_count < 2 or observation_count < 20:
        return _insufficient_pbo(observation_count, strategy_count)

    partition_count = min(requested_partitions, observation_count // 5)
    if partition_count % 2:
        partition_count -= 1
    if partition_count < 4:
        return _insufficient_pbo(observation_count, strategy_count)

    partitions = np.array_split(np.arange(observation_count), partition_count)
    logits: list[float] = []
    selected_oos_ranks: list[float] = []
    half = partition_count // 2
    for train_partition_ids in combinations(range(partition_count), half):
        train_ids = np.concatenate([partitions[index] for index in train_partition_ids])
        test_partition_ids = [
            index for index in range(partition_count) if index not in train_partition_ids
        ]
        test_ids = np.concatenate([partitions[index] for index in test_partition_ids])
        train_sharpes = _sample_sharpes(aligned.iloc[train_ids])
        test_sharpes = _sample_sharpes(aligned.iloc[test_ids])
        selected = train_sharpes.idxmax()
        ascending = test_sharpes.rank(method="average", ascending=True)
        relative_rank = float(ascending[selected] / (strategy_count + 1.0))
        epsilon = float(np.finfo(float).eps)
        relative_rank = min(max(relative_rank, epsilon), 1.0 - epsilon)
        selected_oos_ranks.append(relative_rank)
        logits.append(float(np.log(relative_rank / (1.0 - relative_rank))))

    pbo = float(np.mean(np.asarray(logits) <= 0.0))
    return {
        "status": "estimated",
        "probability": pbo,
        "observation_count": observation_count,
        "strategy_count": strategy_count,
        "partition_count": partition_count,
        "combination_count": len(logits),
        "median_selected_oos_relative_rank": float(np.median(selected_oos_ranks)),
        "logit_median": float(np.median(logits)),
    }


def _insufficient_pbo(observations: int, strategies: int) -> dict[str, Any]:
    return {
        "status": "insufficient_data",
        "probability": None,
        "observation_count": observations,
        "strategy_count": strategies,
        "combination_count": 0,
    }


def _sample_sharpes(frame: pd.DataFrame) -> pd.Series:
    standard_deviation = frame.std(axis=0, ddof=1).replace(0.0, np.nan)
    sharpes = frame.mean(axis=0) / standard_deviation
    return sharpes.replace([np.inf, -np.inf], np.nan).fillna(float("-inf"))
