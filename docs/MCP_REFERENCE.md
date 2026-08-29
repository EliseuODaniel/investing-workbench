# Investing Workbench MCP

The Investing Workbench MCP server is the model-facing interface to the same application services
used by the REST API and CLI. It lets an MCP-compatible LLM discover typed tools, receive
schema-validated structured results, inspect evidence resources, and recover from actionable
errors without parsing terminal output.

The MCP interface complements the CLI; it does not replace it. Use MCP for model-driven tool use
and the CLI for human operation, scripts, diagnostics, workers, and advanced workflows.

## Install and start

Install the project dependencies once:

```bash
uv sync --extra dev
```

The MCP host should start the server over `stdio` from the repository root:

```bash
uv run iwb-mcp
```

`iwb-mcp` is a protocol process, not an interactive terminal command. It waits for an MCP client
and writes JSON-RPC messages to stdout. Application logs go to stderr so they cannot corrupt the
protocol stream.

Clients that accept the common `mcpServers` JSON shape can use:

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

A copy-ready template is available at
[`docs/examples/mcp-client.json`](examples/mcp-client.json). Replace the placeholder with the
absolute local repository path. Keeping the working directory explicit is important because local
configs, data, runs, and reports are resolved relative to the repository.

The server currently uses local `stdio` only. It does not open a TCP port and does not require the
FastAPI application to be running.

## Tool surface

The surface is intentionally curated rather than mirroring every CLI command. Fewer high-level
tools improve model selection and keep permissions understandable.

| Tool | Purpose | Side effects |
| --- | --- | --- |
| `iwb.system_status` | Read readiness, counts, jobs, latest ids, and safe configs | Local read |
| `iwb.search_investments` | Search the curated catalog and presets | Local read |
| `iwb.compare_investments` | Compare equal cash flows across bounded alternatives | May read/update market caches and access data sources |
| `iwb.rank_investments` | Build historical rankings and screeners | May read/update market caches and access data sources |
| `iwb.list_datasets` | List bounded local dataset metadata | Local read |
| `iwb.inspect_dataset` | Inspect validation and provenance for one catalogued dataset | Local read |
| `iwb.list_runs` | List persisted backtest runs | Local read |
| `iwb.get_run` | Return compact metrics, quality, integrity, and warnings | Local read |
| `iwb.submit_backtest` | Submit one idempotent asynchronous backtest job | Persists a job and may execute a backtest |
| `iwb.get_backtest_job` | Poll job progress and receive the next action | Local read |

Every tool has an input schema and output schema. Unknown fields are rejected. Comparison inputs
are capped at 12 direct assets, five custom portfolios, 20 components per portfolio, and five
benchmarks, with at most 25 component references across all custom portfolios. Catalog, dataset,
and run lists have explicit result limits.

### Comparison example

The MCP call arguments contain a strict `request` object:

```json
{
  "request": {
    "asset_ids": ["SELIC_PROXY", "BOVA11", "IVVB11"],
    "start_date": "2021-01-01",
    "initial_capital": 10000,
    "monthly_contribution": 500,
    "benchmark_ids": ["selic_cash"],
    "decision_profile": {
      "objective": "balanced",
      "horizon_years": 5,
      "liquidity_need": "monthly",
      "mark_to_market_tolerance": "medium",
      "tax_view": "gross",
      "monthly_income_target": 0
    }
  }
}
```

The result contains compact metrics, leaders, methodology, assumptions, sources, study quality,
warnings, disclaimer, and an equivalent CLI command. Raw chart points and large internal sections
are deliberately omitted from the tool result so one call does not consume the model's context.

### Backtest job example

```json
{
  "request": {
    "config_path": "configs/test.yaml",
    "strategies": ["Buy & Hold"],
    "idempotency_key": "research-session-20260828-001"
  }
}
```

`idempotency_key` is required. Retrying the same request with the same key reuses the persisted
job instead of creating a duplicate. The config must resolve to an existing YAML file inside the
repository's `configs/` directory. Arbitrary file paths, dataset imports, refreshes, backfills,
deletions, cancellation, and shell execution are not exposed through the initial MCP surface.

Poll the returned `job_id` with `iwb.get_backtest_job`. When complete, the result returns a
`run_id` and an `iwb://runs/<run_id>/result` resource URI.

## Resources

Resources are explicit context reads. Prefer the compact tools unless the full artifact is needed.

| Resource | Content |
| --- | --- |
| `iwb://catalog/investments` | Complete catalog, presets, sources, and methodology metadata |
| `iwb://datasets/{dataset_id}` | Full detail, preview, validation, and provenance |
| `iwb://runs/{run_id}/manifest` | Reproducibility manifest |
| `iwb://runs/{run_id}/result` | Complete persisted run response |
| `iwb://backtest-jobs/{job_id}` | Job state and event timeline |
| `iwb://docs/simulation-validation` | Canonical validation scope and methodological limits |

Run-result resources can be large. A model should call `iwb.get_run` first and read the complete
resource only when raw details are necessary.

## Safety and evidence contract

- The server is local-first and uses `stdio`; no network listener is created.
- Tool annotations distinguish local reads, market-data computations, and persistent job writes.
- Comparisons and rankings are historical research, not recommendations.
- Model-facing instructions require warnings, methodology, provenance, and disclaimers to remain
  visible in derived answers.
- Filesystem access is identifier-based except for backtest configs, which are constrained to
  `configs/*.yaml` or `configs/*.yml` after symlink-safe path resolution.
- Large outputs are summarized; full persisted evidence remains available through explicit
  resources.
- Expected validation and application failures become actionable tool errors. Unexpected crashes
  are logged server-side without leaking internal details to the model.
- Expensive investment computations have bounded local concurrency. Existing market-data
  adapters retain their own timeouts, cache policy, and stale-if-error behavior.

## Validation

Run the MCP contract and transport suite:

```bash
uv run pytest -q tests/test_mcp_server.py
```

The suite checks tool discovery, schemas, annotations, bounded outputs, error recovery, path
containment, idempotent job submission, resources, and a real client/server negotiation over
`stdio`.

The implementation uses the official Python MCP SDK 2.x and follows the MCP `2026-07-28`
stateless protocol generation while retaining SDK compatibility with earlier clients. See the
[official MCP specification](https://modelcontextprotocol.io/specification/2026-07-28) and
[official Python SDK](https://github.com/modelcontextprotocol/python-sdk).

## Intentional first-version limits

- No remote Streamable HTTP transport or OAuth deployment profile.
- No arbitrary shell, file-write, data-import, refresh, backfill, cancel, resume, or delete tools.
- Advanced optimization, walk-forward, Monte Carlo, allocation, and pairs workflows remain in the
  CLI/API until a concrete LLM workflow justifies additional model-facing tools.
- Investment comparisons can consult external market-data sources when a usable cache is absent;
  they are not classified as pure read-only operations.
