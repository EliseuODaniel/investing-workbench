use rusqlite::{OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::DataResult;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchWorkspaceRecord {
    pub workspace_id: String,
    pub name: String,
    pub description: String,
    pub state_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllocationWorkspaceRecord {
    pub workspace_id: String,
    pub name: String,
    pub objective: String,
    pub spec_json: String,
    pub result_json: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvestmentPortfolioRecord {
    pub portfolio_id: String,
    pub name: String,
    pub currency: String,
    pub rebalance_frequency: String,
    pub components_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone)]
pub struct WorkspaceRepository {
    db: Database,
}

impl WorkspaceRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    // ---- research_workspaces ----

    pub fn upsert_research(&self, rec: &ResearchWorkspaceRecord) -> DataResult<()> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO research_workspaces (
                    workspace_id, name, description, state_json, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                ON CONFLICT(workspace_id) DO UPDATE SET
                    name = excluded.name,
                    description = excluded.description,
                    state_json = excluded.state_json,
                    updated_at = excluded.updated_at",
                (
                    &rec.workspace_id,
                    &rec.name,
                    &rec.description,
                    &rec.state_json,
                    &rec.created_at,
                    &rec.updated_at,
                ),
            )?;
            Ok(())
        })
    }

    pub fn get_research(&self, workspace_id: &str) -> DataResult<Option<ResearchWorkspaceRecord>> {
        self.db.with_conn(|conn| {
            let rec = conn
                .query_row(
                    "SELECT workspace_id, name, description, state_json, created_at, updated_at
                     FROM research_workspaces WHERE workspace_id = ?1",
                    [workspace_id],
                    row_to_research,
                )
                .optional()?;
            Ok(rec)
        })
    }

    pub fn list_research(&self) -> DataResult<Vec<ResearchWorkspaceRecord>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT workspace_id, name, description, state_json, created_at, updated_at
                 FROM research_workspaces ORDER BY updated_at DESC",
            )?;
            let rows = stmt
                .query_map([], row_to_research)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn delete_research(&self, workspace_id: &str) -> DataResult<bool> {
        self.db.with_conn(|conn| {
            let changed = conn.execute(
                "DELETE FROM research_workspaces WHERE workspace_id = ?1",
                [workspace_id],
            )?;
            Ok(changed > 0)
        })
    }

    // ---- allocation_workspaces ----

    pub fn upsert_allocation(&self, rec: &AllocationWorkspaceRecord) -> DataResult<()> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO allocation_workspaces (
                    workspace_id, name, objective, spec_json, result_json, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT(workspace_id) DO UPDATE SET
                    name = excluded.name,
                    objective = excluded.objective,
                    spec_json = excluded.spec_json,
                    result_json = excluded.result_json,
                    updated_at = excluded.updated_at",
                (
                    &rec.workspace_id,
                    &rec.name,
                    &rec.objective,
                    &rec.spec_json,
                    &rec.result_json,
                    &rec.created_at,
                    &rec.updated_at,
                ),
            )?;
            Ok(())
        })
    }

    pub fn get_allocation(
        &self,
        workspace_id: &str,
    ) -> DataResult<Option<AllocationWorkspaceRecord>> {
        self.db.with_conn(|conn| {
            let rec = conn
                .query_row(
                    "SELECT workspace_id, name, objective, spec_json, result_json, created_at, updated_at
                     FROM allocation_workspaces WHERE workspace_id = ?1",
                    [workspace_id],
                    row_to_allocation,
                )
                .optional()?;
            Ok(rec)
        })
    }

    pub fn list_allocations(&self) -> DataResult<Vec<AllocationWorkspaceRecord>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT workspace_id, name, objective, spec_json, result_json, created_at, updated_at
                 FROM allocation_workspaces ORDER BY updated_at DESC",
            )?;
            let rows = stmt
                .query_map([], row_to_allocation)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn delete_allocation(&self, workspace_id: &str) -> DataResult<bool> {
        self.db.with_conn(|conn| {
            let changed = conn.execute(
                "DELETE FROM allocation_workspaces WHERE workspace_id = ?1",
                [workspace_id],
            )?;
            Ok(changed > 0)
        })
    }

    // ---- investment_portfolios ----

    pub fn upsert_portfolio(&self, rec: &InvestmentPortfolioRecord) -> DataResult<()> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO investment_portfolios (
                    portfolio_id, name, currency, rebalance_frequency,
                    components_json, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT(portfolio_id) DO UPDATE SET
                    name = excluded.name,
                    currency = excluded.currency,
                    rebalance_frequency = excluded.rebalance_frequency,
                    components_json = excluded.components_json,
                    updated_at = excluded.updated_at",
                (
                    &rec.portfolio_id,
                    &rec.name,
                    &rec.currency,
                    &rec.rebalance_frequency,
                    &rec.components_json,
                    &rec.created_at,
                    &rec.updated_at,
                ),
            )?;
            Ok(())
        })
    }

    pub fn get_portfolio(
        &self,
        portfolio_id: &str,
    ) -> DataResult<Option<InvestmentPortfolioRecord>> {
        self.db.with_conn(|conn| {
            let rec = conn
                .query_row(
                    "SELECT portfolio_id, name, currency, rebalance_frequency,
                            components_json, created_at, updated_at
                     FROM investment_portfolios WHERE portfolio_id = ?1",
                    [portfolio_id],
                    row_to_portfolio,
                )
                .optional()?;
            Ok(rec)
        })
    }

    pub fn list_portfolios(&self) -> DataResult<Vec<InvestmentPortfolioRecord>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT portfolio_id, name, currency, rebalance_frequency,
                        components_json, created_at, updated_at
                 FROM investment_portfolios ORDER BY updated_at DESC",
            )?;
            let rows = stmt
                .query_map([], row_to_portfolio)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn delete_portfolio(&self, portfolio_id: &str) -> DataResult<bool> {
        self.db.with_conn(|conn| {
            let changed = conn.execute(
                "DELETE FROM investment_portfolios WHERE portfolio_id = ?1",
                [portfolio_id],
            )?;
            Ok(changed > 0)
        })
    }
}

fn row_to_research(row: &Row<'_>) -> rusqlite::Result<ResearchWorkspaceRecord> {
    Ok(ResearchWorkspaceRecord {
        workspace_id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        state_json: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn row_to_allocation(row: &Row<'_>) -> rusqlite::Result<AllocationWorkspaceRecord> {
    Ok(AllocationWorkspaceRecord {
        workspace_id: row.get(0)?,
        name: row.get(1)?,
        objective: row.get(2)?,
        spec_json: row.get(3)?,
        result_json: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn row_to_portfolio(row: &Row<'_>) -> rusqlite::Result<InvestmentPortfolioRecord> {
    Ok(InvestmentPortfolioRecord {
        portfolio_id: row.get(0)?,
        name: row.get(1)?,
        currency: row.get(2)?,
        rebalance_frequency: row.get(3)?,
        components_json: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}
