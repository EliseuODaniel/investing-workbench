# Project Status And Direction

Last updated: `2026-08-28`

## Executive Read

Investing Workbench is now past the "make the repo usable" stage. The current codebase is a working local-first investment comparison and research platform with a much stronger foundation than the older docs suggest.

The 2026-08-28 reliability cycle closed the largest platform-level gaps identified in the
architecture review: truthful corporate-action accounting, exchange-aware calendars,
immutable evidence bundles, crash-safe background jobs, explicit dependency boundaries,
versioned API/browser contracts, complete optimization trial evidence, normalized Monte
Carlo sampling, local security controls, low-cardinality observability, and a one-command
web distribution path.

The product center has shifted. The most important surface is now `Investimentos`: a didactic workspace for comparing real B3-oriented investment alternatives, fixed-income studies, guided portfolios, and benchmark outcomes under the same cash-flow assumptions. The original backtesting engine, pairs trading lab, optimization, walk-forward, Monte Carlo, datasets, and research workspaces remain valuable, but they should behave like research labs around the main investor-facing experience.

## Current State

- Git is consolidated on `main`, with `origin/main` as the only remote branch.
- Backend uses Python 3.12, `uv`, FastAPI, and the service-oriented `src/investing_workbench/` architecture.
- Frontend uses React, TypeScript, Vite, typed API hooks, feature components, and shared chart utilities.
- The legacy `src/` runtime still exists for compatibility; new behavior should continue moving into `src/investing_workbench/`.
- The compatibility package `src/bitcoin_martingale/` remains only to avoid breaking legacy imports.
- Downloaded datasets, fixed-income caches, local research workspaces, and pairs artifacts are local runtime artifacts, not product source.

## Shipped Capabilities

- Complete task-oriented CLI through `iwb`/`investing-workbench`, with hierarchical discovery,
  compatibility aliases, investment comparisons/rankings, backtests, datasets, research,
  allocation, pairs workflows, workers, and structured exports.
- Local `iwb-mcp` server for LLM clients, with ten typed high-level tools, six explicit evidence
  resources/templates, bounded model-facing results, strict path/input controls, and idempotent
  asynchronous backtest submission over `stdio`.
- Didactic investment comparisons across B3 stocks, ETFs, FIIs, international exposure through B3, fixed-income proxies, CDI/SELIC, Tesouro Direto studies, IDkA studies, and NTN-B ETFs.
- Fixed-income study modes for index-duration studies and retail Tesouro Direto simulations with gross, net, and real return metrics.
- Interactive investment charts with visual date filtering, rebasing from a selected date, legend focus/hide behavior, and nearest-line tooltips.
- Methodology-aware result panels explaining evidence types, assumptions, caveats, fixed-income decision tradeoffs, and objective-based winners.
- Portfolio/objective interpretation that reframes the same comparison around final wealth, real return, drawdown, volatility, fixed-income role, and allocation comparison.
- Decision-profile scoring for objective, horizon, liquidity, mark-to-market tolerance, tax view, and monthly income target.
- Scenario cards for income capacity, retirement purchasing power, capital preservation, and wealth accumulation.
- Persisted backtests, async jobs, run history, comparison, reports, exports, and reproducibility metadata.
- B3 pairs trading research with universe resolution, screeners, batch backtests, borrow snapshots, diagnostics, and persisted artifacts.
- Optimization, walk-forward validation, Monte Carlo robustness, dataset management, saved research workspaces, and allocation planning.
- QuantBrasil-inspired market explorer/rankings/screeners in `Investimentos`.
- Backend-backed custom portfolios, Pairs radar, strategy setup radar, and setup execution history.
- `Simular` strategy catalog with editable setup drafts, execution planning, direct `/backtest` execution, backend setup scoring, compact result reopening, and direct handoff to `Avancado > Pairs B3`.
- Novice-first primary UX with named comparison steps, help on demand, three
  recommended studies, compact task surfaces and stable setup/result URLs.
- Decision-oriented investment charts for wealth, risk versus real return and
  drawdown, plus a P5–P95 Monte Carlo interval view with accessible data tables.
- Immutable core and pairs run bundles with exact Parquet input snapshots, SHA-256
  integrity manifests, configuration fingerprints, calendar coverage, and environment
  provenance.
- Transactional SQLite/WAL job orchestration with idempotent submission, leases,
  fencing tokens, bounded retries, cancellation, and multi-worker recovery.
- Complete optimization trial ledgers with selection-aware Sharpe diagnostics and CSCV
  probability-of-backtest-overfitting diagnostics when the sample is sufficient.
- OpenAPI drift enforcement, generated TypeScript contracts, generated client primitives,
  and schema-versioned browser persistence with safe migration/fallback behavior.
- Local-only API defaults, trusted hosts, real body-size and expensive-work concurrency
  limits, request correlation, structured logs, and process-local operational metrics.
- A single-process production path through `iwb system serve` and `make start`, serving
  the built SPA and API from the same loopback origin with deep-link fallback.

## Architecture Assessment

The migration to `src/investing_workbench/` is real, not just decorative. API, CLI, and MCP
entrypoints share one explicit service composition root, and the application/domain/infrastructure
split is visible across runs, datasets, experiments, pairs trading, allocation, and investments.

The main architecture pressure is now concentrated in backend investment
composition and in the remaining large, feature-specific frontend panels:

- `frontend/src/components/InvestmentsWorkspace.tsx` now orchestrates a two-level guided flow. Organizer and product-data administration are independent lazy advanced tools, setup navigation is extracted, and result composition is grouped; further splits should target individual review/result panels instead of reintroducing nested product surfaces.
- `src/investing_workbench/application/investments/service.py` is now the backend product logic hotspot. It carries too much data loading, simulation, fixed-income methodology, ranking, summary, and narrative work in one file.
- `src/investing_workbench/application/investments/narratives.py` now owns the first slice of methodology, decision, and objective narrative payloads.
- `src/investing_workbench/application/investments/decision_profile.py` normalizes investor profile inputs for didactic guidance.
- `frontend/src/components/investments/` now owns the first extracted result panels for methodology and decision support.
- `frontend/src/components/StrategyCatalogPanel.tsx` is now the main `Simular` setup-radar surface.
- `src/investing_workbench/application/backtests/strategy_catalog.py` owns strategy catalog metadata and setup-plan generation.
- `src/investing_workbench/application/investment_workspaces/service.py` now persists reusable portfolios, Pairs radar, strategy radar, setup run summaries, and setup scores.

That is a good sign in a way: the pressure has moved from "the app is not wired" to "the flagship feature is important enough to deserve proper internal boundaries."

## Product Direction

The strongest direction is:

**Investing Workbench should help a person understand what they would have earned, why, under which assumptions, and whether that conclusion is robust enough to matter.**

The user experience goal is:

**Keep the main product didactic, simple, and calm: each screen should answer one investor question clearly, hide technical density until needed, and make caveats visible without overwhelming the user.**

This means the next improvements should prioritize:

- explanation quality over adding more tickers
- investable-product comparisons over abstract index winners
- real return, taxes, liquidity, drawdown, and horizon over nominal winner tables
- portfolios and goals over isolated asset rankings
- reproducible research artifacts over one-off screen outputs
- progressive disclosure, readable language, and low-friction chart interaction over dense control panels

## Recommended Near-Term Sequence

1. Expand the new authoritative B3 COTAHIST receipt pipeline to survivorship-free universes and
   point-in-time corporate actions. Exact source authority still depends on the selected dataset.
2. Supply the new explicit promotion gate with independently sealed strategy holdouts and
   forward paper/broker reconciliation receipts.
3. Continue incremental decomposition of the Investments frontend and backend hotspots,
   moving one cohesive behavior at a time behind explicit application contracts.
4. Migrate remaining hand-written, non-critical frontend calls onto the generated API
   client and introduce deliberate contract-version negotiation before a breaking API.
5. Add a reverse-proxy deployment profile and multi-user authorization only if the product moves
   beyond its current single-user boundary; authenticated TLS remote access is now available.
6. Benchmark large datasets and searches, then introduce a bounded process pool or durable
   external queue only where measurements show the current threaded local runtime is
   insufficient.
7. Keep deepening fees, taxes, liquidity, portfolio cash flows and fixed-income product
   equivalence where authoritative data supports the extra precision.

## Risks To Watch

- Product sprawl: the app can become hard to read if labs, backtests, investment comparison, and research workflows all compete for primary attention.
- Methodology confusion: IDkA, NTN-B ETFs, Tesouro Direto titles, CDI, SELIC, proxies, and market tickers must be explained as different kinds of evidence.
- Over-ranking: a historical winner should not be framed as an automatic current recommendation.
- File-size drift: the current investment frontend and backend service are already beyond their ideal size.
- Documentation drift: several older docs still describe the repository as a crypto/martingale-first research system.
- False certainty: exact snapshots and stronger diagnostics improve auditability, but bar
  simulations still do not reconstruct an order book or future performance; the readiness gate
  makes that boundary machine-readable.
- Remote exposure: the built-in server remains loopback-first. Its opt-in remote mode requires
  TLS, exact hosts and authentication, but it is not a multi-user authorization platform.

## What Not To Do Next

- Do not add live trading or broker execution until the research and investment-comparison core is clearer.
- Do not add a large number of new assets without improving assumptions, validation, and methodology labels.
- Do not rewrite the legacy runtime in one pass; keep migration incremental.
- Do not turn `Investimentos` into a dense quant lab. Keep advanced controls available, but tucked away.
- Do not make the user read methodology docs before the UI itself makes the result understandable.

## Practical Next Milestones

- M1: truthful docs, repo-local skills, and active planning aligned with current code.
- M2: modular Investments frontend and backend boundaries.
- M3: methodology-aware fixed-income explanations and product equivalence comparisons.
- M4: portfolio, goal, and retirement scenarios.
- M5: unified research lineage and stronger data-governance diagnostics across investment and strategy workflows.
