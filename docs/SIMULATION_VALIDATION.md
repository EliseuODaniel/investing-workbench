# Simulation Methodology and Validation

This document is the source of truth for interpreting Investing Workbench simulations. The
platform is suitable for didactic research and reproducible comparisons. It is not a broker
execution emulator, a price forecast, or an investment recommendation.

## Current methodology

New persisted backtests use methodology version `causal-execution-v2` and execution policy
`next_open_for_close_signals_and_gap_aware_limits`.

- Indicators and resistance/support levels use only information available when the signal is
  formed. Breakout resistance excludes the candle that is being tested.
- A signal that requires the completed candle close is queued and can execute only at the next
  candle open.
- A limit or stop level known before a candle starts may be matched against that candle's range.
  The fill uses the target price, or the candle open when a gap makes that price more conservative.
- If one candle touches mutually exclusive buy and sell targets and intrabar order is unknown, the
  strategy accepts only one conservative event. It never assumes a favorable round trip.
- Scheduled contributions and unconditional initial allocations execute at the candle open.
- Fees, fixed costs, slippage, liquidity caps, partial fills, and rejected orders are applied by
  the central engine. A legacy strategy slippage parameter is ignored when central slippage is
  already configured, preventing double charging.

The production BTC presets use a research execution profile of 0.10% proportional fee and 0.15%
slippage on each side. These are explicit assumptions, not a universal estimate for every broker,
asset, order size, or market regime. A run warns when both costs are zero or when no volume
participation cap is configured.

## Robustness workflows

### Walk-forward

Every rolling window applies the same complete execution contract in training and testing,
including fixed fees, asymmetric slippage, volume participation, partial fills, and minimum fill
quantity. When several candidates exist, the strategy is selected from training Sharpe and its
out-of-sample test result is identified explicitly. A single unchanged strategy is labeled
`rolling_fixed_parameter_oos`; it checks behavior across time but is not parameter optimization.

### Monte Carlo

Trade-resampling Monte Carlo defaults to a circular moving-block bootstrap. It samples contiguous
blocks instead of treating every trade as independent, preserving short-range order dependence.
The block size is configurable and defaults to approximately the square root of the number of
closed trades. Results with fewer than 30 closed trades carry a small-sample warning.

The retirement withdrawal study uses 5,000 reproducible monthly paths and standardized Student-t
shocks with five degrees of freedom. It is conditioned on historically estimated return and
volatility. It does not predict future distributions and does not model every tax, fee, liquidity,
or regime change.

### Statistical diagnostics

Backtests expose return observation count, skewness, kurtosis, and a skew/kurtosis-aware
probabilistic Sharpe ratio. Optimization trials also expose a Bonferroni-adjusted Sharpe confidence
and warn when the best result does not reach 95% after accounting for the number of trials.

These controls reduce false confidence but do not constitute a full Deflated Sharpe Ratio or
Probability of Backtest Overfitting implementation. Optimization remains exploratory evidence.

## Artifact compatibility

Persisted runs without the current methodology version are reported as `legacy_unverified`. They
must be rerun before comparison with current results. The response and manifest record the
methodology version and execution policy so a result can be audited later.

## What is validated

Automated tests cover deterministic breakout timing, gap-aware limit fills, ambiguous-candle
handling, cost/slippage application, walk-forward cost parity, moving-block resampling, risk
metrics, optimization confidence adjustment, run persistence, and legacy invalidation. The normal
delivery gates are:

```bash
uv run pytest -q
uv run ruff check src/api src/investing_workbench tests
uv run python -m black --check src/api src/investing_workbench tests
uv run mypy src/investing_workbench
cd frontend && npm run lint && npm test -- --run && npm run build
```

## Residual limits

- Historical listed-asset data is not an exchange-authoritative point-in-time tape for every
  instrument. Data quality and survivorship depend on the selected dataset.
- Daily OHLCV bars do not reveal intrabar event order, queue position, spread path, or market
  impact. Conservative rules reduce optimism but cannot reconstruct them.
- Default liquidity is unbounded unless `max_volume_participation` is configured.
- Cost presets have not been calibrated against the user's broker statements or live fills.
- Tax and product rules are intentionally partial and didactic; they require current legal and
  product validation before a real decision.
- No independent live paper-trading reconciliation has been completed. Results are therefore
  research-grade, not execution-grade or decision-grade.

Use sensitivity analysis across costs, dates, universes, and parameters. Treat a result as useful
only when its conclusion survives those changes and remains credible out of sample.
