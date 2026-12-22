# Adro Diamond Bridge & AI Assistant Integration

Investing Workbench v2 includes a native, zero-local-LLM **AI Research Assistant** (`Ctrl+J`) designed to connect directly to the **Adro Diamond local HTTP bridge** (`agy_bridge_server.py`) with automatic fallback to Cloud APIs (`GEMINI_API_KEY` / `OPENAI_API_KEY`).

---

## 1. Zero-Config Token Discovery on Windows

When `iwb.exe` starts, `AdroBridgeProvider::from_env()` resolves authentication in this exact order:

1. `IWB_AI_BRIDGE_TOKEN` environment variable
2. `AGY_BRIDGE_TOKEN` environment variable
3. `%LOCALAPPDATA%\EdannielPlatform\agy-bridge.token` (shared with Adro Diamond)

The bridge URL defaults to `http://127.0.0.1:18777` and can be overridden with `IWB_AI_BRIDGE_URL`.
Tokens are **never** logged, printed, or serialized to SQLite or HTTP responses.

---

## 2. How Turns Work (FinAO Audit Trail + Guardrails)

1. The frontend sends `ActiveStudyContext` (active route, asset IDs, date range, metrics, warnings — bounded to `<= 16 KiB` and secret-redacted) to `POST /api/v1/assistant/turns`.
2. `iwb-ai` validates the prompt, prepends `IWB_FINANCE_SYSTEM_PREAMBLE`, and dispatches an authenticated request (`Authorization: Bearer <token>`) with `raw_prompt: true` to:
   - `POST /v1/turn` (or `IWB_AI_BRIDGE_INVEST_PATH`) for Antigravity models (`gemini-4-neon`, `gemini-4-carbon`, `gemini-4-hydrogen`, `claude-sonnet-5-5`)
   - `POST /v1/turn/codex` for Codex models (`codex-chatgpt`, `codex-agent`)
3. Deterministic response guardrails (`crates/iwb-ai/src/guardrails/mod.rs`) verify:
   - Non-recommendation historical research disclosure is present
   - Any ```` ```iwb-visual ```` JSON cards match the allowlisted schema and `action_id` list (*Propose, Don't Execute*)
   - Portfolio weights are non-negative and sum to 100%
4. Every turn is persisted to SQLite (`assistant_threads`, `assistant_turns`) with model, effort, latency, token usage, and guardrail warnings.

---

## 3. Optional Dedicated `/v1/turn/invest` Route in Adro Diamond's Bridge

By default, Investing Workbench uses `/v1/turn` with `raw_prompt: true`, so it works out of the box with existing `agy_bridge_server.py`.

If you want dedicated routing/telemetry for Investing Workbench inside `agy_bridge_server.py`, add this optional handler and set `IWB_AI_BRIDGE_INVEST_PATH=/v1/turn/invest`:

```python
@app.post("/v1/turn/invest")
async def turn_invest(payload: TurnRequest, authorization: str = Header(None)):
    verify_bearer_token(authorization)
    # Delegate to the same Antigravity CLI runner with raw_prompt=True
    payload.raw_prompt = True
    return await handle_agy_turn(payload, namespace="investing-workbench")
```

---

## 4. Degraded Mode (Offline / No Bridge)

If the Adro bridge is stopped and no `GEMINI_API_KEY` / `OPENAI_API_KEY` is configured:
- `GET /api/v1/assistant/status` returns `{ "available": false, "bridge_status": "degraded", ... }`
- All quantitative, fixed-income, comparison, portfolio, and backtesting workflows remain **100% functional offline**.
- The Assistant Dock displays a non-blocking degraded-mode banner with a **Retry** button.
