use rusqlite::{OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::DataResult;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantThreadRecord {
    pub thread_id: String,
    pub title: String,
    pub study_context_json: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Durable conversation turn with FinAO audit trail fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantTurnRecord {
    pub turn_id: String,
    pub thread_id: String,
    pub role: String,
    pub content: String,
    pub surface_path: Option<String>,
    pub study_context_json: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub latency_ms: Option<i64>,
    pub prompt_tokens: Option<i64>,
    pub completion_tokens: Option<i64>,
    pub visual_blocks_json: String,
    pub guardrail_warnings_json: String,
    pub created_at: String,
}

#[derive(Clone)]
pub struct AssistantRepository {
    db: Database,
}

impl AssistantRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn upsert_thread(&self, thread: &AssistantThreadRecord) -> DataResult<()> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO assistant_threads (
                    thread_id, title, study_context_json, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5)
                ON CONFLICT(thread_id) DO UPDATE SET
                    title = excluded.title,
                    study_context_json = excluded.study_context_json,
                    updated_at = excluded.updated_at",
                (
                    &thread.thread_id,
                    &thread.title,
                    &thread.study_context_json,
                    &thread.created_at,
                    &thread.updated_at,
                ),
            )?;
            Ok(())
        })
    }

    pub fn get_thread(&self, thread_id: &str) -> DataResult<Option<AssistantThreadRecord>> {
        self.db.with_conn(|conn| {
            let rec = conn
                .query_row(
                    "SELECT thread_id, title, study_context_json, created_at, updated_at
                     FROM assistant_threads WHERE thread_id = ?1",
                    [thread_id],
                    row_to_thread,
                )
                .optional()?;
            Ok(rec)
        })
    }

    pub fn list_threads(&self, limit: u32) -> DataResult<Vec<AssistantThreadRecord>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT thread_id, title, study_context_json, created_at, updated_at
                 FROM assistant_threads ORDER BY updated_at DESC LIMIT ?1",
            )?;
            let rows = stmt
                .query_map([limit], row_to_thread)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn delete_thread(&self, thread_id: &str) -> DataResult<bool> {
        self.db.with_conn(|conn| {
            let changed = conn.execute(
                "DELETE FROM assistant_threads WHERE thread_id = ?1",
                [thread_id],
            )?;
            Ok(changed > 0)
        })
    }

    pub fn append_turn(&self, turn: &AssistantTurnRecord) -> DataResult<()> {
        self.db.with_immediate_tx(|tx| {
            tx.execute(
                "INSERT INTO assistant_turns (
                    turn_id, thread_id, role, content, visual_specs_json, provider_id,
                    surface_path, study_context_json, model, effort, latency_ms,
                    prompt_tokens, completion_tokens, guardrail_warnings_json, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                rusqlite::params![
                    &turn.turn_id,
                    &turn.thread_id,
                    &turn.role,
                    &turn.content,
                    &turn.visual_blocks_json,
                    &turn.provider,
                    &turn.surface_path,
                    &turn.study_context_json,
                    &turn.model,
                    &turn.effort,
                    turn.latency_ms,
                    turn.prompt_tokens,
                    turn.completion_tokens,
                    &turn.guardrail_warnings_json,
                    &turn.created_at,
                ],
            )?;
            tx.execute(
                "UPDATE assistant_threads SET updated_at = ?2 WHERE thread_id = ?1",
                (&turn.thread_id, &turn.created_at),
            )?;
            Ok(())
        })
    }

    pub fn list_turns(&self, thread_id: &str) -> DataResult<Vec<AssistantTurnRecord>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT turn_id, thread_id, role, content, surface_path, study_context_json,
                        provider_id, model, effort, latency_ms, prompt_tokens, completion_tokens,
                        visual_specs_json, guardrail_warnings_json, created_at
                 FROM assistant_turns
                 WHERE thread_id = ?1
                 ORDER BY created_at ASC, rowid ASC",
            )?;
            let rows = stmt
                .query_map([thread_id], row_to_turn)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }
}

fn row_to_thread(row: &Row<'_>) -> rusqlite::Result<AssistantThreadRecord> {
    Ok(AssistantThreadRecord {
        thread_id: row.get(0)?,
        title: row.get(1)?,
        study_context_json: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

fn row_to_turn(row: &Row<'_>) -> rusqlite::Result<AssistantTurnRecord> {
    Ok(AssistantTurnRecord {
        turn_id: row.get(0)?,
        thread_id: row.get(1)?,
        role: row.get(2)?,
        content: row.get(3)?,
        surface_path: row.get(4)?,
        study_context_json: row.get(5)?,
        provider: row.get(6)?,
        model: row.get(7)?,
        effort: row.get(8)?,
        latency_ms: row.get(9)?,
        prompt_tokens: row.get(10)?,
        completion_tokens: row.get(11)?,
        visual_blocks_json: row.get(12)?,
        guardrail_warnings_json: row.get(13)?,
        created_at: row.get(14)?,
    })
}
