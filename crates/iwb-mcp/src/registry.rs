use serde_json::json;

use crate::protocol::{ResourceDescriptor, ToolAnnotations, ToolDescriptor};

/// Return the 10 curated `iwb.*` MCP tool descriptors.
pub fn registered_tools() -> Vec<ToolDescriptor> {
    let local_read = ToolAnnotations {
        read_only_hint: true,
        destructive_hint: false,
        idempotent_hint: true,
        open_world_hint: false,
    };
    let market_compute = ToolAnnotations {
        read_only_hint: false,
        destructive_hint: false,
        idempotent_hint: true,
        open_world_hint: true,
    };
    let persistent_write = ToolAnnotations {
        read_only_hint: false,
        destructive_hint: false,
        idempotent_hint: true,
        open_world_hint: false,
    };

    vec![
        ToolDescriptor {
            name: "iwb.system_status".into(),
            description: "Read readiness, counts, jobs, latest ids, and safe configs.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
            annotations: local_read.clone(),
        },
        ToolDescriptor {
            name: "iwb.search_investments".into(),
            description: "Search the curated investment catalog and presets.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50 }
                },
                "additionalProperties": false
            }),
            annotations: local_read.clone(),
        },
        ToolDescriptor {
            name: "iwb.compare_investments".into(),
            description: "Compare equal cash flows across bounded investment alternatives.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["request"],
                "properties": {
                    "request": { "type": "object" }
                },
                "additionalProperties": false
            }),
            annotations: market_compute.clone(),
        },
        ToolDescriptor {
            name: "iwb.rank_investments".into(),
            description: "Build historical rankings and screeners across curated assets.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["request"],
                "properties": {
                    "request": { "type": "object" }
                },
                "additionalProperties": false
            }),
            annotations: market_compute,
        },
        ToolDescriptor {
            name: "iwb.list_datasets".into(),
            description: "List bounded local dataset metadata.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100 }
                },
                "additionalProperties": false
            }),
            annotations: local_read.clone(),
        },
        ToolDescriptor {
            name: "iwb.inspect_dataset".into(),
            description: "Inspect validation and provenance for one catalogued dataset.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["dataset_id"],
                "properties": {
                    "dataset_id": { "type": "string" }
                },
                "additionalProperties": false
            }),
            annotations: local_read.clone(),
        },
        ToolDescriptor {
            name: "iwb.list_runs".into(),
            description: "List persisted backtest runs.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100 }
                },
                "additionalProperties": false
            }),
            annotations: local_read.clone(),
        },
        ToolDescriptor {
            name: "iwb.get_run".into(),
            description: "Return compact metrics, quality, integrity, and warnings for a run.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["run_id"],
                "properties": {
                    "run_id": { "type": "string" }
                },
                "additionalProperties": false
            }),
            annotations: local_read.clone(),
        },
        ToolDescriptor {
            name: "iwb.submit_backtest".into(),
            description: "Submit one idempotent asynchronous backtest job.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["request"],
                "properties": {
                    "request": {
                        "type": "object",
                        "required": ["config_path", "strategies", "idempotency_key"],
                        "properties": {
                            "config_path": { "type": "string" },
                            "strategies": { "type": "array", "items": { "type": "string" } },
                            "idempotency_key": { "type": "string" }
                        },
                        "additionalProperties": false
                    }
                },
                "additionalProperties": false
            }),
            annotations: persistent_write,
        },
        ToolDescriptor {
            name: "iwb.get_backtest_job".into(),
            description: "Poll backtest job progress and receive the next action.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["job_id"],
                "properties": {
                    "job_id": { "type": "string" }
                },
                "additionalProperties": false
            }),
            annotations: local_read,
        },
    ]
}

/// Return the 6 curated `iwb://` MCP resource descriptors (static + URI templates).
pub fn registered_resources() -> Vec<ResourceDescriptor> {
    vec![
        ResourceDescriptor {
            uri: "iwb://catalog/investments".into(),
            name: "Investment Catalog".into(),
            description: "Complete catalog, presets, sources, and methodology metadata.".into(),
            mime_type: "application/json".into(),
            is_template: false,
        },
        ResourceDescriptor {
            uri: "iwb://datasets/{dataset_id}".into(),
            name: "Dataset Detail".into(),
            description: "Full detail, preview, validation, and provenance for a dataset.".into(),
            mime_type: "application/json".into(),
            is_template: true,
        },
        ResourceDescriptor {
            uri: "iwb://runs/{run_id}/manifest".into(),
            name: "Run Reproducibility Manifest".into(),
            description: "Reproducibility manifest for a persisted backtest run.".into(),
            mime_type: "application/json".into(),
            is_template: true,
        },
        ResourceDescriptor {
            uri: "iwb://runs/{run_id}/result".into(),
            name: "Run Full Result".into(),
            description: "Complete persisted backtest run response.".into(),
            mime_type: "application/json".into(),
            is_template: true,
        },
        ResourceDescriptor {
            uri: "iwb://backtest-jobs/{job_id}".into(),
            name: "Backtest Job Timeline".into(),
            description: "Job state and event timeline for a backtest job.".into(),
            mime_type: "application/json".into(),
            is_template: true,
        },
        ResourceDescriptor {
            uri: "iwb://docs/simulation-validation".into(),
            name: "Simulation Validation Scope".into(),
            description: "Canonical validation scope and methodological limits.".into(),
            mime_type: "text/markdown".into(),
            is_template: false,
        },
    ]
}
