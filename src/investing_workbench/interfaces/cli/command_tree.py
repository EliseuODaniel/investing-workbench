"""Declarative command hierarchy for the human-facing CLI."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class CommandRoute:
    """Map one stable handler command to a discoverable command path."""

    command: str
    path: tuple[str, ...]


COMMAND_ROUTES = (
    CommandRoute("system-status", ("system", "status")),
    CommandRoute("serve", ("system", "serve")),
    CommandRoute("init", ("config", "init")),
    CommandRoute("validate", ("config", "validate")),
    CommandRoute("run", ("backtest", "run")),
    CommandRoute("runs-list", ("runs", "list")),
    CommandRoute("runs-show", ("runs", "show")),
    CommandRoute("runs-config", ("runs", "config")),
    CommandRoute("runs-data-profile", ("runs", "data-profile")),
    CommandRoute("runs-export-csv", ("runs", "export")),
    CommandRoute("backtest-jobs-list", ("jobs", "list")),
    CommandRoute("backtest-jobs-show", ("jobs", "show")),
    CommandRoute("backtest-jobs-worker", ("jobs", "worker")),
    CommandRoute("datasets-list", ("datasets", "list")),
    CommandRoute("datasets-show", ("datasets", "show")),
    CommandRoute("datasets-import", ("datasets", "import")),
    CommandRoute("datasets-refresh", ("datasets", "refresh")),
    CommandRoute("datasets-set-refresh-policy", ("datasets", "policy")),
    CommandRoute("datasets-refresh-due", ("datasets", "due")),
    CommandRoute("datasets-audit", ("datasets", "audit")),
    CommandRoute("datasets-manifest-template", ("datasets", "manifest-template")),
    CommandRoute("datasets-import-cotahist", ("datasets", "import-cotahist")),
    CommandRoute("investments-catalog", ("investments", "catalog")),
    CommandRoute("investments-compare", ("investments", "compare")),
    CommandRoute("investments-rankings", ("investments", "rankings")),
    CommandRoute("experiments-list", ("research", "experiments", "list")),
    CommandRoute("experiments-show", ("research", "experiments", "show")),
    CommandRoute("research-workspaces-list", ("research", "workspaces", "list")),
    CommandRoute("research-workspaces-show", ("research", "workspaces", "show")),
    CommandRoute("research-workspaces-export", ("research", "workspaces", "export")),
    CommandRoute("optimize-plan", ("research", "optimize", "plan")),
    CommandRoute("optimize-run", ("research", "optimize", "run")),
    CommandRoute("optimizations-list", ("research", "optimize", "list")),
    CommandRoute("optimizations-show", ("research", "optimize", "show")),
    CommandRoute("optimizations-results", ("research", "optimize", "results")),
    CommandRoute("walkforward-run", ("research", "walk-forward", "run")),
    CommandRoute("walkforward-list", ("research", "walk-forward", "list")),
    CommandRoute("walkforward-show", ("research", "walk-forward", "show")),
    CommandRoute("walkforward-results", ("research", "walk-forward", "results")),
    CommandRoute("montecarlo-run", ("research", "monte-carlo", "run")),
    CommandRoute("montecarlo-list", ("research", "monte-carlo", "list")),
    CommandRoute("montecarlo-show", ("research", "monte-carlo", "show")),
    CommandRoute("montecarlo-results", ("research", "monte-carlo", "results")),
    CommandRoute("execution-calibrate", ("research", "execution", "calibrate")),
    CommandRoute("allocations-plan", ("allocation", "plan")),
    CommandRoute("pairs-universes", ("pairs", "universes", "list")),
    CommandRoute("pairs-ibov-snapshots", ("pairs", "snapshots", "list")),
    CommandRoute("pairs-ibov-snapshot-show", ("pairs", "snapshots", "show")),
    CommandRoute("pairs-ibov-snapshots-backfill", ("pairs", "snapshots", "backfill")),
    CommandRoute("pairs-universe-resolve", ("pairs", "universe", "resolve")),
    CommandRoute("pairs-screen", ("pairs", "screen")),
    CommandRoute("pairs-backtest", ("pairs", "backtests", "run")),
    CommandRoute("pairs-backtest-batch", ("pairs", "backtests", "batch")),
    CommandRoute("pairs-backtest-job", ("pairs", "jobs", "submit")),
    CommandRoute("pairs-backtest-job-batch", ("pairs", "jobs", "submit-batch")),
    CommandRoute("pairs-backtest-jobs-list", ("pairs", "jobs", "list")),
    CommandRoute("pairs-backtest-jobs-show", ("pairs", "jobs", "show")),
    CommandRoute("pairs-backtest-jobs-worker", ("pairs", "jobs", "worker")),
    CommandRoute("pairs-backtests-list", ("pairs", "backtests", "list")),
    CommandRoute("pairs-backtests-show", ("pairs", "backtests", "show")),
    CommandRoute("pairs-backtests-results", ("pairs", "backtests", "results")),
)


GROUP_HELP: dict[tuple[str, ...], str] = {
    ("system",): "Inspect local platform health",
    ("config",): "Create and validate backtest configuration",
    ("backtest",): "Run strategy backtests",
    ("runs",): "Inspect and export persisted runs",
    ("jobs",): "Operate asynchronous backtest jobs",
    ("datasets",): "Inspect, import and refresh local datasets",
    ("investments",): "Compare investment alternatives and market rankings",
    ("research",): "Run reproducible quantitative research workflows",
    ("research", "experiments"): "Inspect the unified experiment registry",
    ("research", "workspaces"): "Inspect and export saved research workspaces",
    ("research", "optimize"): "Plan and execute parameter optimization",
    ("research", "walk-forward"): "Run rolling out-of-sample validation",
    ("research", "monte-carlo"): "Run trade-sequence robustness simulations",
    ("research", "execution"): "Calibrate execution costs from observed fills",
    ("allocation",): "Build portfolio rebalance plans",
    ("pairs",): "Research B3 cointegration pairs",
    ("pairs", "universes"): "Inspect curated B3 universes",
    ("pairs", "snapshots"): "Manage official IBOV snapshots",
    ("pairs", "universe"): "Resolve a universe and its diagnostics",
    ("pairs", "backtests"): "Run and inspect pairs backtests",
    ("pairs", "jobs"): "Operate asynchronous pairs jobs",
}
