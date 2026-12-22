pub mod analytics;
pub mod catalog;
pub mod engine;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::common::{Currency, DataSourceInfo, StudyQuality, WarningItem};

pub use analytics::*;
pub use catalog::*;
pub use engine::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetClass {
    FixedIncome,
    Equities,
    Etf,
    Reit,
    Crypto,
    Fx,
    Commodity,
    CashProxy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct InvestmentCatalogItem {
    pub asset_id: String,
    pub display_name: String,
    pub asset_class: AssetClass,
    pub currency: Currency,
    pub ticker: Option<String>,
    pub tags: Vec<String>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct DecisionProfile {
    pub objective: String,
    pub horizon_years: u16,
    pub liquidity_need: String,
    pub mark_to_market_tolerance: String,
    pub tax_view: String,
    pub monthly_income_target: f64,
}

impl Default for DecisionProfile {
    fn default() -> Self {
        Self {
            objective: "balanced".to_string(),
            horizon_years: 5,
            liquidity_need: "monthly".to_string(),
            mark_to_market_tolerance: "medium".to_string(),
            tax_view: "gross".to_string(),
            monthly_income_target: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct InvestmentComparisonRequest {
    pub asset_ids: Vec<String>,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub initial_capital: f64,
    pub monthly_contribution: f64,
    pub benchmark_ids: Vec<String>,
    pub decision_profile: DecisionProfile,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct InvestmentComparisonRow {
    pub asset_id: String,
    pub final_value: f64,
    pub total_contributed: f64,
    pub total_return_pct: f64,
    pub cagr_pct: f64,
    pub max_drawdown_pct: f64,
    pub annualized_volatility_pct: f64,
    pub sharpe_ratio: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct InvestmentComparisonSummary {
    pub rows: Vec<InvestmentComparisonRow>,
    pub quality: StudyQuality,
    pub sources: Vec<DataSourceInfo>,
    pub warnings: Vec<WarningItem>,
    pub disclaimer: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct InvestmentRankingRequest {
    pub asset_ids: Vec<String>,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub metric: String,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct InvestmentRankingItem {
    pub rank: usize,
    pub asset_id: String,
    pub score: f64,
    pub total_return_pct: f64,
    pub max_drawdown_pct: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curated_catalog_has_all_61_instruments_and_14_presets() {
        let items = curated_b3_catalog();
        assert_eq!(items.len(), 61);
        assert!(find_catalog_instrument("SARDINHA40_B3").is_some());
        assert!(find_catalog_instrument("IMAB11").is_some());
        assert!(find_catalog_instrument("B5P211").is_some());
        assert!(find_catalog_instrument("TD_IPCA_5A").is_some());
        assert_eq!(
            find_catalog_instrument("CDI_INDEX").unwrap().evidence_type,
            EvidenceType::ReferenceIndex
        );
        assert_eq!(
            find_catalog_instrument("TD_SELIC").unwrap().evidence_type,
            EvidenceType::RetailTreasurySimulation
        );
        assert_eq!(
            find_catalog_instrument("SELIC_PROXY").unwrap().evidence_type,
            EvidenceType::EconomicProxy
        );
        assert_eq!(curated_presets().len(), 14);
    }

    #[test]
    fn drawdown_pain_translates_peak_to_trough_in_brl() {
        let dates = vec![
            NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(),
            NaiveDate::from_ymd_opt(2024, 2, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 3, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 4, 1).unwrap(),
        ];
        let curve = DatedSeries::new(dates, vec![10_000.0, 12_000.0, 9_000.0, 12_500.0]).unwrap();
        let pain = compute_drawdown_pain(&curve);
        assert!((pain.max_drawdown_pct - (-25.0)).abs() < 1e-6);
        assert!((pain.peak_to_trough_loss_brl - 3_000.0).abs() < 1e-6);
        assert!(pain.recovered);
        assert!(pain.recovery_months.unwrap() > 1.5);
    }
}
