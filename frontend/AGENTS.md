# Frontend Area Guide

## Scope
- The frontend should move toward a feature-oriented structure over time.
- Prefer extracting hooks and focused components instead of expanding `src/App.tsx`.
- Shared primitives live in `src/components/ui/` (Tabs, Button, Card, Badge, FormField, EmptyState, ErrorState, LoadingState, WorkspaceHeader). New UI work should reuse them instead of creating one-off tab/header/form patterns. The migration plan is in `docs/UI_REFACTOR_PLAN.md`.

## Rules
- Keep UI state close to the feature that owns it.
- Use typed API contracts from `src/types/api.ts`.
- Add Vitest coverage for new utility logic and key UI flows.
- Do not depend on generated backend artifacts in the UI.
- Keep the investor surface in pt-BR; technical identifiers (`run_id`, paths, hashes, raw JSON) belong behind a technical-details disclosure.

## Validation
- Run `npm run lint`
- Run `npm test -- --run`
- Run `npm run build`
