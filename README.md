# Investing Workbench v2 (Rust + SOTA UI + AI Assistant)

[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org)
[![React](https://img.shields.io/badge/React-18.2+-61dafb.svg)](https://reactjs.org)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.2+-blue.svg)](https://typescriptlang.org)
[![SQLite WAL](https://img.shields.io/badge/SQLite-WAL-003B57.svg)](https://sqlite.org)

**Investing Workbench v2** is a local-first, single-binary Rust quantitative research and Brazilian investment analysis platform (`iwb.exe`). It embeds a redesigned React + TradingView `lightweight-charts` UI (3 Graphite/Editorial Calm themes, Renda Fixa BR Gross-Up & Mark-to-Market Stress Lab, equal cash-flow comparisons, and Quant Lab), a native `stdio` MCP server (10 `iwb.*` tools + 6 `iwb://` resources), and an Adro Diamond-style AI Research Assistant with deterministic guardrails and zero Docker required.

## Quick Start (v2 Native Rust Single Binary)

```powershell
# 1. Build embedded frontend
cd frontend && npm ci && npm run build && cd ..

# 2. Build optimized Rust binary (embeds frontend/dist)
cargo build --release -p iwb-server

# 3. Run web UI + REST API (http://127.0.0.1:8774)
.\target\release\iwb.exe serve --host 127.0.0.1 --port 8774 --open
```

- **Native Windows Packaging & Task Scheduler Auto-Start**: see [docs/WINDOWS_NATIVE.md](docs/WINDOWS_NATIVE.md) and `scripts/windows/`.
- **Adro Diamond AI Bridge & Cloud API Assistant**: see [docs/ADRO_BRIDGE_INTEGRATION.md](docs/ADRO_BRIDGE_INTEGRATION.md).
- **Native MCP Server (`stdio`)**: run `.\target\release\iwb.exe mcp`.

## Development Status

- The legacy runtime still lives in `src/`.
- The incremental refactor now starts in `src/investing_workbench/`.
- The public product name is now **Investing Workbench**. The primary package path is `src/investing_workbench/`, while legacy imports through `src/bitcoin_martingale/` still work via a compatibility shim.
- Repository-level agent guidance lives in `AGENTS.md`.
- Codex workflows, skills, and review conventions live in `docs/codex_workflows.md`, `docs/code_review.md`, and `.agents/skills/`.
- The concise current-state and direction snapshot lives in `docs/PROJECT_STATUS_AND_DIRECTION.md`.
- Final handoff status and remaining optional backlog live in `docs/FINAL_STATUS.md`.
- The latest Codex resume point for in-progress work lives in `docs/CODEX_HANDOFF.md`.
- Evolution planning for the next product cycle lives in `docs/EVOLUTION_V2.md`.
- The current execution plan for the next cycle lives in `docs/MASTER_PLAN.md`.
- The implemented novice-UX contract and decision-chart rationale live in `docs/NOVICE_UX_REFACTOR.md`.

## 🌟 Features

### 📊 Multiple Trading Strategies
- **Martingale Variants**: Fixed parameter, volatility-adjusted, trailing take-profit, risk-cap, and DCA hybrid approaches
- **Traditional Strategies**: Buy & Hold, DCA, trend following, mean reversion, and breakout trading
- **Extensible Architecture**: Easy to add custom strategies with clean abstractions

### 🚀 Modern Technology Stack
- **Backend**: Python 3.12+ with FastAPI, pandas, and Plotly
- **Frontend**: React 18 + TypeScript with interactive visualizations
- **Data**: calendar-aware Parquet caching with bounded stale-if-error fallback and atomic,
  single-flight refreshes for Yahoo Finance market series
- **Sparse BDR fallback**: when Yahoo returns an unusable BQUA39/BKXI39 history, comparisons use
  the official underlying ETF multiplied by USD/BRL and disclose that BDR liquidity and
  premium/discount are not reproduced
- **Testing**: Comprehensive test suite with pytest and vitest

### 📈 Advanced Analytics
- **Performance Metrics**: CAGR, Sharpe ratio, maximum drawdown, hit rate, profit factor, and more
- **Interactive Charts**: Equity curves, drawdown analysis, allocation heatmaps, and trade markers
- **Risk Management**: Position sizing, layer management, and portfolio exposure tracking
- **Auditable Execution**: Fixed or square-root bar-cost models with fees, spread, volatility,
  volume participation, optional observed-fill calibration, liquidity caps, and auditable fills
- **Temporal Data Receipts**: Strict point-in-time gates and an official B3 COTAHIST importer keep
  data authority separate from reproducibility
- **Cash Yield**: Optional SELIC-based yield on uninvested cash for more realistic returns
- **Export Capabilities**: CSV downloads and HTML reports

### 📊 Market Benchmarks
- **Indices Comparison**: Compare strategies against IBOVESPA (^BVSP), S&P 500 (SPY), and other market indices
- **Multi-Asset Support**: Include Ethereum (ETH-USD), Nasdaq 100 (QQQ), and custom tickers
- **SELIC Benchmark**: Use real SELIC rates as fixed income benchmark
- **Buy & Hold Reference**: Automatic Bitcoin buy-and-hold comparison
- **Performance Metrics**: Calculate CAGR, Sharpe ratio, and drawdown for all benchmarks
- **Visual Comparison**: Side-by-side charts and ranking tables

### 💼 Didactic B3 Investment Comparison
- **Goal-first workspace**: Compare investments starting from a plain-language question: “if I had invested here, what would my money have become?”
- **Cross-asset comparison on B3**: Side-by-side comparisons across Brazilian stocks, ETFs, FIIs, international exposure via BDR/ETF on B3, and a SELIC cash proxy
- **Same cash-flow schedule**: Apply the same initial capital and monthly contribution plan to every alternative for a fair comparison
- **Curated starter presets**: Built-in presets such as `Primeiros passos`, `Balanceado B3`, `Renda e defensividade`, and `Global pela B3`
- **Guided model portfolios**: Includes `Carteira 40+ (video)` in both the original interpretation and an operational B3-proxy version inspired by Raul Sena's “investir depois dos 40” allocation
- **Fixed-income studies**: Compare CDI, IDkA duration indexes, Tesouro Direto rolling strategies, and NTN-B ETFs while keeping index evidence separate from investable products
- **Methodology and decision panels**: Explain what each evidence type measures, how to think about fixed-income choices, and which historical winner fits each objective
- **Decision profile**: Rank explanations by objective, horizon, liquidity need, mark-to-market tolerance, tax view, and monthly income target
- **Goal scenarios**: Translate the same comparison into income capacity, retirement real-return, capital preservation, and wealth accumulation views
- **Decision charts**: Compare wealth, real return versus volatility, drawdown, and Monte Carlo uncertainty with accessible data tables
- **Didactic summaries**: Show class leaders, beat-the-SELIC counts, benchmark gaps, and simple insights instead of only raw quant metrics
- **Interactive charts**: Clickable legends let the user isolate one asset or benchmark visually

### 🇧🇷 B3 Research Labs
- **Pairs Trading B3**: Cointegration screener, batch backtests, and robustness comparisons for long-short research on Brazilian equities
- **Universe Builder**: Curated IBOV proxy presets, an official `ibov_historical` preset resolved from B3 BDI PDFs, plus custom B3 tickers, quality diagnostics, and short-eligibility heuristics
- **Better Local Benchmarks**: BOVA11, ^BVSP, equal-weight universe, and SELIC cash proxy available in the pairs workflow
- **Data Quality Dashboard**: Coverage, liquidity, price, and proxy borrow diagnostics exposed through API, CLI, and frontend
- **Versioned Snapshot Cache**: Official IBOV snapshots imported from B3 are cached under `data/index_universes/ibov/` by resolved as-of date
- **Dynamic IBOV Reconstitution**: Backtests using `ibov_historical` can rotate the universe across later official B3 rebalance snapshots inside the same run, with the executed segment plan persisted in the result payload
- **Snapshot Tooling**: API and CLI commands can list, inspect, and backfill cached official IBOV snapshots for auditability and offline reuse
- **Borrow Snapshot Overrides**: Universe diagnostics and backtests can load a local CSV with per-ticker borrow rate, short availability, and margin haircut overrides
- **Portfolio Construction Controls**: Pairs backtests now support `equal_notional` and `risk_parity` sizing plus explicit gross, net, and sector concentration caps

### 🎯 Production-Ready Features
- **RESTful API**: Full API for integration with external systems
- **LLM-native MCP**: Ten typed tools and explicit evidence resources over local `stdio`, with
  bounded outputs, path containment, and idempotent backtest jobs
- **Web Interface**: Intuitive React-based UI with dark mode support
- **Configuration-Driven**: YAML-based configuration for flexible parameter testing
- **Data Persistence**: Intelligent caching and data validation

## 🏗️ Architecture Overview

```
investing-workbench/
├── src/                              # Legacy-compatible Python runtime and entrypoints
│   ├── api/                          # FastAPI web backend
│   ├── strategies/                   # Current strategy implementations
│   ├── engine.py                     # Legacy-compatible engine entrypoint
│   └── cli.py                        # Legacy-compatible CLI entrypoint
├── src/investing_workbench/           # Application/domain/infrastructure and API/CLI/MCP adapters
├── frontend/                         # React + TypeScript research workspace
├── configs/                          # Strategy and optimization presets
├── tests/                            # Backend test suite
├── data/                             # Managed datasets and caches
│   └── index_universes/              # Cached official index-universe snapshots
├── runs/                             # Persisted backtest artifacts
├── pairs_backtests/                  # Persisted B3 pairs-trading artifacts
├── optimizations/                    # Persisted optimization artifacts
├── walkforward/                      # Persisted walk-forward artifacts
├── montecarlo/                       # Persisted Monte Carlo artifacts
├── allocation_workspaces/           # Persisted portfolio rebalance workspaces
└── docs/                             # Product, architecture, and workflow documentation
```

## 🚀 Quick Start

### Option 1: Interactive Web UI (Recommended)

1. **Install once**
```bash
git clone <repository-url>
cd investing-workbench
uv sync --extra dev
cd frontend
nvm use  # or any Node 22.x runtime that honors frontend/.nvmrc
npm install
cd ..
```

2. **Build and start everything**

```bash
uv run iwb system serve --open
# equivalent: make start
```

The command builds the frontend, serves it with the API in one loopback-only process, and uses the
same-origin `/api` contract. Open **http://127.0.0.1:8001**. Use `--no-build` to reuse an existing
`frontend/dist` during quick restarts. The unified build pins `VITE_API_BASE=/api`, so a local Vite
development override cannot redirect the published interface to another backend port.

Non-loopback access is opt-in and requires an exact host allowlist, HTTPS certificate/key, and a
long Basic-auth password. See [CLI reference](docs/CLI_REFERENCE.md) for the complete secure command.

For frontend development with hot reload, run the API on the proxy's canonical port and Vite in a
second terminal:

```bash
uv run uvicorn src.api.main:app --reload --host 127.0.0.1 --port 18001
cd frontend && npm run dev
```

`frontend/.env` is intentionally ignored. Keep only non-secret local settings there and update
`frontend/.env.example` whenever a required frontend variable is introduced. Set `VITE_API_BASE`
only for a separate Vite development session; `iwb system serve` always uses the same-origin API.

If you want heavy async jobs to run outside the API process, start the backend in detached mode and
run a dedicated worker:

```bash
export BITCOIN_MARTINGALE_BACKTEST_JOB_EXECUTION_MODE=detached
uv run iwb system serve

# Open another terminal
uv run python -m src backtest-jobs-worker --poll-interval 1.0

# Run this worker too if you queue async B3 pairs jobs
uv run python -m src pairs-backtest-jobs-worker --poll-interval 1.0
```

3. **Access Web Interface**
- Open **http://127.0.0.1:8001** (or `http://localhost:5173` in hot-reload mode)
- Open **Investimentos** in the main navigation to compare B3 alternatives with the same capital and aporte schedule
- Use the preset **Carteira 40+ (video)** to compare the video-inspired allocation against `SELIC`, `BOVA11`, and other B3 alternatives
- Select configuration (aggressive, conservative, martingale)
- Adjust parameters and run backtests
- Explore interactive charts and export results

### Option 2: Command Line Interface

```bash
# Discover the complete task-oriented CLI
uv run iwb --help

# Check local readiness and list investments
uv run iwb system status
uv run iwb investments catalog

# Compare a beginner preset
uv run iwb investments compare --preset first_steps

# Run specific strategies and inspect persisted runs
uv run iwb backtest run --config configs/aggressive.yaml --strategies "Risk-Cap Martingale"
uv run iwb runs list

# Open contextual help for any area or command
uv run iwb research --help
uv run iwb pairs backtests run --help
```

`investing-workbench` is the long executable name and `python -m src` remains compatible. See the
[complete CLI reference](docs/CLI_REFERENCE.md) for the command tree, JSON/YAML request files,
automation exit codes, workers, datasets, research, allocation, and pairs workflows.

### Option 3: MCP for LLM Clients

Investing Workbench exposes a curated local MCP server for model-driven catalog search,
investment comparison, rankings, dataset provenance, persisted runs, and idempotent backtest jobs:

```bash
uv sync --extra dev
uv run iwb-mcp
```

`iwb-mcp` communicates over `stdio`, so it waits for an MCP host instead of showing an interactive
prompt. Configure the host to launch it from the repository root:

```json
{
  "mcpServers": {
    "investing-workbench": {
      "command": "uv",
      "args": [
        "--directory",
        "/ABSOLUTE/PATH/TO/investing-workbench",
        "run",
        "iwb-mcp"
      ]
    }
  }
}
```

The MCP adapter calls application services directly; it does not shell out to the CLI or require
the web server. See the [complete MCP reference](docs/MCP_REFERENCE.md) for the tool/resource map,
request examples, safety boundaries, client template, and validation command.

### Development Checks

```bash
make backend-test
make backend-lint
make backend-format
make backend-type
make frontend-lint
make frontend-test
make frontend-build
```

Direct equivalents:

```bash
uv run pytest -q
uv run ruff check src/api src/investing_workbench tests
uv run python -m black --check src/api src/investing_workbench tests
uv run mypy src/investing_workbench
cd frontend && npm run lint
cd frontend && npm test -- --run
cd frontend && npm run api:check
cd frontend && npm run build
```

The FastAPI schema is committed at `contracts/openapi.json`; the frontend types in
`frontend/src/types/generated-api.ts` are generated from it. After changing an endpoint or
Pydantic contract, run `cd frontend && npm run api:generate`. Do not edit either generated file
manually. CI runs `npm run api:check` to reject contract drift.

### Persisted Runs

- Every `POST /backtest` call now persists a run manifest and serialized response under `runs/<run_id>/`.
- Heavy backtests can also be queued through `POST /backtest/jobs`, then monitored with `GET /backtest/jobs` and `GET /backtest/jobs/{job_id}`.
- Async jobs support cancellation and retry through `POST /backtest/jobs/{job_id}/cancel` and `POST /backtest/jobs/{job_id}/resume`.
- Job metadata uses transactional local SQLite storage with expiring worker leases, heartbeats, and fencing tokens; a restart never steals work from a live worker and safely recovers expired executions.
- Async job submissions accept an optional `Idempotency-Key` header so a retried identical request returns the original job instead of duplicating work.
- Async jobs can also run in detached mode through `BITCOIN_MARTINGALE_BACKTEST_JOB_EXECUTION_MODE=detached` plus `python -m src backtest-jobs-worker`.
- Completed async jobs expose the same persisted payload contract through `GET /backtest/jobs/{job_id}/response`.
- The API response includes `run_info.run_id`, `artifact_dir`, artifact paths, and a `data_fingerprint`.
- The API exposes `GET /runs`, `GET /runs/{run_id}`, `GET /runs/{run_id}/response`, `GET /runs/{run_id}/config`, `GET /runs/{run_id}/data-profile`, and `GET /runs/{run_id}/report.html`.
- Trades can be exported from a persisted run with `GET /runs/{run_id}/strategies/{strategy_name}/trades.csv`.
- The legacy route `GET /reports/{strategy}/download` now downloads trades for the newest persisted run containing that strategy.
- The frontend can now select up to 3 persisted runs and compare their best-performing strategies side by side.
- The frontend `Operacao` workspace now includes a Backtest Jobs panel with queue status, progress, cancellation, and resume controls.
- Persisted runs can also be shared and reopened directly via `?run=<run_id>` links in the frontend.
- The frontend now exports the current results workspace as PNG and downloads persisted HTML reports directly.
- The frontend now lazy-loads heavy analytics panels and vendor bundles, reducing the initial application payload.
- The frontend dependency stack is hardened, the production build is clean, and `npm audit` is currently at `0 vulnerabilities`.
- Frontend scripts now pin the supported runtime to Node 22.x through `frontend/.nvmrc`, `frontend/.node-version`, and `package.json` engines.
- The frontend CI job now uses the same pinned Node 22.x runtime as the local developer workflow, so `npm run validate` matches GitHub Actions behavior.
- CI also serves the built frontend and runs Playwright in desktop/mobile Chromium against deterministic Compare, Simulate and Results journeys; the HTML report and failure diagnostics are retained as workflow artifacts.
- The CLI now includes `python -m src runs-list`, `python -m src runs-show --run-id <id>`, `python -m src runs-config --run-id <id>`, and `python -m src runs-export-csv --run-id <id> --strategy "<name>"`.
- The CLI now includes `python -m src backtest-jobs-list`, `python -m src backtest-jobs-show --job-id <id>`, and `python -m src backtest-jobs-worker --once|--poll-interval <seconds>`.
- Optimization planning is available with `python -m src optimize-plan --config configs/test.yaml --strategies "Simple Martingale" --space-file configs/optimization_simple_martingale.yaml`.
- Optimization execution is now persisted with `python -m src optimize-run --config configs/test.yaml --strategies "Simple Martingale" --space-file configs/optimization_simple_martingale.yaml --objective total_return`.
- Persisted optimization jobs can be inspected with `python -m src optimizations-list`, `python -m src optimizations-show --optimization-id <id>`, and `python -m src optimizations-results --optimization-id <id>`.
- The frontend now includes an Optimization Lab for planning, executing, and reviewing optimization jobs directly from the UI.
- Walk-forward validation is now available with `python -m src walkforward-run --config configs/test.yaml --strategies "Simple Martingale" --train-days 45 --test-days 20 --step-days 20`.
- Monte Carlo robustness analysis is now available with `python -m src montecarlo-run --config configs/test.yaml --strategies "Simple Martingale" --simulations 500 --method moving_block_bootstrap`.
- Persisted Monte Carlo jobs can be inspected with `python -m src montecarlo-list`, `python -m src montecarlo-show --montecarlo-id <id>`, and `python -m src montecarlo-results --montecarlo-id <id>`.
- The frontend now includes Walk-Forward Lab, Monte Carlo Lab, and a dedicated Pairs Trading B3 workspace for executing and reviewing robustness jobs directly from the UI.
- The platform now exposes B3 pairs-trading through `GET /pairs/universes`, `GET /pairs/ibov-snapshots`, `GET /pairs/ibov-snapshots/{as_of_date}`, `POST /pairs/ibov-snapshots/backfill`, `POST /pairs/universe/resolve`, `POST /pairs/screener`, `POST /pairs/backtests`, `POST /pairs/backtests/jobs`, `POST /pairs/backtests/jobs/batch`, `GET /pairs/backtests/jobs`, `GET /pairs/backtests/jobs/{job_id}`, `GET /pairs/backtests`, and `GET /pairs/backtests/{pairs_backtest_id}/results`.
- `ibov_historical` resolves official B3 IBOV snapshots from BDI PDFs, caches the parsed constituents locally, and automatically reconstitutes the universe across later official snapshots when the backtest period spans multiple B3 review windows.
- The curated pairs presets now also include tighter sector sleeves such as `banks_core`, `oil_gas_core`, `metals_core`, and `consumer_domestic_core` for more disciplined pair discovery.
- `pairs-backtest` and `pairs-backtest-batch` now accept portfolio controls such as `--portfolio-construction risk_parity`, `--target-pair-volatility-annual`, `--max-gross-exposure-pct`, `--max-net-exposure-pct`, `--max-sector-pairs`, and `--borrow-snapshot-path`.
- Async pairs jobs support the same queue lifecycle as core backtests, including `cancel`, `resume`, detached worker execution, persisted progress events, and `GET /pairs/backtests/jobs/{job_id}/response` once the linked result is ready.
- The CLI now includes `python -m src pairs-universes`, `python -m src pairs-ibov-snapshots`, `python -m src pairs-ibov-snapshot-show --as-of-date YYYY-MM-DD`, `python -m src pairs-ibov-snapshots-backfill --start-date YYYY-MM-DD --end-date YYYY-MM-DD`, `python -m src pairs-universe-resolve`, `python -m src pairs-screen`, `python -m src pairs-backtest`, `python -m src pairs-backtest-batch`, `python -m src pairs-backtest-job`, `python -m src pairs-backtest-job-batch`, `python -m src pairs-backtest-jobs-list`, `python -m src pairs-backtest-jobs-show --job-id <id>`, `python -m src pairs-backtest-jobs-worker`, and `python -m src pairs-backtests-list`.
- Borrow snapshot CSVs passed through `borrow_snapshot_path` are now copied into the managed dataset catalog as `data/pairs_borrow__*.csv`, tracked with provenance, and exposed through the Dataset Manager alongside other governed datasets. Pairs universe diagnostics keep the original `borrow_snapshot_path` and also expose `borrow_snapshot_managed_path` plus `borrow_snapshot_dataset_id`.
- The frontend now includes a unified Research Overview panel that summarizes persisted optimization, walk-forward, and Monte Carlo workflows in one place.
- The platform now exposes a normalized experiment registry through `GET /experiments`, `GET /experiments/{experiment_type}/{experiment_id}`, `python -m src experiments-list`, and `python -m src experiments-show`, and it now includes persisted B3 pairs artifacts under `experiment_type=pairs_backtest`.
- Curated research workspaces can now be saved, reopened, edited, imported, and exported across API, CLI, and frontend.
- The API now exposes `GET /research-workspaces`, `POST /research-workspaces`, `GET /research-workspaces/{workspace_id}`, `PATCH /research-workspaces/{workspace_id}`, `POST /research-workspaces/import`, and `GET /research-workspaces/{workspace_id}/report?format=json|markdown|html`.
- The CLI now includes `python -m src research-workspaces-list`, `python -m src research-workspaces-show --workspace-id <id>`, and `python -m src research-workspaces-export --workspace-id <id> --format markdown|html|json`.
- The frontend now includes Saved Research Workspaces with search, sorting, metadata editing, import/export, executive snapshots, and a dedicated Report View backed by the same server-side report contract used by the API and CLI.
- The Pairs Trading workspace now exposes rejection diagnostics in the screener, alpha decomposition in scenario summaries, and a research batch builder for sensitivity runs directly from the UI.
- The main navigation now includes **Investimentos**, a didactic comparison workspace backed by `GET /investments/catalog` and `POST /investments/compare`.
- The investments catalog now also exposes guided model portfolios with component weights, implementation notes, and monthly rebalancing metadata for educational simulations such as `Carteira 40+ (video)`.
- The Investments workspace compares B3-listed stocks, ETFs, FIIs, international exposure via B3, and a SELIC proxy under the same initial capital and monthly contribution plan.
- The comparison API returns ranked results, benchmark curves, class summaries, and beginner-friendly highlights such as “how many alternatives beat SELIC.”
- The comparison API now accepts `decision_profile` and returns `methodology_guide`, `fixed_income_decision_guide`, and `portfolio_objective_summary` so the UI can explain assumptions and decisions without hard-coding the story.
- The platform now exposes a Dataset Manager across API, CLI, and frontend for inspecting local `data/` assets and applying one to the current backtest request.
- The Dataset Manager now supports importing local CSV/Parquet files into `data/`, refreshing supported cached datasets, and exposing richer validation diagnostics.
- The frontend now includes a Research Drilldown panel that cross-checks optimization winners against walk-forward behavior and Monte Carlo tail risk.
- Datasets now keep provenance metadata and event history, so imports and refreshes are auditable through the API and Dataset Manager.
- Supported datasets can now store a persisted refresh policy, show when they are due, and be refreshed in batch through the API, CLI, and Dataset Manager.
- The frontend now includes a guided interpretation panel that explains return vs risk trade-offs and helps users read each run more critically.
- The quick actions panel now exports a full JSON project bundle with request, response, artifacts, and warnings for the current run.
- Portfolio allocation planning is now available through `POST /allocations/rebalance-plan` and `python -m src allocations-plan --input allocation.json`.
- A lightweight platform status snapshot is now available through `GET /system/status` and `python -m src system-status --format text|json`, including async `job_counts`, execution mode, worker runtime capacity, and the latest persisted backtest and pairs-trading artifact ids.
- Saved allocation workspaces are now available through `GET|POST /allocations/workspaces`, `GET|PATCH /allocations/workspaces/{workspace_id}`, and `POST /allocations/workspaces/import`, with a dedicated `Alocacao` section in the frontend.

### Option 3: Python API

```python
from src.config import AppConfig
from src.data import get_data
from src.engine import BacktestEngine
from src.strategies.martingale_fixed import MartingaleFixedStrategy

# Load data
data = get_data(start="2020-01-01", end="2023-12-01")

# Setup strategy
strategy = MartingaleFixedStrategy(
    base_bet=500.0,
    multiplier=2.0,
    drop_step=0.10,
    take_profit=0.15,
    max_layers=10
)

# Run backtest (optional: enable cash yield)
engine = BacktestEngine(
    initial_cash=30000.0,
    apply_cash_yield=True,        # Enable SELIC-based cash yield
    selic_rate_annual=0.13,       # 13% annual rate
    yield_frequency="monthly"     # Monthly compounding
)
results = engine.run(data, strategy)
```

## 📋 Available Strategies

### Martingale Strategies

| Strategy | Description | Risk Level | Best For |
|----------|-------------|------------|----------|
| **Fixed Martingale** | Classic Martingale with fixed parameters | High | Volatile markets |
| **Volatility-Adjusted** | Dynamic sizing based on market volatility | Medium-High | Variable volatility |
| **Trailing TP** | Martingale with trailing take-profit stops | Medium | Trending markets |
| **Risk-Cap** | Advanced risk management with position limits | Medium | Risk-averse trading |
| **DCA Hybrid** | Combines DCA with limited Martingale layers | Low-Medium | Long-term accumulation |
| **ATR-Based Martingale** | Volatility sizing using Average True Range | Medium | Adaptive markets |

### Traditional Strategies

| Strategy | Description | Risk Level | Best For |
|----------|-------------|------------|----------|
| **Buy & Hold** | Simple baseline strategy | Low | Market exposure |
| **Monthly/Weekly DCA** | Fixed periodic purchases | Low | Long-term investing |
| **Trend Following** | Moving average crossover signals (Fast/Slow MA Cross) | Medium | Trending markets |
| **Mean Reversion** | Bollinger Bands and Simple MA reversal signals | Medium | Range-bound markets |
| **Breakout Trading** | Breakout from support/resistance levels | High | Momentum trading |

## ⚙️ Configuration

### Strategy Configuration

Configuration files use YAML format for easy editing:

```yaml
# configs/aggressive.yaml
backtest:
  initial_capital: 30000.0
  start_date: "2020-01-01"
  end_date: null  # Use current date
  data_source: "BTC-BRL"
  data_interval: "1d"
  apply_cash_yield: false     # Optional: Enable SELIC cash yield
  selic_rate_annual: 0.13    # Annual SELIC rate (13%)
  yield_frequency: "monthly"  # Compounding frequency
  fee_rate: 0.0003            # Optional: percentage fee per trade
  buy_slippage: 0.0005        # Optional: buy-side execution slippage
  sell_slippage: 0.0005       # Optional: sell-side execution slippage
  execution_cost_model: "square_root"  # Optional: fixed or square_root
  spread_bps: 10.0             # Full quoted spread; the engine charges half per side
  impact_coefficient: 0.5      # Volatility × sqrt(volume participation) sensitivity
  impact_fallback_bps: 10.0    # Used when bar evidence is unavailable
  max_impact_bps: 500.0        # Hard adverse-impact cap
  max_volume_participation: 0.10  # Optional: cap fill size to 10% of bar volume
  allow_partial_fills: true

strategies:
  - name: "Risk-Cap Martingale"
    class_path: "strategies.martingale_risk_cap.MartingaleRiskCapStrategy"
    parameters:
      base_bet: 750.0           # Initial investment
      multiplier: 2.5           # Layer multiplier
      drop_step: 0.08          # 8% drop triggers new layer
      take_profit: 0.12        # 12% take profit per layer
      max_layers: 12           # Maximum concurrent layers
      max_position_pct: 0.85   # Max 85% portfolio exposure
```

### Benchmark Configuration

Add market benchmarks to compare strategy performance:

```yaml
# configs/martingale.yaml
backtest:
  # ... existing configuration ...

  # Market benchmarks
  benchmarks:
    - ticker: "^BVSP"            # Bovespa Index
      name: "IBOVESPA"           # Display name
      enabled: true              # Include in backtest
    - ticker: "SPY"              # S&P 500 ETF
      name: "S&P 500"            # Display name
      enabled: false             # Disabled by default
    - ticker: "ETH-USD"          # Ethereum
      name: "Ethereum"           # Display name
      enabled: false

  # Built-in benchmarks
  include_selic_benchmark: false  # Include SELIC as benchmark
  include_buy_hold_benchmark: true  # Include BTC Buy & Hold
```

#### Supported Benchmark Tickers

| Category | Ticker | Description |
|----------|--------|-------------|
| **Brazilian** | `^BVSP` | Bovespa Index |
| **US Indices** | `SPY` | S&P 500 ETF |
| | `QQQ` | Nasdaq 100 ETF |
| | `VTI` | Total Stock Market ETF |
| **Cryptocurrencies** | `ETH-USD` | Ethereum |
| | `BNB-USD` | Binance Coin |
| **International** | `EWZ` | Brazil ETF (US) |
| | `EFA` | EAFE Index ETF |
| **Commodities** | `GLD` | Gold ETF |
| | `SLV` | Silver ETF |

#### Using Benchmarks

**Via Configuration File:**
```yaml
benchmarks:
  - ticker: "^BVSP"
    name: "IBOVESPA"
    enabled: true
```

**Via Command Line:**
```bash
python -m src run --config configs/martingale.yaml \
  --benchmarks "^BVSP" "SPY" "ETH-USD" \
  --include-selic-benchmark
```

**Via API:**
```json
{
  "benchmarks": ["^BVSP", "SPY"],
  "include_selic_benchmark": true,
  "include_buy_hold_benchmark": true
}
```

**Via Web Interface:**
1. Go to "Benchmarks de Mercado" section
2. Enter tickers (e.g., `^BVSP, SPY, ETH-USD`)
3. Enable SELIC benchmark if desired
4. Run backtest with benchmarks included

### Parameter Guidelines

| Parameter | Range | Typical Values | Effect |
|-----------|-------|----------------|--------|
| **base_bet** | $100-$2000 | $500-$1000 | Initial position size |
| **multiplier** | 1.5-3.0 | 2.0-2.5 | Layer growth rate |
| **drop_step** | 5%-15% | 8%-12% | New layer trigger |
| **take_profit** | 10%-25% | 12%-18% | Exit target |
| **max_layers** | 3-15 | 6-10 | Risk control |

### Available Configurations

- **`configs/aggressive.yaml`**: High-risk, high-reward parameters
- **`configs/conservative.yaml`**: Low-risk, capital preservation focus
- **`configs/martingale.yaml`**: Standard Martingale configurations
- **`configs/classic_strategies.yaml`**: Traditional trading strategies
- **`configs/test.yaml`**: Quick testing configuration

## ⚡ Execution Model

### Realistic Trade Execution

The framework implements a conservative execution model to avoid look-ahead bias and unrealistic backtesting results:

- **Causal Signals**: Close-dependent signals use only completed data and execute no earlier than the next candle open
- **Known Orders**: Limit/stop levels known before a candle may fill at the target or a conservative gap-open price
- **Transaction Costs**: Percentage fees and fixed fees can be applied directly in the engine
- **Variable Impact**: Optional spread/volatility/participation costs decompose every fill and can
  be calibrated from observed fills on a chronological holdout
- **Liquidity Constraints**: Optional participation caps can limit how much of each bar volume is executable
- **Partial Fill Support**: Orders can be partially filled or rejected when liquidity is insufficient
- **Audit Trail**: Each fill, partial fill, and rejection is recorded in `execution_log`
- **Decision Surface**: Runs also expose `execution_summary` and human-readable `warnings` when liquidity assumptions affect results
- **No Perfect Fills**: Eliminates unrealistic perfect-timing assumptions common in backtesting

### Execution Parameters

| Parameter | Default | Description | Impact |
|-----------|---------|-------------|--------|
| `fee_rate` | 0.0 | Percentage fee applied to each trade | Models exchange and broker costs |
| `fixed_fee` | 0.0 | Fixed cash cost per executed order | Captures ticket-like fees |
| `buy_slippage` | 0.0 | Positive slippage applied to buy executions | Avoids optimistic entry prices |
| `sell_slippage` | 0.0 | Negative slippage applied to sell executions | Avoids optimistic exit prices |
| `execution_cost_model` | `fixed` | `fixed` or bar-level `square_root` sensitivity | Selects the cost policy without changing strategy logic |
| `spread_bps` | 0.0 | Full quoted spread in basis points | Charges half the spread on each fill |
| `impact_coefficient` | 0.5 | Scale for volatility × square-root participation | Adds nonlinear adverse impact |
| `execution_calibration_path` | `None` | Verified observed-fill calibration profile | Applies only when holdout error beats a fixed baseline |
| `max_volume_participation` | `None` | Max share of bar volume available to the strategy | Enforces liquidity realism |
| `allow_partial_fills` | `True` | Allows orders to fill only the executable quantity | Preserves liquidity constraints without forcing rejection |
| `min_fill_quantity` | 0.0 | Minimum quantity required for a partial fill | Avoids dust fills |
| `price_source` | Order dependent | Next open for close signals; gap-aware target/open for known orders | Prevents same-close hindsight |
| `signal_source` | Prior state plus OHLC | Completed close for decisions; range for pre-existing levels | Preserves causal timing |

When `max_volume_participation` is configured, the engine uses bar volume to cap executable quantity. If the requested size exceeds available liquidity, the order is partially filled when `allow_partial_fills=True` and rejected otherwise. The resulting `execution_log`, `execution_summary`, and `warnings` make those assumptions explicit in every run artifact.

Each persisted run also receives an exploratory/controlled/calibrated evidence label. It remains
non-execution-grade until sealed strategy holdout and forward paper/live reconciliation evidence
exists. OHLCV bars still cannot reconstruct intrabar order, queue position, spread path, or an
order book. See
[`docs/SIMULATION_VALIDATION.md`](docs/SIMULATION_VALIDATION.md) for the complete methodology,
validation scope, and residual limits.

## 📊 Performance Metrics

The framework calculates comprehensive performance metrics:

### Return Metrics
- **Total Return**: Overall portfolio return percentage
- **CAGR**: Compound Annual Growth Rate
- **Annualized Return**: Year-over-year performance

### Risk Metrics
- **Maximum Drawdown**: Largest peak-to-trough decline
- **Sharpe Ratio**: Risk-adjusted returns
- **Sortino Ratio**: Downside risk-adjusted returns
- **Volatility**: Annualized standard deviation

### Trading Metrics
- **Hit Rate**: Percentage of profitable trades
- **Profit Factor**: Total profit / total loss
- **Average Trade PnL**: Mean profit/loss per trade
- **Win/Loss Ratio**: Average win / average loss

### Portfolio Metrics
- **Total Trades**: Number of executed trades
- **Open Layers**: Current open positions
- **Portfolio Exposure**: Percentage of capital invested

## 💰 Cash Yield Feature

### Overview

The framework includes an optional cash yield feature that applies SELIC-based interest to uninvested cash, providing more realistic backtesting results by accounting for the time value of money. This is particularly relevant for Brazilian investors where SELIC is the benchmark interest rate.

### How It Works

- **Monthly Compounding**: Interest is calculated and applied monthly based on the available cash balance
- **Two Modes**:
  - **Fixed Rate**: Uses the annual SELIC rate (default: 13%) with monthly compounding
  - **Real SELIC**: Uses actual monthly SELIC rates from Banco Central do Brasil data
- **Cash-Only**: Only applies to uninvested cash (not allocated to open positions)
- **Optional**: Disabled by default to maintain backward compatibility

### Configuration

Add cash yield parameters to your YAML configuration:

```yaml
# configs/martingale.yaml
backtest:
  initial_capital: 30000.0
  start_date: "2020-01-01"
  end_date: null
  apply_cash_yield: true        # Enable cash yield
  selic_rate_annual: 0.13      # 13% annual SELIC rate (fallback)
  yield_frequency: "monthly"    # Monthly compounding
  use_real_selic: false        # Use real monthly SELIC rates
  selic_path: "data/selic.csv" # Path to SELIC data file
  selic_fallback_rate: 0.13    # Annual fallback when real data unavailable

strategies:
  - name: "Fixed Martingale"
    # ... strategy parameters
```

### CLI Usage

Enable cash yield via command line:

```bash
# Enable cash yield with default fixed SELIC rate (13%)
python -m src run --config configs/martingale.yaml --apply-cash-yield

# Custom fixed SELIC rate
python -m src run --config configs/martingale.yaml --apply-cash-yield --selic-rate 0.1275

# Enable real monthly SELIC rates (downloads/creates data/selic.csv)
python -m src run --config configs/martingale.yaml --apply-cash-yield --use-real-selic

# Custom SELIC data file path
python -m src run --config configs/martingale.yaml --apply-cash-yield --use-real-selic --selic-path data/my_selic.csv

# Custom fallback rate when real data unavailable
python -m src run --config configs/martingale.yaml --apply-cash-yield --use-real-selic --selic-fallback-rate 0.11

# Run with quiet output to see interest earned in summary
python -m src run --config configs/martingale.yaml --apply-cash-yield --use-real-selic
```

### API Usage

Include cash yield parameters in API requests:

```json
{
  "config_path": "configs/martingale.yaml",
  "apply_cash_yield": true,
  "selic_rate_annual": 0.13,
  "use_real_selic": true,
  "selic_path": "data/selic.csv",
  "selic_fallback_rate": 0.13,
  "start_date": "2020-01-01",
  "end_date": "2023-12-31"
}
```

### Impact on Results

When enabled, cash yield:
- **Increases Returns**: Adds interest income to total returns
- **Reduces Drawdown**: Cash cushion provides some protection during market downturns
- **Improves Metrics**: Can enhance risk-adjusted metrics like Sharpe ratio
- **Realistic Modeling**: Better represents actual investment returns in Brazil

### Real SELIC Data

The framework supports real monthly SELIC rates from Banco Central do Brasil.
When `--use-real-selic` is enabled, the monthly file is now derived from the
official daily SELIC series and compounded into an effective monthly rate before
it is applied to cash. This avoids treating the BCB annualized `1178` series as
if it were already a monthly return.

**Automatic Download**:
```bash
# Install required library for downloading real data
pip install bcb

# The framework will automatically attempt to download real SELIC data
# from SGS (Sistema Gerenciador de Séries Temporais) when --use-real-selic is used
```

**Data Format**:
- Expected file: `data/selic.csv`
- Columns: `year`, `month`, `rate` (decimal monthly rate)
- Example row: `2023, 1, 0.0108` (1.08% monthly for January 2023)

**Fallback Behavior**:
- If download fails or file is missing → Generates fake data
- If month/year not found → Uses last available rate
- If no data available → Uses configured annual rate converted to monthly

**Manual SELIC Data**:
You can create your own SELIC file with historical data:
```csv
year,month,rate
2023,1,0.0108
2023,2,0.0108
2023,3,0.0111
# ... more months
```

### Example Results

```
=== Fixed Martingale Performance ===
Total Return: 45.23%
CAGR: 12.84%
Max Drawdown: -18.45%
Sharpe Ratio: 1.23
Total Interest Earned: $2,847.32  # Cash yield contribution
Total Trades: 89
```

## 🔧 Development Guide

### Adding New Strategies

1. **Create Strategy Class**
```python
# src/strategies/my_strategy.py
from .base import MartingaleStrategy

class MyCustomStrategy(MartingaleStrategy):
    def __init__(self, custom_param: float = 1.0, **kwargs):
        super().__init__(**kwargs)
        self.custom_param = custom_param

    def on_bar(self, timestamp, data, engine) -> Optional[str]:
        """Implement your trading logic here"""
        return "BUY" or "SELL" or None
```

2. **Add to Configuration**
```yaml
strategies:
  - name: "My Custom Strategy"
    class_path: "strategies.my_strategy.MyCustomStrategy"
    parameters:
      custom_param: 1.5
      base_bet: 500.0
```

3. **Write Tests**
```python
# tests/test_my_strategy.py
import pytest
from src.strategies.my_strategy import MyCustomStrategy

def test_my_strategy():
    strategy = MyCustomStrategy(custom_param=1.5)
    # Add test logic here
```

### API Development

Add new endpoints in `src/api/main.py`:

```python
@app.get("/custom-endpoint")
async def custom_endpoint():
    """Custom API endpoint"""
    return {"message": "Custom response"}
```

### Frontend Development

Add new components in `frontend/src/components/`:

```typescript
// components/MyComponent.tsx
import React from 'react';

export const MyComponent: React.FC = () => {
  return <div>My Custom Component</div>;
};
```

## 🧪 Testing

### Running Tests

```bash
# Python backend tests
python -m pytest tests/ -v

# Frontend tests
cd frontend && npm test

# Coverage report
python -m pytest tests/ --cov=src --cov-report=html
```

### Test Structure

```
tests/
├── test_api.py              # API endpoint tests
├── test_engine.py           # Backtest engine tests
├── test_strategies.py       # Strategy logic tests
├── test_metrics.py          # Performance metrics tests
└── test_plots.py            # Visualization tests
```

## 📈 API Reference

### REST API Endpoints

#### List Configurations
```http
GET /configs
```
Returns available configuration profiles with strategy lists.

#### Run Backtest
```http
POST /backtest
Content-Type: application/json

{
  "config_path": "configs/aggressive.yaml",
  "strategies": ["Risk-Cap Martingale"],
  "start_date": "2020-01-01",
  "end_date": "2023-12-31",
  "initial_capital": 30000,
  "force_download": false,
  "apply_cash_yield": true,
  "selic_rate_annual": 0.13,
  "fee_rate": 0.0003,
  "buy_slippage": 0.0005,
  "sell_slippage": 0.0005,
  "max_volume_participation": 0.10,
  "allow_partial_fills": true
}
```

#### Response Format
```json
{
  "results": {
    "Risk-Cap Martingale": {
      "strategy_name": "Risk-Cap Martingale",
      "metrics": {
        "total_return": 0.1542,
        "cagr": 0.0523,
        "sharpe_ratio": 0.8234,
        "max_drawdown": -0.2341,
        "hit_rate": 0.8543,
        "profit_factor": 2.1456,
        "total_trades": 142,
        "total_interest_earned": 1847.32,
        "total_fees_paid": 96.40
      },
      "execution_summary": {
        "fill_count": 141,
        "partial_fill_count": 1,
        "rejected_order_count": 0,
        "liquidity_constrained": true
      },
      "warnings": [
        "One or more orders were partially filled due to configured liquidity limits."
      ],
      "equity": [...],
      "trades": [...],
      "execution_log": [...]
    }
  },
  "buy_hold_equity": [...],
  "data_info": {
    "start_date": "2020-01-01",
    "end_date": "2023-12-31",
    "total_days": 1456
  },
  "warnings": [
    "Risk-Cap Martingale: One or more orders were partially filled due to configured liquidity limits."
  ]
}
```

## 🎨 Visualizations

### Available Chart Types

1. **Equity Curves**: Portfolio value over time with strategy comparison
2. **Drawdown Charts**: Peak-to-trough decline visualization
3. **Trade Markers**: Buy/sell signals with profit/loss indicators
4. **Allocation Heatmaps**: Asset allocation and exposure tracking
5. **Layer Management**: Martingale layer visualization

### Export Options

- **Interactive HTML**: Fully interactive charts with zoom/pan
- **Static PNG**: High-resolution static images (300 DPI)
- **CSV Data**: Raw trade and equity data for external analysis
- **PDF Reports**: Comprehensive performance summaries

## 📋 Requirements

### System Requirements

- **Python**: 3.10+ (recommended: 3.11+)
- **Node.js**: 22.x
- **Memory**: Minimum 4GB RAM (8GB+ recommended)
- **Storage**: 1GB+ for data cache and reports
- **OS**: Windows, macOS, Linux

### Dependencies

**Python** (`requirements.txt`):
```
yfinance>=0.2.18        # Yahoo Finance data
pandas>=2.0.0           # Data analysis
numpy>=1.24.0           # Numerical computing
matplotlib>=3.7.0       # Static plotting
plotly>=5.15.0          # Interactive charts
fastapi>=0.104.0        # Web API framework
uvicorn[standard]>=0.24.0 # ASGI server
pydantic>=2.0.0         # Data validation
pyarrow>=12.0.0         # Parquet format
scipy>=1.10.0           # Scientific computing
pyyaml>=6.0             # YAML parsing
```

**Node.js** (`frontend/package.json`):
```
react@^18.2.0           # UI framework
typescript@^5.2.2       # Type safety
vite@^4.5.0             # Build tool
tailwindcss@^3.3.0      # CSS framework
react-plotly.js@^2.6.0  # Charts
axios@^1.6.0            # HTTP client
```

## 🛠️ Installation

### Complete Setup

1. **Clone Repository**
```bash
git clone <repository-url>
cd investing-workbench
```

2. **Python Environment**
```bash
uv sync --extra dev
```

3. **Frontend Dependencies**
```bash
cd frontend
npm install
```

4. **Initial Data Cache**
```bash
# Download and cache Bitcoin data
uv run python -m src validate --config configs/martingale.yaml
```

5. **Verification**
```bash
# Test CLI functionality
uv run python -m src validate --config configs/martingale.yaml

# Test backend
python -c "from src.api.main import app; print('✅ Backend ready')"

# Test frontend validation
cd frontend && npm run validate

# Install the isolated browser once, then run desktop/mobile route and WCAG checks
cd frontend && npm run e2e:install && npm run e2e
```

## 🐛 Troubleshooting

### Common Issues

**Data Download Errors**
```bash
# Force data refresh
python -m src run --config configs/martingale.yaml --force-download
```

**Port Conflicts**
```bash
# Use different ports
uvicorn src.api.main:app --port 8002
cd frontend && npm run dev -- --port 5174
```

**Memory Issues**
```bash
# Reduce date range for testing
python -m src run --start-date 2023-01-01 --end-date 2023-12-31
```

**Frontend Build Errors**
```bash
# Clear node_modules and reinstall
cd frontend
rm -rf node_modules package-lock.json
npm install
```

### Known Warnings (Non-Critical)

**pandas SettingWithCopyWarning (CLI Output)**
- **Location**: `src/cli.py:116-119`
- **Cause**: pandas DataFrame slice assignment warnings
- **Impact**: Zero - functional output unaffected
- **Status**: Informational only, functionality works perfectly

**mplfinance Data Volume Warning (Tests/Plots)**
- **Location**: Test output when plotting many data points
- **Cause**: Large dataset visualization warning
- **Impact**: Zero - plots generate successfully
- **Status**: Informational reminder to consider line plots for very large datasets

## 🤝 Contributing

### Development Workflow

1. **Fork and Clone**: Fork repository and clone locally
2. **Create Branch**: `git checkout -b feature/your-feature`
3. **Write Tests**: Add comprehensive tests for new functionality
4. **Ensure Coverage**: Maintain 80%+ test coverage
5. **Update Documentation**: Update README and inline docs
6. **Submit PR**: Create pull request with description

### Code Style

- **Python**: Follow PEP 8, use black for formatting
- **TypeScript**: Use ESLint and Prettier configuration
- **Commit Messages**: Use conventional commit format
- **Documentation**: Add docstrings for all public functions

### Project Structure Guidelines

- **Strategies**: Inherit from base classes, implement `on_bar()` method
- **API Endpoints**: Use Pydantic models for request/response validation
- **Components**: Use TypeScript interfaces, add prop documentation
- **Tests**: Use descriptive test names, mock external dependencies

## 📄 License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## 🙏 Acknowledgments

- **Yahoo Finance**: For providing comprehensive Bitcoin price data
- **Plotly**: For powerful interactive visualization capabilities
- **FastAPI**: For modern, high-performance API framework
- **React Community**: For excellent UI component ecosystem

## 📞 Support

- **Issues**: [GitHub Issues](https://github.com/EliseuODaniel/investing-workbench/issues)
- **Documentation**: see `docs/`
- **Discussions**: use the repository discussion or issue tracker for project decisions

---

**⚠️ Disclaimer**: This framework is for educational and research purposes only. Cryptocurrency trading involves substantial risk of loss. Past performance does not guarantee future results. Always conduct thorough research and consider your risk tolerance before implementing any trading strategy.
