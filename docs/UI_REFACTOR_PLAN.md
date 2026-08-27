# UI Refactor Plan

Last updated: `2026-08-27`

Status: superseded. The six original phases remain historical delivery
evidence; the task-oriented shell and architecture were advanced further in
`SOTA_PRODUCT_REFACTOR_PLAN.md`.

Supersedes the remaining open items of `UI_SIMPLIFICATION_PLAN.md`, whose
top-level information architecture (task-oriented shell) is already in place
and is preserved by this plan.

## Diagnosis

The macro information architecture (Inicio / Investimentos / Simular /
Resultados / Avancado) matches the product direction and is kept. The debt is
in consistency and hierarchy, accumulated as ~240 frontend files grew without
a design system, a language convention, or UX ownership.

Seven systemic problems, ordered by impact:

1. **Broken flows (UX bugs, not cosmetics).**
   - Opening a run from `Resultados > Recentes` loads the run but never
     navigates: the result renders invisibly inside `Simular`
     (`useBacktestWorkspace.handleLoadRun` never touches the shell section).
   - The primary CTA "Rodar estudo" sits at the bottom of a 628-line tab
     (`InvestmentSetupReviewTab.tsx`) with no prev/next step navigation.
   - Wizard buttons are silently disabled by `canProceed` with no explanation
     of what is missing.
   - `Avancado` defaults to `pairs`, the densest tool in the app
     (`useAppShellState.ts`).

2. **Inconsistent language on the investor surface.** The app is didactic
   pt-BR, but whole panels are in English ("Dataset Manager", "Saved Research
   Workspaces", "Trading History", "Optimization Lab") and user-facing errors
   arrive in English. Technical identifiers (`run_id`, `config_path`,
   `cache_path`, fingerprints, raw `JSON.stringify` manifests) are rendered
   directly to end users.

3. **No design system.** Three tab styles (pill `SectionTabs`, underline
   `.tab-button`, ad hoc), five workspace header styles across the eight
   advanced tools, three form control conventions (`form-input`,
   `input-field`, raw Tailwind), and a refresh button copied four times with
   three labels. The optimization / walk-forward / Monte Carlo workspaces
   re-implement the same Form+Jobs+Summary skeleton with arbitrary
   divergences.

4. **Inverted information hierarchy.** The guided narrative ("Leitura
   Guiada"), the didactic core of the product, is buried at the end of the
   `Detalhes` tab. The first tab of `Investimentos` embeds a full finance
   organizer app (6 nested tabs) plus a data-administration panel with the
   product backlog visible. The `Investimentos` result stacks 16 panels in a
   single scroll.

5. **Up to four nested navigation levels** (App > Investimentos > Montagem >
   "1. Comeco" > Organizer tabs), including a broken numbering where section
   "4. Benchmarks" lives inside tab "3. Revisao".

6. **No state conventions.** Empty states range from excellent to missing
   (the drilldown tool disappears when empty); errors bubble to a global
   banner far from the action; a generic spinner coexists with the job
   progress bar during backtests.

7. **Baseline accessibility gaps.** Labels without `htmlFor`, step
   indicators without `aria-current`, icon buttons without `aria-label`,
   spinners without `role="status"`, functional text at `text-[10px]`.

What is preserved: the five-section shell; the 3-step wizards and existing
progressive disclosure; the didactic microcopy; the emerging
header+form+jobs+summary lab pattern; existing good empty states; dark mode.

## Principles

1. Single language and voice: pt-BR across the investor surface; technical
   identifiers live behind a "Detalhes técnicos" disclosure (pattern already
   used by `AppHeader`).
2. One component per concept: one Tabs, one Button, one FormField, one
   EmptyState, one WorkspaceHeader. Divergence requires justification.
3. Feedback next to the action: inline pt-BR errors with retry, validation
   that explains what is missing, loading with real progress.
4. Real progressive disclosure: data administration, the finance organizer,
   and debug JSON leave the main path; every screen has one visible primary
   action.
5. Incremental and reversible: each phase ships a coherent slice with green
   lint + tests + build. No big-bang rewrite.

## Phases

### Phase 0 — Foundation (design system)

- Create `frontend/src/components/ui/`: `Tabs` (pill/underline variants),
  `Button`, `Card`, `Badge`, `FormField` (label+control+hint+error with
  `htmlFor`/`id`), `EmptyState`, `ErrorState` (retry), `LoadingState`
  (progress), `WorkspaceHeader`.
- Unify `form-input` / `input-field`.
- First adopter: migrate `SectionTabs` call sites to `ui/Tabs`.
- Delete dead code (`components/ChartsSection.tsx`, Plotly, unused).
- Baseline a11y in new components (`aria-current`, `aria-label`,
  `role="status"`).

### Phase 1 — Broken flows (highest UX gain per effort)

- Opening a run from history navigates to the result view.
- "Rodar estudo" CTA always visible; prev/next between wizard steps.
- Validation messages explain pending requirements.
- `Avancado` default tool moves away from `pairs`.
- Exports unified under one "Exportar" menu with clear labels (today
  "Captura de Tela" and "Grafico" trigger the same action).
- Inline pt-BR errors with retry.

### Phase 2 — Investimentos (flagship surface)

- Four levels down to two: setup (1-2-3) and result.
- Extract the finance organizer into its own tool (outside the 1-2-3 flow);
  move the data-administration panel out of the investor surface.
- Fix the 3/4 numbering and the buried primary CTA.
- Result: 16 stacked panels become a summary hero plus grouped, collapsible
  sections or a few tabs.

### Phase 3 — Simular + Resultados

- Strategy catalog becomes a wizard step instead of a stacked block.
- Dataset manager in pt-BR without raw JSON/hashes.
- Guided narrative moves to the top of the summary.
- Rich tooltip from `InteractiveSeriesChart` applied to the tabbed panels.
- Trades table pagination; run history search/"show more".
- Run comparison becomes an aligned table with highlighted differences.

### Phase 4 — Avancado standardization

- Shared `WorkspaceLayout` adopted by the three converging labs
  (optimization, walk-forward, Monte Carlo).
- Pairs: ~30 fields grouped into collapsible sections with defaults.
- Research overview hides raw manifest/IDs.
- Drilldown gets an empty state instead of disappearing.

### Phase 5 — Visual polish

- Chart palette without early color repetition; benchmark legible in both
  themes; time axis for trades.
- Single type scale (no functional `text-[10px]`).
- Responsiveness audit.

## Validation

Per phase (per `frontend/AGENTS.md`): `npm run lint`, `npm test -- --run`,
`npm run build`, plus Vitest coverage for new `ui/` components. Quantitative
behavior is out of scope; `backtest-validation` applies only if API
contracts change. Run `docs-sync` at the end of each phase.

## Delivery Record

- Phase 0: the shared UI primitives now own tabs, buttons, form-field
  relationships, loading/error/empty states, headers, and the three-lab
  layout; Plotly and the superseded tab/chart variants were removed.
- Phase 1: loading a saved run navigates to `Simular`, `Avancado` opens on
  allocation, the Investments wizard has persistent previous/next/run
  controls with inline validation, and exports share one menu.
- Phase 2: Organizer and product-data administration are lazy advanced tools;
  the setup start tab is focused on the investment study and the result is
  grouped into four collapsible sections.
- Phase 3: `Simular` separates strategy choice from parameters, the guided
  result is the default view, dataset/history/comparison/trade surfaces use
  pt-BR and progressive technical disclosure, and the table retains sorting
  and pagination with semantic controls.
- Phase 4: optimization, walk-forward, and Monte Carlo share
  `WorkspaceLayout`; research and Pairs use clearer grouping, translated
  labels, and explicit empty/error states.
- Phase 5: the twelve-color strategy palette does not repeat early, benchmark
  amber is legible, trade timestamps are normalized for a numeric time axis,
  rich tooltips are shared, and functional 10/11 px text was removed.

## Acceptance Criteria

- A first-time user can run one backtest without seeing labs or JSON.
- Opening a saved run visibly navigates to the result.
- Every screen has exactly one evident primary action.
- No English on the investor surface; no `run_id`/paths outside "Detalhes
  técnicos".
- One tabs/header/form component family in use; old variants deleted, not
  deprecated.
