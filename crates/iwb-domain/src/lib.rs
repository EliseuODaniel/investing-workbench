//! Domain models and quantitative contracts for Investing Workbench v2.
//!
//! Each domain lives in its own subdirectory (`src/<domain>/mod.rs`) so parallel
//! feature waves can evolve domain implementations independently without
//! contending on `lib.rs`.

pub mod common;
pub mod error;

pub mod allocations;
pub mod backtest;
pub mod calendar;
pub mod execution;
pub mod fixed_income;
pub mod investments;
pub mod montecarlo;
pub mod optimizations;
pub mod pairs_trading;
pub mod portfolio;
pub mod readiness;
pub mod scenarios;
pub mod stats;
pub mod strategies;
pub mod tax;
pub mod walkforward;

pub use common::*;
pub use error::{DomainError, DomainResult};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn domain_comparison_request_roundtrips_json() {
        let req = investments::InvestmentComparisonRequest {
            asset_ids: vec!["SELIC_PROXY".into(), "BOVA11".into()],
            start_date: NaiveDate::from_ymd_opt(2021, 1, 1).unwrap(),
            end_date: None,
            initial_capital: 10_000.0,
            monthly_contribution: 500.0,
            benchmark_ids: vec!["selic_cash".into()],
            decision_profile: investments::DecisionProfile::default(),
        };
        let encoded = serde_json::to_string(&req).expect("serialize");
        let decoded: investments::InvestmentComparisonRequest =
            serde_json::from_str(&encoded).expect("deserialize");
        assert_eq!(decoded, req);
    }
}
