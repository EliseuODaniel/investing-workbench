# Investing Workbench Repo Guide

## Mission
- Keep this repository evolving toward a reliable local-first platform for didactic investment comparison, backtesting, and quantitative research.
- Treat `Investimentos` as the main investor-facing product surface, with `Simular`, `Resultados`, and `Avancado` carrying strategy research and deeper analysis.
- Prefer incremental refactors over large rewrites.
- Preserve user-visible behavior unless the task explicitly changes it.

## Repo Layout
- `crates/`: v2 Rust workspace behind the `iwb.exe` binary: `iwb-domain` (calculations), `iwb-data` (storage and providers), `iwb-server` (CLI, REST API, embedded UI), `iwb-mcp`, and `iwb-ai`.
- `src/`: Python application code and API that predate v2.
- `src/investing_workbench/`: layered Python architecture for application, domain, infrastructure, and interfaces.
- `frontend/`: React + TypeScript + Vite application.
- `configs/`: YAML backtest presets.
- `tests/`: backend tests.
- `docs/`: architecture, workflows, and roadmap.
- `.agents/skills/`: repo-local skills. Codex and Antigravity discover them; Claude Code does not, so open the matching `SKILL.md` directly.
- `.codex/`: Codex project configuration.

## Canonical Commands
- Rust binary (build the frontend first; it is embedded): `cargo build --release -p iwb-server`
- Rust tests for the crate you changed: `cargo test -p <crate>`
- Python setup: `uv sync --extra dev`
- Python tests: `uv run pytest -q`
- Python lint: `uv run ruff check src/api src/investing_workbench tests`
- Python format check: `uv run python -m black --check src/api src/investing_workbench tests`
- Python type check: `uv run mypy src/investing_workbench`
- Frontend install: `cd frontend && npm install`
- Frontend lint: `cd frontend && npm run lint`
- Frontend tests: `cd frontend && npm test -- --run`
- Frontend build: `cd frontend && npm run build`

## Engineering Rules
- Use `rg` for search and `rg --files` for file discovery.
- Use `apply_patch` for manual file edits.
- Do not rewrite the whole engine in one pass.
- Before backend work, confirm whether the behavior is served by the Rust crates or by the Python code. New Python work goes into `src/investing_workbench/` unless the task is explicitly a legacy fix.
- Keep the API thin: business logic belongs in application services, not route handlers.
- Prefer structured logging over `print` for new code.
- Add or update tests when changing behavior.

## Safe Edit Rules
- Treat `data/` and `reports/` as generated artifacts.
- Treat downloaded fixed-income caches, local research workspaces, and pairs backtest outputs as local runtime artifacts unless a task explicitly asks to version fixtures.
- Do not remove legacy modules unless they are fully replaced and validated.
- Keep compatibility with existing config files during the migration.
- If a feature is stubbed, expose that clearly instead of pretending it works.

## Done Means
- Relevant tests and checks were run or an explicit reason was given.
- Public behavior, docs, and commands are aligned.
- New modules have clear ownership and names.
- Changes are reversible and small enough to review comfortably.

## Codex Workflow
- Start broad tasks with a short plan and update it as the work progresses.
- Use repo-local skills in `.agents/skills/` when they match the task.
- Use `backend-refactor` or `frontend-refactor` only for an actual incremental refactor in that layer.
- Use `backtest-validation` after changes to quantitative behavior, analytics, or comparison contracts.
- Reach for `.agents/skills/git-hygiene/` before staging, committing, or pushing.
- Reach for `.agents/skills/docs-sync/` whenever product direction, commands, endpoints, or user-facing behavior changes.
- Treat this file as the repository exploration and general engineering contract; do not create generic skills that duplicate it.
- Check `docs/code_review.md` before asking for or performing review-style work.
- Check `PLANS.md` for active migration phases before editing architecture-heavy files.
