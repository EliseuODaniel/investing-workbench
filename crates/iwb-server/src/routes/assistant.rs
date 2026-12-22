use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

use iwb_ai::{validate_prompt, ActiveStudyContext, LlmMessage, LlmProvider, LlmRequest, LlmRole};
use iwb_data::{AssistantThreadRecord, AssistantTurnRecord};

use crate::state::{AppState, LiveAssistantTurn};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateThreadRequest {
    pub title: Option<String>,
    pub study_context: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StartTurnRequest {
    pub thread_id: Option<String>,
    pub prompt: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub study_context: Option<Value>,
}

fn default_assistant_models() -> Value {
    json!([
        {
            "id": "gemini-4-neon",
            "label": "Gemini 4 Neon",
            "provider": "adro-bridge",
            "providerLabel": "Ponte Adro",
            "efforts": ["low", "medium", "high", "xhigh"],
            "default_effort": "high"
        },
        {
            "id": "gemini-4-carbon",
            "label": "Gemini 4 Carbon",
            "provider": "adro-bridge",
            "providerLabel": "Ponte Adro",
            "efforts": ["low", "medium", "high"],
            "default_effort": "medium"
        },
        {
            "id": "gemini-4-hydrogen",
            "label": "Gemini 4 Hydrogen",
            "provider": "adro-bridge",
            "providerLabel": "Ponte Adro",
            "efforts": ["low", "medium", "high", "xhigh"],
            "default_effort": "high"
        },
        {
            "id": "claude-sonnet-5-5",
            "label": "Claude Sonnet 5.5",
            "provider": "adro-bridge",
            "providerLabel": "Ponte Adro",
            "efforts": ["low", "medium", "high"],
            "default_effort": "medium"
        },
        {
            "id": "codex-chatgpt",
            "label": "Codex ChatGPT",
            "provider": "codex",
            "providerLabel": "Codex",
            "efforts": ["low", "medium", "high"],
            "default_effort": "medium"
        },
        {
            "id": "cloud-gemini",
            "label": "Gemini Cloud API",
            "provider": "cloud-api",
            "providerLabel": "Cloud API",
            "efforts": ["low", "medium", "high"],
            "default_effort": "medium"
        }
    ])
}

/// Probe Adro Bridge + Cloud API availability (`GET /api/v1/assistant/status`).
#[utoipa::path(
    get,
    path = "/api/v1/assistant/status",
    tag = "assistant",
    responses(
        (status = 200, description = "Assistant bridge and cloud provider readiness")
    )
)]
pub async fn assistant_status(State(state): State<AppState>) -> Json<Value> {
    let bridge_health = state.adro_bridge().health_check().await;
    let cloud_ok = state.cloud_gemini().is_available() || state.cloud_openai().is_available();

    let (available, bridge_status, provider_label, message) = if bridge_health.healthy {
        (
            true,
            "online",
            "Ponte Adro",
            bridge_health.message,
        )
    } else if cloud_ok {
        (
            true,
            "online",
            "Cloud API",
            "Ponte Adro offline; usando Cloud API (GEMINI_API_KEY / OPENAI_API_KEY).".to_string(),
        )
    } else {
        (
            false,
            "degraded",
            "Ponte Adro",
            format!(
                "Modo degradado: {}. Configure agy-bridge.token ou GEMINI_API_KEY.",
                bridge_health.message
            ),
        )
    };

    Json(json!({
        "available": available,
        "bridge_status": bridge_status,
        "provider_label": provider_label,
        "message": message,
        "available_models": default_assistant_models(),
    }))
}

/// List persisted assistant threads (`GET /api/v1/assistant/threads`).
pub async fn list_threads(State(state): State<AppState>) -> Json<Vec<AssistantThreadRecord>> {
    let threads = state.db().assistant().list_threads(50).unwrap_or_default();
    Json(threads)
}

/// Create a new assistant thread (`POST /api/v1/assistant/threads`).
pub async fn create_thread(
    State(state): State<AppState>,
    Json(body): Json<CreateThreadRequest>,
) -> (StatusCode, Json<AssistantThreadRecord>) {
    let now = Utc::now().to_rfc3339();
    let rec = AssistantThreadRecord {
        thread_id: Uuid::new_v4().to_string(),
        title: body.title.unwrap_or_else(|| "Novo estudo".to_string()),
        study_context_json: body
            .study_context
            .map(|v| v.to_string())
            .unwrap_or_else(|| "{}".to_string()),
        created_at: now.clone(),
        updated_at: now,
    };
    let _ = state.db().assistant().upsert_thread(&rec);
    (StatusCode::CREATED, Json(rec))
}

/// Retrieve one thread and its persisted turns (`GET /api/v1/assistant/threads/{id}`).
pub async fn get_thread(
    State(state): State<AppState>,
    Path(thread_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    match state.db().assistant().get_thread(&thread_id) {
        Ok(Some(thread)) => {
            let turns = state
                .db()
                .assistant()
                .list_turns(&thread_id)
                .unwrap_or_default();
            Ok(Json(json!({
                "thread": thread,
                "turns": turns,
            })))
        }
        _ => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "detail": format!("Thread '{thread_id}' not found") })),
        )),
    }
}

/// Start an asynchronous cancellable assistant turn (`POST /api/v1/assistant/turns`).
#[utoipa::path(
    post,
    path = "/api/v1/assistant/turns",
    tag = "assistant",
    request_body = StartTurnRequest,
    responses(
        (status = 200, description = "Assistant turn accepted or completed")
    )
)]
pub async fn start_turn(
    State(state): State<AppState>,
    Json(body): Json<StartTurnRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if let Err(err) = validate_prompt(&body.prompt) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "detail": err.to_string() })),
        ));
    }

    state.metrics().record_assistant_turn();
    let now = Utc::now();
    let ts = now.to_rfc3339();
    let thread_id = body
        .thread_id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let turn_id = Uuid::new_v4().to_string();
    let model = body
        .model
        .clone()
        .unwrap_or_else(|| "gemini-4-neon".to_string());
    let effort = body.effort.clone().unwrap_or_else(|| "high".to_string());

    let ctx_json = body
        .study_context
        .as_ref()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "{}".to_string());

    // Ensure thread exists & persist user turn
    let _ = state.db().assistant().upsert_thread(&AssistantThreadRecord {
        thread_id: thread_id.clone(),
        title: body.prompt.chars().take(64).collect(),
        study_context_json: ctx_json.clone(),
        created_at: ts.clone(),
        updated_at: ts.clone(),
    });
    let _ = state.db().assistant().append_turn(&AssistantTurnRecord {
        turn_id: format!("{turn_id}-user"),
        thread_id: thread_id.clone(),
        role: "user".to_string(),
        content: body.prompt.clone(),
        surface_path: body
            .study_context
            .as_ref()
            .and_then(|c| c.get("surface_path"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        study_context_json: ctx_json.clone(),
        provider: None,
        model: Some(model.clone()),
        effort: Some(effort.clone()),
        latency_ms: None,
        prompt_tokens: None,
        completion_tokens: None,
        visual_blocks_json: "[]".to_string(),
        guardrail_warnings_json: "[]".to_string(),
        created_at: ts.clone(),
    });

    let live_turn = LiveAssistantTurn {
        turn_id: turn_id.clone(),
        thread_id: thread_id.clone(),
        status: "running".to_string(),
        reply: None,
        error: None,
        model_label: Some(model.clone()),
        warnings: Vec::new(),
        created_at: now,
        updated_at: now,
        abort_handle: None,
    };
    state.put_turn(live_turn);

    let parsed_ctx: Option<ActiveStudyContext> = body
        .study_context
        .as_ref()
        .and_then(|v| serde_json::from_value::<ActiveStudyContext>(v.clone()).ok());

    let state_bg = state.clone();
    let turn_id_bg = turn_id.clone();
    let thread_id_bg = thread_id.clone();
    let model_bg = model.clone();
    let effort_bg = effort.clone();
    let prompt_bg = body.prompt.clone();

    let handle = tokio::spawn(async move {
        let llm_req = LlmRequest {
            messages: vec![LlmMessage {
                role: LlmRole::User,
                content: prompt_bg.clone(),
            }],
            study_context: parsed_ctx.clone(),
            max_tokens: Some(1500),
            temperature: Some(0.2),
            model: Some(model_bg.clone()),
            effort: Some(effort_bg.clone()),
            session_id: Some(thread_id_bg.clone()),
            surface_path: parsed_ctx.as_ref().and_then(|c| c.surface_path.clone()),
        };

        let result = if model_bg.starts_with("cloud-gemini") && state_bg.cloud_gemini().is_available()
        {
            state_bg.cloud_gemini().complete(&llm_req).await
        } else if model_bg.starts_with("cloud-openai") && state_bg.cloud_openai().is_available() {
            state_bg.cloud_openai().complete(&llm_req).await
        } else if state_bg.adro_bridge().is_available() {
            state_bg.adro_bridge().complete(&llm_req).await
        } else if state_bg.cloud_gemini().is_available() {
            state_bg.cloud_gemini().complete(&llm_req).await
        } else if state_bg.cloud_openai().is_available() {
            state_bg.cloud_openai().complete(&llm_req).await
        } else {
            Err(iwb_ai::AiError::Unavailable(
                "Nenhum provedor de IA ativo (Ponte Adro offline e sem GEMINI_API_KEY/OPENAI_API_KEY)."
                    .to_string(),
            ))
        };

        match result {
            Ok(resp) => {
                let visuals_json =
                    serde_json::to_string(&resp.visuals).unwrap_or_else(|_| "[]".to_string());
                let warnings_json = serde_json::to_string(&resp.guardrail_warnings)
                    .unwrap_or_else(|_| "[]".to_string());
                let _ = state_bg.db().assistant().append_turn(&AssistantTurnRecord {
                    turn_id: turn_id_bg.clone(),
                    thread_id: thread_id_bg.clone(),
                    role: "assistant".to_string(),
                    content: resp.content.clone(),
                    surface_path: parsed_ctx.as_ref().and_then(|c| c.surface_path.clone()),
                    study_context_json: ctx_json,
                    provider: Some(resp.provider_id.clone()),
                    model: Some(resp.model.clone()),
                    effort: resp.effort.clone(),
                    latency_ms: resp.latency_ms.map(|v| v as i64),
                    prompt_tokens: Some(resp.usage.prompt_tokens as i64),
                    completion_tokens: Some(resp.usage.completion_tokens as i64),
                    visual_blocks_json: visuals_json,
                    guardrail_warnings_json: warnings_json,
                    created_at: Utc::now().to_rfc3339(),
                });
                state_bg.update_turn(&turn_id_bg, |t| {
                    t.status = "completed".to_string();
                    t.reply = Some(resp.content);
                    t.model_label = Some(resp.model);
                    t.warnings = resp.guardrail_warnings;
                    t.abort_handle = None;
                });
            }
            Err(err) => {
                state_bg.update_turn(&turn_id_bg, |t| {
                    t.status = "failed".to_string();
                    t.error = Some(err.to_string());
                    t.abort_handle = None;
                });
            }
        }
    });

    state.update_turn(&turn_id, |t| {
        t.abort_handle = Some(handle.abort_handle());
    });

    Ok(Json(json!({
        "turn_id": turn_id,
        "thread_id": thread_id,
        "status": "running",
        "model_label": model,
    })))
}

/// Poll assistant turn status (`GET /api/v1/assistant/turns/{id}`).
pub async fn get_turn(
    State(state): State<AppState>,
    Path(turn_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if let Some(turn) = state.get_turn(&turn_id) {
        return Ok(Json(json!({
            "turn_id": turn.turn_id,
            "thread_id": turn.thread_id,
            "status": turn.status,
            "reply": turn.reply,
            "error": turn.error,
            "model_label": turn.model_label,
            "warnings": turn.warnings,
        })));
    }
    Err((
        StatusCode::NOT_FOUND,
        Json(json!({ "detail": format!("Assistant turn '{turn_id}' not found") })),
    ))
}

/// Cancel a running assistant turn (`POST /api/v1/assistant/turns/{id}/cancel`).
pub async fn cancel_turn(
    State(state): State<AppState>,
    Path(turn_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if let Some(updated) = state.update_turn(&turn_id, |t| {
        if let Some(handle) = t.abort_handle.take() {
            handle.abort();
        }
        if t.status == "queued" || t.status == "running" {
            t.status = "cancelled".to_string();
        }
    }) {
        return Ok(Json(json!({
            "turn_id": updated.turn_id,
            "thread_id": updated.thread_id,
            "status": updated.status,
        })));
    }
    Err((
        StatusCode::NOT_FOUND,
        Json(json!({ "detail": format!("Assistant turn '{turn_id}' not found") })),
    ))
}
