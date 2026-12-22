# Investing Workbench v2 — Native Windows Guide (Zero Docker)

Investing Workbench v2 compiles into a **single native Windows executable (`iwb.exe`)** with the React + TradingView `lightweight-charts` UI embedded directly via `rust-embed` and local persistence powered by SQLite WAL.

No Docker, no WSL, no Python runtime, and no Node.js server are required at runtime.

---

## 1. One-Command Native Run

### Build (once)
```powershell
# Build frontend assets (embedded into iwb.exe)
Set-Location frontend
npm ci && npm run build
Set-Location ..

# Build optimized native release binary
cargo build --release -p iwb-server
```

### Run Web UI + API
```powershell
.\target\release\iwb.exe serve --host 127.0.0.1 --port 8774 --open
```

Then open **http://127.0.0.1:8774** in your browser.

---

## 2. CLI Subcommands

| Command | Purpose |
|---|---|
| `iwb.exe serve --host 127.0.0.1 --port 8774 --open` | Start loopback-first HTTP API + embedded SPA and open browser |
| `iwb.exe mcp` | Start the JSON-RPC 2.0 `stdio` MCP server (10 `iwb.*` tools, 6 `iwb://` resources) |
| `iwb.exe status [--json]` | Print SQLite schema version, run/job/dataset counts, and runtime readiness |
| `iwb.exe openapi --output openapi.json` | Export the generated OpenAPI 3.1 contract |
| `iwb.exe compare --assets SELIC_PROXY,BOVA11 --initial-capital 10000 --monthly-contribution 500` | Run equal cash-flow comparison from CLI |
| `iwb.exe backtest --config configs/balanced.yaml --strategies buy_and_hold,trend_ma_cross` | Run deterministic Rust backtest from CLI |
| `iwb.exe datasets --action list` | List catalogued and local Parquet datasets |

---

## 3. Auto-Start at Windows Logon (Task Scheduler)

Use the Adro Diamond-style lightweight supervisor scripts under `scripts/windows/`:

```powershell
# Register per-user Task Scheduler logon task (no admin needed)
.\scripts\windows\Install-IwbAutoStart.ps1 -Action Install

# Start immediately
.\scripts\windows\Install-IwbAutoStart.ps1 -Action Start

# Check status and live health probe
.\scripts\windows\Install-IwbAutoStart.ps1 -Action Status

# Stop or Uninstall
.\scripts\windows\Install-IwbAutoStart.ps1 -Action Stop
.\scripts\windows\Install-IwbAutoStart.ps1 -Action Uninstall
```

Supervisor logs and the default auto-start SQLite database are stored under:
- `%LOCALAPPDATA%\InvestingWorkbench\logs\`
- `%LOCALAPPDATA%\InvestingWorkbench\iwb.sqlite3`

---

## 4. Environment Variables

| Variable | Default | Description |
|---|---|---|
| `IWB_DB_PATH` | `data/iwb.sqlite3` | Path to local SQLite WAL database |
| `IWB_BASE_PATH` | *(unset)* | Optional reverse-proxy URL base path prefix |
| `IWB_AI_BRIDGE_URL` | `http://127.0.0.1:18777` | Adro Diamond local bridge URL |
| `IWB_AI_BRIDGE_TOKEN` | `%LOCALAPPDATA%\EdannielPlatform\agy-bridge.token` | Bearer token for Adro Bridge |
| `IWB_AI_BRIDGE_INVEST_PATH` | `/v1/turn` | Bridge turn endpoint (supports `/v1/turn/invest`) |
| `GEMINI_API_KEY` / `OPENAI_API_KEY` | *(unset)* | Optional Cloud API fallback when bridge is offline |
