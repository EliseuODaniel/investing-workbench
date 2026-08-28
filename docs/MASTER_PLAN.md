# Master Plan

Last updated: `2026-08-28`

## Purpose

This document is the execution guide for the next product cycle.

It translates the current repository state into a practical plan to evolve the system from a strong backtesting application into a complete, reproducible, robust investment comparison and quantitative research platform.

It is intentionally more operational than `ROADMAP.md` and more current than older planning notes. Use it as the default planning reference for architecture, product direction, and implementation sequencing.

## Current State

The repository is already in a strong delivery state:

- backend tests, lint, type checks, frontend tests, frontend lint, frontend build, and frontend audit are passing
- persisted runs, optimizations, walk-forward validations, Monte Carlo analyses, and dataset workflows already exist
- the repository has a usable application service layer in `src/investing_workbench/`
- the legacy runtime in `src/` still carries part of the operational surface
- the frontend provides a functional research workspace and a didactic `Investimentos` workspace
- the current largest product hotspots are `frontend/src/components/InvestmentsWorkspace.tsx` and `src/investing_workbench/application/investments/service.py`

The 2026-08-28 reliability cycle completed the planned platform foundations for immutable
evidence, transactional job orchestration, calendar-aware provenance, quantitative
selection diagnostics, explicit architecture boundaries, versioned contracts, local
security/observability, and single-process distribution.

The remaining gaps are evidence and product-maturity gaps rather than missing platform
plumbing: authoritative point-in-time data, untouched out-of-sample/forward validation,
measured decomposition of the remaining hotspots, and a supported authenticated deployment
model if the application ever moves beyond loopback-first use.

## North Star

Build a local-first investment comparison and quantitative research platform that is:

- reproducible: every experiment, dataset, config, and artifact can be traced and reopened
- robust: research results are stress-tested and operationally reliable
- useful: the system helps users decide what to trust, not just what performed best historically
- extensible: new datasets, strategies, analyzers, and workflows can be added cleanly
- practical: the product stays usable for solo research and small teams without cloud dependence
- didactic: the main product explains investment results in plain language before exposing advanced detail

## Product Positioning

The target is not to become a generic broker platform, recommendation engine, or a clone of QuantConnect.

The target is to become a focused system for didactic investment comparison, B3-oriented portfolio analysis, and benchmark-aware strategy research with strong reproducibility, strong experiment lineage, and an unusually good interpretation layer.

The differentiators should be:

- local-first execution with persisted artifacts
- research workflows that are understandable and auditable
- investment comparisons that explain methodology and assumptions before implying conclusions
- simple investor-facing workflows with progressive disclosure instead of dense default screens
- quantitative robustness checks built into the normal workflow
- strong dataset governance and provenance
- didactic reporting for learning and review

## Planning Principles

- Preserve current user-visible behavior unless intentionally changing it.
- Prefer incremental refactors over large rewrites.
- Route new behavior through `src/investing_workbench/`, not deeper into legacy entrypoints.
- Treat datasets, runs, and research jobs as first-class persisted entities.
- Prefer explicit contracts and artifact schemas over implicit conventions.
- Keep API, CLI, and frontend thin. Business logic belongs in application and domain layers.
- Every material behavior change should ship with tests and updated documentation.
- User-facing changes should improve comprehension, reduce unnecessary visible complexity, or clearly justify any added complexity.

## Strategic Workstreams

### 1. Architecture Consolidation

Reduce dependence on legacy runtime modules and complete the migration path into `src/investing_workbench/`.

### 2. Research Kernel

Unify runs, optimization jobs, walk-forward jobs, Monte Carlo jobs, and dataset metadata under a coherent experiment model.

### 3. Investment And Quantitative Realism

Improve investment methodology, execution realism, portfolio modeling, tax/fee treatment, transaction cost modeling, and robustness diagnostics.

### 4. Investment And Research UX

Turn the current frontend into a more navigable product with `Investimentos` as the simple investor-facing path and advanced research workflows behind clearer sections.

### 5. Data Governance

Treat datasets as governed assets with provenance, validation, policies, refresh behavior, and quality signals.

### 6. Operational Maturity

Support long-running background jobs, progress updates, and stronger observability.

## Execution Phases

## Phase 0: Truth, Contracts, and Baseline

### Goal

Make the repository self-consistent before major expansion.

### Why this comes first

The codebase is healthier than the docs currently suggest. If the team does not align on reality first, future work will compound confusion.

### Deliverables

- sync `README.md`, `docs/DEVELOPER_GUIDE.md`, `docs/ROADMAP.md`, `docs/FINAL_STATUS.md`, and `docs/EVOLUTION_V2.md`
- keep `docs/PROJECT_STATUS_AND_DIRECTION.md` as the concise status and direction snapshot
- document current architecture truthfully, including what is already shipped
- define the official baseline validation matrix
- define stable API, artifact, and service contracts for core workflows
- identify which legacy modules remain transitional and which remain intentionally public

### Acceptance Criteria

- no major docs contradict the current codebase
- Python version requirements are consistent across docs and config
- every primary workflow has an identified owner path and validation command
- a new contributor can understand what is shipped, what is legacy, and what is backlog without reading multiple conflicting docs

### Target Files

- `README.md`
- `docs/DEVELOPER_GUIDE.md`
- `docs/ROADMAP.md`
- `docs/FINAL_STATUS.md`
- `docs/EVOLUTION_V2.md`
- `docs/API_REFERENCE.md`

## Phase 1: Entry Point Decomposition

### Goal

Reduce the size and responsibility of the current orchestration hotspots.

### Motivation

The current coordination points to keep thinning are:

- `src/cli.py`
- `src/api/main.py`
- `frontend/src/App.tsx`
- `frontend/src/components/InvestmentsWorkspace.tsx`
- `src/investing_workbench/application/investments/service.py`

These files are not broken, but the two Investments files are now carrying the most active product weight.

### Deliverables

- split FastAPI routes into domain routers
- move API request-to-service translation closer to interface adapters
- replace the placeholder next-generation CLI with a real command surface in `src/investing_workbench/interfaces/cli/`
- reduce `src/cli.py` to compatibility delegation or remove it once safe
- split frontend app orchestration into feature-specific shells and route-like sections
- define a clear frontend module boundary for:
  - investment comparison setup, review, result reading, and chart interactions
  - backtest execution
  - run history and comparison
  - optimization
  - walk-forward
  - Monte Carlo
  - datasets
  - interpretation

### Acceptance Criteria

- `src/api/main.py` becomes an assembly point, not a dense endpoint file
- `src/cli.py` no longer contains most workflow logic
- `frontend/src/App.tsx` becomes substantially smaller and focused on shell composition
- `InvestmentsWorkspace.tsx` and `application/investments/service.py` become composed feature modules instead of long all-in-one coordinators
- tests continue to validate all public behavior

## Phase 2: Research Kernel and Experiment Registry

### Goal

Introduce a unified model for persisted research work.

### Desired Capability

A run, optimization job, walk-forward job, and Monte Carlo job should feel like related experiment records, not separate islands.

### Deliverables

- define a shared experiment metadata model
- standardize manifest structure across workflows
- add lineage links between:
  - datasets
  - configs
  - runs
  - optimization trials
  - walk-forward windows
  - Monte Carlo analyses
- support experiment tags, notes, status, and provenance
- build list/filter/query support across experiment types
- normalize artifact directories and machine-readable summaries

### Acceptance Criteria

- users can trace a result from summary back to inputs and artifacts
- related workflows can be compared through shared identifiers and lineage
- artifact layouts are consistent enough for tooling and exports

## Phase 3: Investment And Quantitative Realism Upgrade

### Goal

Make research outputs more trustworthy and decision-relevant.

### Deliverables

- methodology-aware investment comparisons that distinguish indexes, investable ETFs, Tesouro Direto studies, cash proxies, and market tickers
- explicit tax, fee, inflation, income, liquidity, and horizon assumptions in investment results
- pluggable fee and slippage models
- support for partial fills and more realistic order assumptions
- richer benchmark alignment and portfolio-aware comparisons
- regime breakdown analysis
- sensitivity and stability analysis
- stronger risk metrics and warning surfaces
- clearer separation between in-sample excellence and out-of-sample robustness

Status note:

- the core engine already supports configurable fee/slippage inputs and partial-fill execution with liquidity caps
- investment comparisons now expose a first methodology/decision/objective narrative layer through backend payloads and extracted frontend panels
- corporate actions, total-return benchmarks, calendar coverage, normalized Monte Carlo,
  complete trial evidence, DSR, and CSCV/PBO diagnostics are implemented
- the remaining work is centered on upstream point-in-time data, untouched holdouts and
  higher-resolution execution evidence

### Acceptance Criteria

- execution assumptions are explicit and configurable
- reports explain not just returns, but fragility and sensitivity
- investment results explain not just historical winners, but whether the result is investable, comparable, and horizon-appropriate
- users can tell whether a result is robust or merely curve-fit

## Phase 4: Optimization and Validation Maturity

### Goal

Expand the system from deterministic workflow execution into a more powerful research engine.

### Deliverables

- support more advanced search strategies beyond grid and random
- evaluate Optuna integration for adaptive search and pruning
- add constraint-aware and multi-objective ranking
- add trial early stopping where safe
- improve walk-forward result aggregation and ranking
- improve Monte Carlo result interpretation and warning logic
- support resumable or restartable research jobs

### Acceptance Criteria

- large search spaces remain tractable
- research jobs produce clearer rankings and caveats, not just raw score tables
- long-running jobs can be inspected and resumed safely

## Phase 5: Data Governance and Automation

### Goal

Make datasets reliable enough to serve as durable research inputs.

### Deliverables

- richer dataset quality scoring
- schema validation and anomaly checks
- more explicit provenance and event histories
- scheduled refresh support
- optional background workers for due refresh jobs
- operator-facing refresh diagnostics and notifications
- stronger benchmark and multi-asset dataset support

### Acceptance Criteria

- users can trust what dataset was used and how it was produced
- refreshes are operationally manageable
- dataset quality problems become visible before they damage research conclusions

## Phase 6: Investment And Research Workspace UX

### Goal

Turn the current functional UI into a more deliberate investment and research workspace.

### Deliverables

- move from a mostly single-shell composition into feature-led navigation
- make `Investimentos` the clearest path for non-technical investment comparison
- make each default screen answer one practical investor question before exposing technical controls
- unify cross-workflow comparison views
- add saved research views and comparison presets
- add better narrative summaries and interpretation flows
- add richer dashboard storytelling for robustness, ranking, and benchmark context
- improve onboarding and glossary-driven explanation

### Acceptance Criteria

- the UI helps a user decide what to inspect next
- `Investimentos` helps a user understand result assumptions without becoming a dense quant terminal
- first-time users can complete a useful comparison without understanding the internal data methodology first
- the system explains why a strategy is risky, fragile, or convincing
- users can move naturally from backtest to validation to interpretation

## Phase 7: Operational and Optional Live Layer

### Goal

Prepare the platform for longer-running and more operational usage patterns without forcing a premature live-trading pivot.

### Deliverables

- background job runner abstraction
- progress streaming or polling improvements
- structured job states and failure diagnostics
- observability for long-running workflows
- optional paper-trading and replay architecture investigation
- optional exchange or broker adapter design only after paper-trading foundations are stable

### Acceptance Criteria

- the system handles heavy research jobs without blocking the user experience
- failures are visible, inspectable, and recoverable
- optional live or paper capabilities remain isolated from core research flows

## Phase Gates

Advance only when the following gates hold:

- the baseline validation suite stays green
- public workflow contracts remain stable or intentionally versioned
- docs are updated in the same phase as code changes
- artifacts remain reproducible
- migrations are incremental and reviewable

## Quality Bar By Workstream

### Backend

- new orchestration belongs in application services
- domain models must not become serializer dumping grounds
- persistence formats should be explicit and testable
- all behavior-changing work ships with tests

### Frontend

- features should own their hooks, view logic, and local helpers
- the app shell should coordinate, not implement feature behavior
- comparisons and narratives should be understandable at first scan

### Data and Research

- dataset fingerprints, provenance, and validation signals are mandatory
- no optimization or validation workflow should exist without persisted artifacts
- robustness messaging should surface uncertainty, not overstate confidence

## Metrics For Success

Track the following repository and product health metrics:

- number of workflows routed through `src/investing_workbench/` instead of legacy orchestration
- size reduction in `src/cli.py`, `src/api/main.py`, and `frontend/src/App.tsx`
- size and responsibility reduction in `frontend/src/components/InvestmentsWorkspace.tsx`
- size and responsibility reduction in `src/investing_workbench/application/investments/service.py`
- time to reproduce a past run from persisted artifacts
- percentage of experiment types with normalized manifests and lineage
- number of dataset quality failures caught before execution
- time to inspect, compare, and interpret a research result
- number of false-positive "winning" strategies rejected by robustness checks

## Risks

- spreading work across too many phases at once
- adding advanced quant features before consolidating current architecture
- increasing feature surface faster than docs and tests can keep up
- moving too aggressively off legacy entrypoints and breaking compatibility
- overbuilding live-trading features before the research kernel is complete

## Explicit Non-Goals For The Next Cycle

- becoming a generic brokerage execution platform
- supporting every asset class before dataset governance is mature
- turning historical investment winners into direct recommendations
- replacing local-first usage with cloud dependence
- introducing large rewrites without incremental migration paths

## Recommended Immediate Sequence

For the next cycle, use this order:

1. Establish an authoritative point-in-time/survivorship-free data path and revision policy.
2. Add untouched holdout and forward/paper validation with explicit research-promotion gates.
3. Profile large searches and datasets before changing the local execution topology.
4. Continue one-slice-at-a-time Investments decomposition and generated-client migration.
5. Introduce an authenticated remote deployment profile only when there is a concrete need.
6. Keep live broker execution outside scope until reconciliation and paper validation are mature.

## Suggested Milestones

### Milestone M1

Repository truth and stable contracts.

### Milestone M2

Thin entrypoints and cleaner architecture boundaries.

### Milestone M3

Unified experiment registry and lineage.

### Milestone M4

More trustworthy quant realism and robustness scoring.

### Milestone M5

Operationally mature research jobs and stronger data governance.

### Milestone M6

Research workspace with best-in-class interpretation and comparison flows.

## How To Use This Plan

- Use this document to sequence major work.
- Use `PLANS.md` for the active short-horizon slice.
- Update this document only when priorities, phase boundaries, or product direction change.
- Update feature docs and operational docs whenever a phase produces user-visible behavior changes.
