use rusqlite::{OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::DataResult;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrategyRadarRecord {
    pub radar_id: String,
    pub strategy_id: String,
    pub asset_id: String,
    pub signal_state: String,
    pub score: f64,
    pub payload_json: String,
    pub evaluated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategySetupRunRecord {
    pub setup_run_id: String,
    pub strategy_id: String,
    pub asset_id: String,
    pub status: String,
    pub params_json: String,
    pub result_json: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairsRadarRecord {
    pub pair_id: String,
    pub leg_a: String,
    pub leg_b: String,
    pub adf_statistic: f64,
    pub p_value: f64,
    pub hedge_ratio: f64,
    pub half_life_days: Option<f64>,
    pub current_zscore: f64,
    pub payload_json: String,
    pub evaluated_at: String,
}

#[derive(Clone)]
pub struct RadarRepository {
    db: Database,
}

impl RadarRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    // ---- strategy_radar ----

    pub fn upsert_strategy_radar(&self, rec: &StrategyRadarRecord) -> DataResult<()> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO strategy_radar (
                    radar_id, strategy_id, asset_id, signal_state, score, payload_json, evaluated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT(radar_id) DO UPDATE SET
                    strategy_id = excluded.strategy_id,
                    asset_id = excluded.asset_id,
                    signal_state = excluded.signal_state,
                    score = excluded.score,
                    payload_json = excluded.payload_json,
                    evaluated_at = excluded.evaluated_at",
                (
                    &rec.radar_id,
                    &rec.strategy_id,
                    &rec.asset_id,
                    &rec.signal_state,
                    rec.score,
                    &rec.payload_json,
                    &rec.evaluated_at,
                ),
            )?;
            Ok(())
        })
    }

    pub fn list_strategy_radar(&self) -> DataResult<Vec<StrategyRadarRecord>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT radar_id, strategy_id, asset_id, signal_state, score, payload_json, evaluated_at
                 FROM strategy_radar ORDER BY score DESC, evaluated_at DESC",
            )?;
            let rows = stmt
                .query_map([], row_to_strategy_radar)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn delete_strategy_radar(&self, radar_id: &str) -> DataResult<bool> {
        self.db.with_conn(|conn| {
            let changed = conn.execute(
                "DELETE FROM strategy_radar WHERE radar_id = ?1",
                [radar_id],
            )?;
            Ok(changed > 0)
        })
    }

    // ---- strategy_setup_runs ----

    pub fn upsert_setup_run(&self, rec: &StrategySetupRunRecord) -> DataResult<()> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO strategy_setup_runs (
                    setup_run_id, strategy_id, asset_id, status,
                    params_json, result_json, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT(setup_run_id) DO UPDATE SET
                    strategy_id = excluded.strategy_id,
                    asset_id = excluded.asset_id,
                    status = excluded.status,
                    params_json = excluded.params_json,
                    result_json = excluded.result_json,
                    updated_at = excluded.updated_at",
                (
                    &rec.setup_run_id,
                    &rec.strategy_id,
                    &rec.asset_id,
                    &rec.status,
                    &rec.params_json,
                    &rec.result_json,
                    &rec.created_at,
                    &rec.updated_at,
                ),
            )?;
            Ok(())
        })
    }

    pub fn get_setup_run(&self, setup_run_id: &str) -> DataResult<Option<StrategySetupRunRecord>> {
        self.db.with_conn(|conn| {
            let rec = conn
                .query_row(
                    "SELECT setup_run_id, strategy_id, asset_id, status,
                            params_json, result_json, created_at, updated_at
                     FROM strategy_setup_runs WHERE setup_run_id = ?1",
                    [setup_run_id],
                    row_to_setup_run,
                )
                .optional()?;
            Ok(rec)
        })
    }

    pub fn list_setup_runs(&self, limit: u32) -> DataResult<Vec<StrategySetupRunRecord>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT setup_run_id, strategy_id, asset_id, status,
                        params_json, result_json, created_at, updated_at
                 FROM strategy_setup_runs ORDER BY updated_at DESC LIMIT ?1",
            )?;
            let rows = stmt
                .query_map([limit], row_to_setup_run)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    // ---- pairs_radar ----

    pub fn upsert_pairs_radar(&self, rec: &PairsRadarRecord) -> DataResult<()> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO pairs_radar (
                    pair_id, leg_a, leg_b, adf_statistic, p_value,
                    hedge_ratio, half_life_days, current_zscore, payload_json, evaluated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                ON CONFLICT(pair_id) DO UPDATE SET
                    leg_a = excluded.leg_a,
                    leg_b = excluded.leg_b,
                    adf_statistic = excluded.adf_statistic,
                    p_value = excluded.p_value,
                    hedge_ratio = excluded.hedge_ratio,
                    half_life_days = excluded.half_life_days,
                    current_zscore = excluded.current_zscore,
                    payload_json = excluded.payload_json,
                    evaluated_at = excluded.evaluated_at",
                rusqlite::params![
                    &rec.pair_id,
                    &rec.leg_a,
                    &rec.leg_b,
                    rec.adf_statistic,
                    rec.p_value,
                    rec.hedge_ratio,
                    rec.half_life_days,
                    rec.current_zscore,
                    &rec.payload_json,
                    &rec.evaluated_at,
                ],
            )?;
            Ok(())
        })
    }

    pub fn list_pairs_radar(&self) -> DataResult<Vec<PairsRadarRecord>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT pair_id, leg_a, leg_b, adf_statistic, p_value,
                        hedge_ratio, half_life_days, current_zscore, payload_json, evaluated_at
                 FROM pairs_radar ORDER BY p_value ASC, evaluated_at DESC",
            )?;
            let rows = stmt
                .query_map([], row_to_pairs_radar)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn delete_pairs_radar(&self, pair_id: &str) -> DataResult<bool> {
        self.db.with_conn(|conn| {
            let changed = conn.execute("DELETE FROM pairs_radar WHERE pair_id = ?1", [pair_id])?;
            Ok(changed > 0)
        })
    }
}

fn row_to_strategy_radar(row: &Row<'_>) -> rusqlite::Result<StrategyRadarRecord> {
    Ok(StrategyRadarRecord {
        radar_id: row.get(0)?,
        strategy_id: row.get(1)?,
        asset_id: row.get(2)?,
        signal_state: row.get(3)?,
        score: row.get(4)?,
        payload_json: row.get(5)?,
        evaluated_at: row.get(6)?,
    })
}

fn row_to_setup_run(row: &Row<'_>) -> rusqlite::Result<StrategySetupRunRecord> {
    Ok(StrategySetupRunRecord {
        setup_run_id: row.get(0)?,
        strategy_id: row.get(1)?,
        asset_id: row.get(2)?,
        status: row.get(3)?,
        params_json: row.get(4)?,
        result_json: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn row_to_pairs_radar(row: &Row<'_>) -> rusqlite::Result<PairsRadarRecord> {
    Ok(PairsRadarRecord {
        pair_id: row.get(0)?,
        leg_a: row.get(1)?,
        leg_b: row.get(2)?,
        adf_statistic: row.get(3)?,
        p_value: row.get(4)?,
        hedge_ratio: row.get(5)?,
        half_life_days: row.get(6)?,
        current_zscore: row.get(7)?,
        payload_json: row.get(8)?,
        evaluated_at: row.get(9)?,
    })
}
