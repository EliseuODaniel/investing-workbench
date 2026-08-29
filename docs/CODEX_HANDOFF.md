# Codex Handoff

Last updated: `2026-08-28`

## Read This First

This file is the canonical resume point for the current repository state.

If a future Codex session needs to continue from where this session stopped, read this file first, then open:

1. `/home/edann/projects/investing-workbench/README.md`
2. `/home/edann/projects/investing-workbench/docs/ARCHITECTURE.md`
3. `/home/edann/projects/investing-workbench/docs/API_REFERENCE.md`
4. `/home/edann/projects/investing-workbench/frontend/src/App.tsx`
5. `/home/edann/projects/investing-workbench/frontend/src/components/InvestmentsWorkspace.tsx`
6. `/home/edann/projects/investing-workbench/frontend/src/components/investments/`
7. `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/service.py`
8. `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/narratives.py`
9. `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/decision_profile.py`
10. `/home/edann/projects/investing-workbench/docs/PROJECT_STATUS_AND_DIRECTION.md`
11. `/home/edann/projects/investing-workbench/frontend/src/components/StrategyCatalogPanel.tsx`
12. `/home/edann/projects/investing-workbench/src/investing_workbench/application/backtests/strategy_catalog.py`
13. `/home/edann/projects/investing-workbench/src/investing_workbench/application/investment_workspaces/service.py`

## Current Identity And Location

- Public product name: **Investing Workbench**
- GitHub repository: `EliseuODaniel/investing-workbench`
- Repository visibility: **private**
- Current local path: `/home/edann/projects/investing-workbench`
- Old local path: `/home/edann/vscode_projects/bitcoin-martingale` (no longer valid)

## What Changed Recently

### Reliability, evidence, and local operation

- Corporate actions are explicit engine events; buy-and-hold and stateful strategies keep
  their economic position through splits without contaminating strategy signals.
- Core and pairs results persist immutable, atomic evidence bundles with exact input snapshots,
  checksums, config fingerprints, exchange-calendar coverage, and environment provenance.
- Background jobs use SQLite/WAL transactions, idempotency, leases, fencing, cancellation,
  bounded retries, and recovery instead of concurrent JSON-file mutation.
- Every optimization attempt is retained; DSR and CSCV/PBO diagnostics expose selection risk,
  and Monte Carlo operates on normalized trade returns.
- API limits, trusted hosts, local-only defaults, request correlation and metrics are active.
- The production-like local path is one command: `make start` or `iwb system serve`.
- OpenAPI and generated TypeScript types are contract-checked in CI; browser persistence is
  schema-versioned and migrates or falls back safely.

### Complete task-oriented CLI

- `iwb` and `investing-workbench` are installed entry points; `python -m src` remains compatible.
- Ten discoverable task areas replace the previous flat help wall without breaking old commands.
- The flagship investment workflow is available as `investments catalog`, `compare`, and
  `rankings`, with strict JSON/YAML input and full JSON export.
- `docs/CLI_REFERENCE.md` is the canonical command and automation reference.

### LLM-native MCP interface

- `iwb-mcp` starts a local `stdio` server using the official Python MCP SDK 2.x.
- Ten typed tools cover status, catalog search, comparison, rankings, dataset evidence, run
  evidence, and idempotent backtest jobs without exposing arbitrary shell or file access.
- Six `iwb://` resources/templates expose the complete catalog, dataset details, run manifests and
  results, job manifests, and simulation-validation documentation.
- API, CLI, and MCP now share `src/investing_workbench/bootstrap.py` as one composition root.
- `docs/MCP_REFERENCE.md` is the canonical tool, resource, client setup, and safety reference.

### Novice UX and decision charts

- `Comparar` now exposes one three-step journey with shareable query-string
  state, three initial recommendations and advanced controls on demand.
- Shared `HelpTrigger`, `PageHeader`, `JourneyStepper` and `ChartFrame`
  primitives keep help, hierarchy and chart metadata consistent.
- Result charts now cover wealth, risk versus real return and drawdown; Monte
  Carlo uses a semantically correct P5–P95 interval instead of connecting
  unrelated strategies with a line.
- Início, Simular, Resultados and Laboratório have shorter entry surfaces;
  technical tools remain available without competing with beginner tasks.
- Percentages use pt-BR formatting, the document language is `pt-BR`, primary
  routes pass axe WCAG A/AA in desktop/mobile Chromium, and Playwright supports
  an isolated `PLAYWRIGHT_PORT`.
- Full details: `docs/NOVICE_UX_REFACTOR.md`.

### SOTA Product Simplification

- Primary navigation now uses stable routes (`/comparar`, `/simular`,
  `/resultados`, `/laboratorio/...`) instead of component-local shell state.
- `AppProviders` owns BrowserRouter and TanStack Query; system status, run
  history, configs and research workspaces use cancellation-aware cached queries.
- The browser has one `/api` contract, with Vite proxying the local backend.
- Home, header, comparison presets, simulation layout, run history and the
  laboratory launcher were simplified around one task/action at a time.
- Tabs expose linked ARIA tabpanels, the shell has skip navigation and reduced
  motion, and core backtest fields have explicit label relationships.
- Playwright now serves the production build and verifies shareable/deep routes,
  the Compare-to-result flow, backtest submission and persisted-run comparison
  in desktop/mobile Chromium; axe checks the shell against WCAG A/AA.
- GitHub Actions runs Playwright as a separate one-worker Chromium gate and
  uploads its HTML report and failure diagnostics. External production hosting
  still needs an explicit unknown-route-to-`index.html` rewrite once selected.
  See `docs/SOTA_PRODUCT_REFACTOR_PLAN.md`.

### Six-Phase Frontend Refactor

- `Investimentos` keeps setup and result as its two product levels, with a
  persistent guided action bar and four grouped result sections.
- The personal Organizer and product-data administration are self-contained,
  lazy-loaded tools under `Avancado`.
- Saved runs now load and navigate visibly to `Simular`; its default result is
  the guided summary, while `Avancado` defaults to allocation.
- Optimization, walk-forward, and Monte Carlo share `WorkspaceLayout`.
- Investor-facing labels/errors are pt-BR and technical IDs, paths, hashes,
  manifests, and raw payloads use `Detalhes técnicos` disclosures.
- Shared chart tooltips, twelve distinct strategy colors, a time-scaled trade
  axis, semantic tabs/form fields/statuses, and removal of Plotly complete the
  design-system and polish phases.

### Naming and Structure

- The repository was renamed from `bitcoin-martingale` to `investing-workbench`.
- The internal application package was moved from `src/bitcoin_martingale/` to `src/investing_workbench/`.
- A compatibility shim remains in `/home/edann/projects/investing-workbench/src/bitcoin_martingale/__init__.py` so legacy imports still resolve.
- Public docs, API title, frontend title, and package metadata were updated to use **Investing Workbench**.
- The latest status and next direction are summarized in `/home/edann/projects/investing-workbench/docs/PROJECT_STATUS_AND_DIRECTION.md`.

### Product Direction

The app is no longer just a Bitcoin martingale backtester.

It now acts as a broader **investment comparison and backtesting platform**, with four product spaces:

- `Inicio`
- `Investimentos`
- `Simular`
- `Resultados`
- `Avancado`

The active direction is to keep making the app:

- simpler for non-technical investors
- more didactic about real-world returns
- broader across B3 asset classes
- still powerful enough for advanced quantitative research in the advanced area

### Latest Strategy Setup Cycle

The newest product slice turns `Simular` from a basic backtest form into a strategy setup workspace:

- `GET /backtests/strategy-catalog` exposes strategy families, risk notes, score dimensions, defaults, suggested universes, and execution notes.
- `POST /backtests/strategy-setup-plan` converts a saved setup into a reviewable route/payload plan.
- `/investments/workspaces/strategy-radar` persists saved setup drafts.
- `/investments/workspaces/strategy-setup-runs` persists execution summaries for setups.
- `/investments/workspaces/strategy-setup-scores` returns the first backend ranking for executed setups.
- Frontend `StrategyCatalogPanel` can save, edit, prepare, run `/backtest` setups, reopen persisted run responses, and send `pairs_cointegration` setups into `Avancado > Pairs B3`.
- Pairs handoff is stored in `investing-workbench.pairs-setup-handoff.v1` and hydrated by `usePairsTrading`.

## What Is Implemented

### Core Platform

- FastAPI backend with thin API routers under `/home/edann/projects/investing-workbench/src/investing_workbench/interfaces/api/routers/`
- React + Vite frontend under `/home/edann/projects/investing-workbench/frontend/`
- Persisted runs, optimizations, walk-forward validations, Monte Carlo runs, pairs backtests, and saved workspaces
- Compatibility entrypoints still present in `/home/edann/projects/investing-workbench/src/`

### Investment Platform Layer

- New `Investimentos` area in the UI
- Current `Investimentos` UX uses internal setup/result tabs, visual date sliders, chart rebasing, legend focus/hide behavior, and nearest-line tooltips.
- Result interpretation now includes extracted panels for methodology, fixed-income decisions, and objective-based portfolio reading.
- Setup includes a decision-profile form for objective, horizon, liquidity, mark-to-market tolerance, tax view, and monthly income target.
- Investment comparison API:
  - `GET /investments/catalog`
  - `POST /investments/compare`
- Curated catalog covering:
  - Brazilian stocks
  - Brazilian ETFs
  - international exposure via B3
  - FIIs
  - rate/fixed-income proxies such as Selic
  - historical CDI and IDkA indices for fixed-income duration studies
  - official Tesouro Direto rolling strategies for Tesouro Selic, Prefixado, and IPCA+
- Guided portfolio presets including:
  - `Primeiros passos`
  - `Balanceado B3`
  - `Renda e defensividade`
  - `Global pela B3`
  - `Carteira 40+ (video)`
  - `IPCA+ vs CDI (video)`
  - `Renda fixa por duration`
  - `Tesouro Direto real`
  - `ETFs NTN-B historicos`

### Fixed-Income Study Layer

- The fixed-income engine now supports two explicit study modes:
  - `index_duration`: CDI + ANBIMA IDkA style duration studies for reproducing the video thesis
  - `retail_treasury`: official Tesouro Direto price history with retail buy/sell prices and estimated taxes
- The listed fixed-income catalog now also exposes investable NTN-B ETFs:
  - `IMAB11`
  - `IMBB11`
  - `B5P211`
  - `B5MB11`
- The Yahoo/B3 loader in `/home/edann/projects/investing-workbench/src/data.py` now recognizes
  fixed-income ETF tickers with embedded digits, such as `B5P211` and `B5MB11`, and resolves
  them correctly with the `.SA` suffix.
- `POST /investments/compare` now accepts:
  - `fixed_income_study_mode`
  - `fixed_income_tax_treatment`
  - `fixed_income_window_frequency`
  - `decision_profile`
- The response payload now exposes:
  - top-level fixed-income summary
  - `studies[]` with one block per methodology
  - gross, net, and real metrics for fixed-income rows
  - rolling-window consistency by horizon
  - `methodology_guide` explaining evidence types and caveats
  - `fixed_income_decision_guide` for profile-scored horizon/liquidity/real-return tradeoffs
  - `portfolio_objective_summary` for objective-based winners, portfolio rows, and scenario cards
- New backend entry points involved in this layer:
  - `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/fixed_income.py`
  - `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/tesouro_direto.py`
  - `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/decision_profile.py`
  - `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/narratives.py`
  - `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/service.py`

### Advanced Simulations

- Dedicated WEGE3 comparative scenario in the advanced area
- Long-only strategy comparison with charting, benchmarks, and trade audit
- Pairs trading workspace with guided and research controls
- Strategy setup radar in `Simular` with editable setup drafts, backend persistence, execution planning, run history, backend score ranking, compact result reopening, and Pairs handoff
- Optimization, walk-forward, and Monte Carlo visual summaries with interactive charts

## Current Active Focus

The main product direction has shifted from “backtest a strategy” to:

**“show what the investor would really have earned, comparing strategies and real B3 investment alternatives in a didactic way.”**

The cross-cutting reliability plan in `PLANS.md` is implemented. The next work should be
evidence-led rather than another broad refactor:

1. expand the official B3 COTAHIST receipts to survivorship-free universes and point-in-time
   corporate actions
2. supply the new promotion gate with sealed strategy holdouts and forward paper/broker receipts
3. measured decomposition of the remaining Investments hotspots
4. full generated-client adoption outside the critical job workflows
5. multi-user authorization/reverse-proxy packaging only if remote deployment becomes supported

## Exact Resume Point

If resuming work, the best next-entry files are:

- `/home/edann/projects/investing-workbench/frontend/src/components/InvestmentsWorkspace.tsx`
- `/home/edann/projects/investing-workbench/frontend/src/components/investments/InvestmentMethodologyPanel.tsx`
- `/home/edann/projects/investing-workbench/frontend/src/components/investments/InvestmentDecisionProfileForm.tsx`
- `/home/edann/projects/investing-workbench/frontend/src/components/investments/FixedIncomeDecisionGuidePanel.tsx`
- `/home/edann/projects/investing-workbench/frontend/src/components/investments/PortfolioObjectiveSummaryPanel.tsx`
- `/home/edann/projects/investing-workbench/frontend/src/hooks/useInvestmentsComparison.ts`
- `/home/edann/projects/investing-workbench/frontend/src/lib/api.ts`
- `/home/edann/projects/investing-workbench/frontend/src/types/api.ts`
- `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/catalog.py`
- `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/decision_profile.py`
- `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/narratives.py`
- `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/service.py`
- `/home/edann/projects/investing-workbench/src/investing_workbench/interfaces/api/routers/investments.py`
- `/home/edann/projects/investing-workbench/frontend/src/components/StrategyCatalogPanel.tsx`
- `/home/edann/projects/investing-workbench/frontend/src/hooks/useSavedStrategyRadar.ts`
- `/home/edann/projects/investing-workbench/frontend/src/hooks/usePairsTrading.ts`
- `/home/edann/projects/investing-workbench/frontend/src/lib/pairsPayload.ts`
- `/home/edann/projects/investing-workbench/src/investing_workbench/application/backtests/strategy_catalog.py`
- `/home/edann/projects/investing-workbench/src/investing_workbench/application/investment_workspaces/service.py`

The current product architecture already supports comparison, but the next valuable layer is:

- continuing to modularize the Investments frontend and backend hotspots:
  - `/home/edann/projects/investing-workbench/frontend/src/components/InvestmentsWorkspace.tsx`
  - `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/service.py`
- deepening the new narrative layer:
  - `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/narratives.py`
- evolving the new decision-profile layer:
  - `/home/edann/projects/investing-workbench/src/investing_workbench/application/investments/decision_profile.py`
- broader fixed-income coverage beyond Tesouro Direto:
  - LCI/LCA
  - CDBs %CDI
  - debentures incentivadas
- portfolio-level comparison for retirement and income scenarios
- richer didactic explanation of taxes, inflation, and income treatment
- performance optimization for long-window Tesouro Direto studies on cold cache

## Recommended Next Backlog

1. Expand authoritative point-in-time data beyond COTAHIST quotations to survivorship-free
   universes and point-in-time corporate actions.
2. Add sealed strategy holdout and forward/paper replay receipts to the existing promotion gate.
3. Profile the remaining frontend/backend hotspots before extracting the next cohesive modules.
4. Complete generated API-client adoption and define an intentional breaking-change policy.
5. Add multi-user authorization and reverse-proxy packaging only with a supported remote mode;
   the built-in opt-in server already enforces TLS, exact hosts and Basic authentication.
6. Add order-book execution models only when higher-resolution evidence exists; current intraday
   bars and square-root costs remain sensitivity analysis.

## Validation Snapshot

Latest evidence/execution-hardening validation on `2026-08-28`:

- `uv run pytest -q`: 387 passed; one upstream TestClient deprecation warning
- Ruff, Black and mypy passed over the canonical backend scopes
- committed OpenAPI and generated TypeScript contracts passed drift verification (76 paths)
- complete frontend validation and production build passed (2,420 transformed modules)
- 12 desktop/mobile Playwright journeys, deep links and WCAG A/AA audits passed
- `npm audit --audit-level=high` and `pip-audit` reported no known dependency vulnerabilities
- single-process smoke checks passed for an SPA deep link and `/api/system/status`; the opt-in
  HTTPS mode separately proved unauthenticated `401`, authenticated `200`, HSTS and `no-store`

The latest fixed-income cycle passed with:

- `uv run pytest tests/test_investment_compare_service.py -q`
- `uv run ruff check src/api src/investing_workbench tests`
- `uv run mypy src/investing_workbench`
- `PATH=/home/edann/.nvm/versions/node/v22.20.0/bin:$PATH npm test -- --run InvestmentDecisionPanels` from `/home/edann/projects/investing-workbench/frontend`
- `PATH=/home/edann/.nvm/versions/node/v22.20.0/bin:$PATH npm test -- --run InvestmentsWorkspace` from `/home/edann/projects/investing-workbench/frontend`
- `PATH=/home/edann/.nvm/versions/node/v22.20.0/bin:$PATH npm run build` from `/home/edann/projects/investing-workbench/frontend`
- `uv run pytest tests/test_investment_compare_service.py -q`
- `PATH=/home/edann/.nvm/versions/node/v22.20.0/bin:$PATH npm test -- --run InvestmentDecisionPanels` from `/home/edann/projects/investing-workbench/frontend`
- `uv run pytest -q tests/test_investment_compare_service.py tests/test_api_investments.py`
- `uv run pytest -q tests/test_data_b3_tickers.py tests/test_investment_compare_service.py tests/test_api_investments.py`
- `cd frontend && /tmp/node-v22.22.2-linux-x64/bin/node ./scripts/run-frontend-task.mjs test -- --run src/hooks/useInvestmentsComparison.test.tsx`
- `cd frontend && /tmp/node-v22.22.2-linux-x64/bin/node ./scripts/run-frontend-task.mjs lint`
- `cd frontend && /tmp/node-v22.22.2-linux-x64/bin/node ./scripts/run-frontend-task.mjs build`

Latest smoke checks also confirmed the new NTN-B ETF preset:

- `GET http://127.0.0.1:18001/investments/catalog` returned the preset `fixed_income_ntnb_etfs`
- `POST http://127.0.0.1:18001/investments/compare` with `IMAB11`, `IMBB11`, `B5P211`, `B5MB11`
  returned `200 OK` with no warnings

The previous namespace-migration validation also remained green with:

- `uv run ruff check src/api src/investing_workbench tests/test_api.py tests/test_api_investments.py tests/test_investment_compare_service.py tests/test_dataset_service.py`
- `uv run mypy src/investing_workbench`
- `uv run pytest -q tests/test_api.py tests/test_api_investments.py tests/test_investment_compare_service.py tests/test_dataset_service.py`
- `cd frontend && /tmp/node-v22.22.2-linux-x64/bin/node ./scripts/run-frontend-task.mjs build`

Smoke checks also passed:

- `GET http://127.0.0.1:18001/` returned `Investing Workbench API`
- `GET http://127.0.0.1:18001/system/status` returned `status: ok`
- `GET http://127.0.0.1:18001/investments/catalog` returned `200 OK`
- frontend served on `http://127.0.0.1:5173/`

## Suggested Local Startup Commands

Recommended single-process local application:

```bash
cd /home/edann/projects/investing-workbench
make start
```

Development backend:

```bash
cd /home/edann/projects/investing-workbench
uv run uvicorn src.api.main:app --reload --host 127.0.0.1 --port 18001
```

Development frontend:

```bash
cd /home/edann/projects/investing-workbench/frontend
PATH=/home/edann/.nvm/versions/node/v22.20.0/bin:$PATH npm run dev -- --host 127.0.0.1 --port 5173
```

## Worktree Caution

- The canonical branch is `main`; verify it against `origin/main` before new work.
- Check `git status --short` before staging and preserve unrelated local work.
- The move from the old path to the new path already happened.
- Do not use the old `vscode_projects/bitcoin-martingale` location.
- Prefer continuing from the current worktree instead of recreating or copying files manually.

## Practical Summary

If the next session only needs the shortest possible handoff:

- the project is now **Investing Workbench**
- local path is `/home/edann/projects/investing-workbench`
- GitHub repo is `EliseuODaniel/investing-workbench`
- internal package is now `src/investing_workbench`
- legacy imports still work through a shim
- the active product focus is a didactic investment platform that compares B3 investment alternatives and strategy results
