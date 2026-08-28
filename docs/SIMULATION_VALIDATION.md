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
  the central engine. The default `fixed` cost model preserves earlier behavior. The optional
  `square_root` model adds half-spread and adverse impact proportional to trailing volatility and
  the square root of bar-volume participation, with explicit fallback and impact caps. A legacy
  strategy slippage parameter is ignored when central slippage is already configured, preventing
  double charging.
- The buy-and-hold reference is a total-return portfolio built with the same portfolio ledger as
  the strategies. It invests all initial capital at the first close, adjusts quantity on stock
  splits, credits cash dividends on the ex-date, and reports cash and marked-to-market equity
  separately. Missing intermediate chart dates do not suppress corporate actions.
- Corporate actions are explicit domain events. The engine updates the authoritative ledger and
  notifies stateful strategies so cached quantities, entry prices, indicators, and pending levels
  remain on the same post-split basis.

The production BTC presets use a research execution profile of 0.10% proportional fee and 0.15%
slippage on each side. These are explicit assumptions, not a universal estimate for every broker,
asset, order size, or market regime. A run warns when both costs are zero or when no volume
participation cap is configured.

An observed-fill calibration profile may replace those assumptions. Calibration sorts fills by
timestamp, fits only the first 80%, evaluates the final 20% without refitting, and is rejected
unless it improves mean absolute cost error over a fixed-cost baseline. The profile records the
exact source-fill checksum. This validates a bar-level sensitivity model for the supplied broker,
asset, size, and period; it does not reconstruct an order book or guarantee future costs.

## Market-data assurance

Every strict run can require `point_in_time` or `authoritative_point_in_time`. A sidecar manifest
must match the exact dataset checksum, asset, bar interval, coverage, revision policy,
survivorship policy, and observation-availability timestamps. An authoritative receipt must also
reference the original official archive or an identified licensed-vendor delivery whose checksum
still verifies. Failure occurs before strategy execution.

`iwb datasets import-cotahist` imports one ticker from an original B3 COTAHIST ZIP without
extracting it, persists exact OHLCV observations plus availability evidence, and writes an
authoritative manifest. COTAHIST prices are raw: without point-in-time corporate-action events,
the importer explicitly records that the data alone is insufficient for complete economic
returns.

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
closed trades. Closed PnL is normalized to return on pre-trade equity before resampling, so the
distribution is invariant to the nominal starting-capital scale. Results with fewer than 30 closed
trades carry a small-sample warning.

The retirement withdrawal study uses 5,000 reproducible monthly paths and standardized Student-t
shocks with five degrees of freedom. It is conditioned on historically estimated return and
volatility. It does not predict future distributions and does not model every tax, fee, liquidity,
or regime change. The implementation advances the 5,000 balances as vectorized monthly steps with
an explicit PCG64 generator and stable per-instrument seed; numerical-anchor tests fix the current
generator/method contract and detect future drift.

### Statistical diagnostics

Backtests expose return observation count, skewness, kurtosis, and a skew/kurtosis-aware
probabilistic Sharpe ratio. Every optimization persists an ordered ledger of planned, attempted,
completed, and failed trials with timestamps and input fingerprints. It calculates the Deflated
Sharpe Ratio (DSR) selection hurdle across the complete search and estimates Probability of
Backtest Overfitting (PBO) with combinatorially symmetric cross-validation over aligned trial
returns. PBO explicitly reports `insufficient_data` when fewer than two complete variants or 20
aligned observations exist. Bonferroni confidence remains as a conservative compatibility metric.

These controls reduce false confidence but do not turn an in-sample search into confirmatory
evidence. A separate untouched out-of-sample or live reconciliation period is still required.

## Reproducibility

New core runs persist the exact market dataframe as `data_snapshot.parquet`, the fully resolved
configuration, code/dependency provenance, the selected 24/7 or BVMF calendar, and coverage gaps.
Pairs runs persist one snapshot and fingerprint per ticker. Bundles are atomically published once;
an `integrity.json` SHA-256 receipt makes later mutation detectable. This protects reproducibility,
but does not certify the upstream vendor's historical corrections as economically correct.

The market-data cache identity includes source and interval. A cache created for a different
ticker or timeframe is rejected instead of being silently reused. Metadata-less legacy caches are
accepted only for daily compatibility and remain unverified unless a manifest is supplied.

Daily cache coverage is evaluated against the exchange calendar with the provider's exclusive-end
date semantics. A request beginning on a holiday no longer invalidates a cache whose first row is
the next real session. Live-ended requests tolerate at most one unpublished session. If a refresh
fails, an existing cache may be used for at most five missing sessions, only when it still covers
the requested start; the response records a warning with its observed end date and missing-session
count. `force_download=true` never falls back to stale data.

Publication lag is source-specific rather than a generic freshness waiver. Daily SELIC accepts
one current B3 session, monthly IPCA accepts the not-yet-published current month when the previous
month exists, and public CDI/index quotes accept at most two current B3 sessions. These cases are
returned with source, observed end, missing count, and unit (`pregão` or `mês`) so the UI can warn
without repeatedly requesting data that the provider does not yet have. Historical requests keep
zero publication-lag tolerance.

Refreshes are single-flight per cache path inside the local process and publish Parquet plus
identity metadata through atomic replacement. This prevents duplicate downloads and partially
written files under concurrent comparisons. Optional benchmarks are isolated: an unavailable
benchmark is omitted with a warning instead of invalidating otherwise usable investment results.
Portfolio components may explicitly accept a leading inception gap, while directly selected
assets retain strict-start validation.

Yahoo currently returns almost empty histories for the low-liquidity BDRs BQUA39 and BKXI39 even
though official B3 documents identify their underlying ETFs as QUAL and KXI. When fewer than five
listed observations are available for a comparison of at least 20 weekdays, the investment loader
uses adjusted underlying-ETF price multiplied by USD/BRL. The response records the two source
tickers and listed observation count, and warns that this economic-exposure proxy does not
reproduce BDR liquidity, bid/ask spread, or premium/discount. A sufficiently populated BDR series
always takes precedence.

These policies follow the bounded `stale-if-error` availability pattern from
[RFC 5861](https://datatracker.ietf.org/doc/html/rfc5861), while expected sessions come from the
versioned exchange calendar and can be reconciled with the official
[B3 trading calendar](https://www.b3.com.br/en_us/solutions/platforms/puma-trading-system/for-members-and-traders/trading-calendar/holidays/).

## Research-promotion gate

Every new run persists `iwb.research-readiness.v1`. The report distinguishes `exploratory`,
`controlled_backtest`, and `calibrated_backtest` evidence using point-in-time data, bounded
liquidity, complete-return/corporate-action evidence, variable execution costs, and observed-fill
calibration. `promotion_allowed` and
`execution_grade` remain false until an independently sealed strategy holdout and forward
paper/live reconciliation receipt exist. The UI shows the compact level; detailed blockers stay
behind a tooltip and in the persisted artifact.

## Artifact compatibility

Persisted runs without the current methodology version are reported as `legacy_unverified`. They
must be rerun before comparison with current results. The response and manifest record the
methodology version and execution policy so a result can be audited later.

## What is validated

Automated tests cover deterministic breakout timing, gap-aware limit fills, ambiguous-candle
handling, fixed and square-root cost application, fill-calibration holdout, strict temporal-data
receipts, B3 COTAHIST import, cross-interval cache rejection, split-adjusted strategy state,
dividend/split total-return
benchmarks, calendar-aware cache boundaries, bounded stale-if-error behavior, concurrent
single-flight refreshes, parallel refreshes for unrelated keys, corrupted-cache recovery,
underlying-plus-FX BDR fallback, benchmark isolation, vectorized Monte Carlo numerical anchors,
API capacity rejection, walk-forward cost parity, moving-block resampling,
risk metrics, optimization
trial-ledger/DSR/PBO diagnostics, run persistence/integrity, and legacy invalidation. The normal
delivery gates are:

```bash
uv run pytest -q
uv run ruff check src/api src/investing_workbench tests
uv run python -m black --check src/api src/investing_workbench tests
uv run mypy src/investing_workbench
cd frontend && npm run lint && npm test -- --run && npm run build
```

## Residual limits

- The authoritative importer currently covers original B3 COTAHIST quotations, not a complete
  point-in-time corporate-action tape or survivorship-free universe for every instrument.
- The BQUA39/BKXI39 underlying-plus-FX fallback estimates economic exposure, not executable BDR
  prices; it omits local spread, premium/discount, liquidity, custody effects, and tracking noise.
- OHLCV bars at any interval do not reveal event order inside a bar, queue position, spread path,
  hidden liquidity, or full order-book impact. The square-root model is sensitivity analysis.
- Default liquidity remains unbounded unless `max_volume_participation` is configured; the
  readiness report flags this explicitly.
- Cost presets are assumptions unless the run references an observed-fill calibration receipt.
- Tax and product rules are intentionally partial and didactic; they require current legal and
  product validation before a real decision.
- No independent sealed strategy holdout or live paper-trading reconciliation receipt has been
  completed. The promotion gate therefore keeps results non-execution-grade and non-decision-grade.

Use sensitivity analysis across costs, dates, universes, and parameters. Treat a result as useful
only when its conclusion survives those changes and remains credible out of sample.
