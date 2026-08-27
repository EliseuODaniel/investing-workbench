# SOTA Product Refactor

Last updated: `2026-08-27`

Status: systemic implementation and novice-UX second pass delivered;
incremental legacy adoption remains part of normal feature maintenance.

## Outcome

The frontend is now organized around four direct tasks — compare, simulate,
review results and open a laboratory tool — rather than around a dashboard of
features. The implementation preserves the existing React/Vite/Recharts
product and quantitative contracts while replacing the shell-level state,
network probing and overloaded launch screens that made the product feel more
complex than its workflows required.

This cycle intentionally optimizes for **simple, objective and didactic**. It
does not add tutorials, gamification or a learning-management layer.

## Benchmark Position

The design combines patterns observed in mature open-source finance and
research tools:

- Wealthfolio and Ghostfolio: task-first local portfolio surfaces and compact
  summaries.
- Portfolio Performance: dense, inspectable history and comparison views.
- OpenBB: explicit separation between common workflows and research tools.
- QuantStats, backtesting.py, PyPortfolioOpt and Riskfolio-Lib: reproducible
  analytics, explicit assumptions and technical depth available on demand.

The implementation also follows the current official contracts of React
Router, TanStack Query, TanStack Table, Zod, Playwright and axe rather than
creating local substitutes for routing, server cache, table modeling, schema
validation or browser accessibility tests.

## Architecture Decisions

| Concern | Previous state | Implemented contract |
|---|---|---|
| Navigation | component state and custom window events | BrowserRouter paths and query-string views |
| Server data | repeated effects and ad hoc loading | shared QueryClient; cancellation-aware queries |
| API discovery | six sequential base-URL probes | one `/api` origin with a development proxy |
| Main shell | duplicated desktop/mobile feature tabs | semantic NavLink navigation and mobile task bar |
| Comparison entry | every preset visible immediately | three recommendations, then search/full catalog |
| Help | long guidance mixed with the task | short tooltip plus accessible drawer on demand |
| Result charts | wealth curve and misleading categorical Monte Carlo line | wealth, risk-return, drawdown and P5–P95 interval views with data tables |
| Backtest validation | boolean disabled buttons | Zod boundary schema plus visible blocking reason |
| Result history | repeated tall cards | TanStack Table desktop view plus mobile action cards |
| Laboratory | ten equal launcher cards | one labeled tool selector and stable tool routes |
| Accessibility | partial tab semantics | linked tab/panel IDs, skip link, labels, target size and reduced motion |
| Browser validation | DOM-level tests only | Playwright desktop/mobile journeys, production deep links and axe WCAG audit in CI |

## Delivered Product Flow

```text
Início
 ├─ Comparar → estudo recomendado → cenário → revisão → resultado
 ├─ Simular → estratégia → parâmetros → execução → resultado
 ├─ Resultados → recentes | comparar | estudos salvos
 └─ Laboratório → selecionar ferramenta → workspace técnico
```

Every primary destination is linkable and survives reload. Comparison steps
and the result view are also represented in the query string. Technical IDs,
system diagnostics and deeper controls remain available through disclosures or
the laboratory instead of occupying the first viewport.

## State And Failure Model

- Query keys are stable (`system-status`, `runs`, `configs`,
  `research-workspaces`) and stale data is retained
  when a background status refresh fails.
- Requests receive the browser abort signal where migrated, preventing stale
  responses after unmount/navigation.
- API failures no longer trigger fallback traffic across unrelated localhost
  ports.
- Backtest progression is derived from a schema and reports the first concrete
  missing or invalid input.
- Existing calculation and API response contracts were not changed in this
  UI/architecture slice.

## Verification Gate

The delivery gate is:

```bash
cd frontend
npm run validate
npm run e2e
```

`validate` runs ESLint, the complete sequential Vitest suite, TypeScript and a
production Vite build. `e2e` serves that production build and covers desktop
and mobile Chromium, direct deep links, the complete comparison setup, backtest
submission, two-run result comparison and WCAG A/AA rules on the application
shell. GitHub Actions installs only Chromium, uses one CI worker and retains the
HTML report plus failure diagnostics.

The detailed novice-facing contract and implemented chart semantics are in
`docs/NOVICE_UX_REFACTOR.md`.

## Incremental Adoption Boundary

The shell and four primary surfaces use the new contracts. Older specialized
laboratory workspaces are intentionally not rewritten en masse: when a feature
is next changed, its manual server effect should move to TanStack Query and its
raw controls should move to the shared form/UI family. This keeps quantitative
behavior reviewable and avoids a high-risk big-bang rewrite of roughly 39k
frontend lines.

Future work should migrate the next server-backed hooks only when their feature
is edited, then add visual-regression baselines only for stable screens. The
chosen production host must eventually receive an explicit SPA fallback rule;
the current gate proves unknown-route fallback in the built Vite preview. New
plugins, desktop packaging and a React major upgrade remain out of scope until
a concrete product need justifies them.
