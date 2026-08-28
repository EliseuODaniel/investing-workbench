# Investing Workbench CLI

The CLI is the scriptable interface to the same application services used by the API. It is
organized by task, keeps the historical flat commands compatible, and can be invoked as `iwb`,
`investing-workbench`, or `python -m src`.

## Setup and discovery

```bash
uv sync --extra dev
uv run iwb --version
uv run iwb --help
uv run iwb investments --help
uv run iwb investments compare --help
```

Use the hierarchical form for new scripts. Existing flat commands such as `runs-list` and
`pairs-backtest` remain accepted so old automation does not break.

## Command map

| Area | Commands |
| --- | --- |
| System | `system status`, `system serve` |
| Configuration | `config init`, `config validate` |
| Backtests | `backtest run` |
| Persisted runs | `runs list`, `show`, `config`, `data-profile`, `export` |
| Async jobs | `jobs list`, `show`, `worker` |
| Datasets | `datasets list`, `show`, `import`, `refresh`, `policy`, `due`, `audit`, `manifest-template`, `import-cotahist` |
| Investments | `investments catalog`, `compare`, `rankings` |
| Experiments | `research experiments list`, `show` |
| Workspaces | `research workspaces list`, `show`, `export` |
| Optimization | `research optimize plan`, `run`, `list`, `show`, `results` |
| Walk-forward | `research walk-forward run`, `list`, `show`, `results` |
| Monte Carlo | `research monte-carlo run`, `list`, `show`, `results` |
| Execution research | `research execution calibrate` |
| Allocation | `allocation plan` |
| Pairs universes | `pairs universes list`, `pairs universe resolve` |
| IBOV snapshots | `pairs snapshots list`, `show`, `backfill` |
| Pairs research | `pairs screen`; `pairs backtests run`, `batch`, `list`, `show`, `results` |
| Pairs jobs | `pairs jobs submit`, `submit-batch`, `list`, `show`, `worker` |

Each leaf command documents its required arguments and defaults through `--help`.

Start the complete browser application with one process:

```bash
uv run iwb system serve --open
# Fast restart after a prior build
uv run iwb system serve --no-build
```

The default bind is `127.0.0.1:8001`; the SPA and `/api` share the same origin. During a build, the
command pins `VITE_API_BASE=/api` so local Vite environment overrides cannot redirect the bundled
SPA to another port. Remote binds are rejected unless `--allow-remote` is combined with an exact
`IWB_ALLOWED_HOSTS` allowlist, TLS certificate/key, and Basic-auth credentials. The password must
contain at least 16 characters:

```bash
export IWB_ALLOWED_HOSTS='workbench.example.test'
export IWB_REMOTE_USERNAME='researcher'
export IWB_REMOTE_PASSWORD='use-a-long-secret-from-a-secret-manager'
uv run iwb system serve --allow-remote --host 0.0.0.0 \
  --tls-certfile /secure/path/fullchain.pem \
  --tls-keyfile /secure/path/privkey.pem
```

The built-in mode is intended for controlled single-user access. Put a supported internet-facing
deployment behind an operational reverse proxy and secret manager.

## First useful workflows

Inspect local readiness and the investment catalog:

```bash
uv run iwb system status
uv run iwb investments catalog
uv run iwb investments catalog --category etfs --format json
uv run iwb investments catalog --search SELIC
```

Compare a guided preset or explicit assets:

```bash
uv run iwb investments compare --preset first_steps
uv run iwb investments compare \
  --assets SELIC_PROXY BOVA11 IVVB11 \
  --start-date 2021-01-01 \
  --monthly-contribution 500 \
  --format json \
  --output reports/comparison.json

uv run iwb investments rankings --preset balanced_b3
```

The terminal summary is intentionally compact. `--format json` exposes the full reproducible
payload. When `--output` is used for a comparison or ranking, the file always receives full JSON.

For custom portfolios or repeatable studies, pass a strict JSON or YAML request:

```yaml
asset_ids: [SELIC_PROXY, BOVA11, IVVB11]
custom_portfolios: []
start_date: "2021-01-01"
end_date: null
initial_capital: 10000
monthly_contribution: 500
benchmark_ids: [selic_cash]
fixed_income_study_mode: auto
fixed_income_tax_treatment: gross
fixed_income_window_frequency: monthly
decision_profile:
  objective: balanced
  horizon_years: 5
  liquidity_need: monthly
  mark_to_market_tolerance: medium
  tax_view: gross
  monthly_income_target: 0
force_download: false
```

```bash
uv run iwb investments compare --request comparison.yaml --output reports/comparison.json
cat comparison-request.json | uv run iwb investments compare --request - --format json
```

Run and inspect backtests:

```bash
uv run iwb config validate --config configs/martingale.yaml
uv run iwb backtest run --config configs/martingale.yaml --no-plot
uv run iwb runs list --limit 10
uv run iwb runs show --run-id <run_id>
uv run iwb runs export --run-id <run_id> --strategy "<strategy>" --output trades.csv
```

Operate detached workers and datasets:

```bash
uv run iwb jobs list --status queued
uv run iwb jobs worker --once
uv run iwb datasets list --limit 20
uv run iwb datasets due
uv run iwb datasets due --execute

# Import one ticker from an untouched official B3 COTAHIST archive.
uv run iwb datasets import-cotahist \
  --archive-path downloads/COTAHIST_A2025.ZIP \
  --ticker PETR4 \
  --output-path data/PETR4-cotahist.parquet

# Enforce the exact ticker, interval, and strongest data-evidence level.
uv run iwb datasets audit \
  --data-path data/PETR4-cotahist.parquet \
  --asset PETR4 --interval 1d \
  --require authoritative_point_in_time
```

Create an explicitly unverified starting manifest for another local dataset with
`iwb datasets manifest-template --data-path <file>`. Filling labels without verifiable source and
temporal receipts does not promote its assurance level.

Run robustness research:

```bash
uv run iwb research optimize plan \
  --config configs/test.yaml \
  --space-file configs/optimization_simple_martingale.yaml
uv run iwb research walk-forward run --config configs/test.yaml
uv run iwb research monte-carlo run \
  --run-id <run_id> \
  --simulations 500 \
  --method moving_block_bootstrap \
  --block-size 5
uv run iwb research experiments list --limit 20

# Fit a bar-level cost profile from observed fills and validate its last 20% untouched.
uv run iwb research execution calibrate \
  --fills-path private/fills.csv \
  --output private/execution-profile.json
```

`moving_block_bootstrap` is the default and preserves short contiguous trade sequences. Omit
`--block-size` to use the automatic value. Fewer than 30 closed trades produce a small-sample
warning.

Use the B3 pairs laboratory:

```bash
uv run iwb pairs universes list
uv run iwb pairs snapshots list
uv run iwb pairs screen --preset ibov_proxy
uv run iwb pairs backtests run --preset ibov_proxy --portfolio-construction risk_parity
uv run iwb pairs jobs submit --preset ibov_proxy
uv run iwb pairs jobs worker --once
```

## Automation contract

- Exit code `0` means success, `1` means an application or input failure, `2` means invalid CLI
  syntax, and `130` means a worker was interrupted by the user.
- Machine consumers should request JSON where the command offers `--format json`.
- `allocation plan --input -` and `investments compare --request -` accept standard input.
- File-writing commands create missing parent directories when supported by their contract.
- Investment comparisons and rankings are historical research outputs, not recommendations.
