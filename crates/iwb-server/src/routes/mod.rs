pub mod assistant;
pub mod backtest;
pub mod datasets;
pub mod fixed_income;
pub mod investments;
pub mod pairs;
pub mod quant_lab;
pub mod system;
pub mod workspaces;

use axum::routing::{delete, get, patch, post};
use axum::Router;

use crate::state::AppState;

pub use system::{health_live, list_configs, openapi_json, system_metrics, system_status, HealthLiveResponse};

/// Build the complete REST API router (mounted under both `/api` and `/api/v1`).
pub fn api_subrouter() -> Router<AppState> {
    Router::new()
        // System & Configs
        .route("/", get(system::api_root))
        .route("/health/live", get(system::health_live))
        .route("/system/status", get(system::system_status))
        .route("/system/metrics", get(system::system_metrics))
        .route("/openapi.json", get(system::openapi_json))
        .route("/configs", get(system::list_configs))
        // Investments & Catalog
        .route("/investments/catalog", get(investments::get_catalog))
        .route("/investments/compare", post(investments::compare_investments))
        .route(
            "/investments/market-rankings",
            post(investments::market_rankings),
        )
        .route(
            "/investments/product-data/refresh",
            post(investments::refresh_product_data),
        )
        // Fixed Income BR
        .route("/fixed-income/gross-up", post(fixed_income::gross_up))
        .route(
            "/fixed-income/mark-to-market-stress",
            post(fixed_income::mark_to_market_stress),
        )
        // Backtest, Jobs, Runs & Scenarios
        .route("/backtest", post(backtest::run_backtest))
        .route(
            "/backtest/jobs",
            post(backtest::create_backtest_job).get(backtest::list_backtest_jobs),
        )
        .route("/backtest/jobs/{job_id}", get(backtest::get_backtest_job))
        .route(
            "/backtest/jobs/{job_id}/cancel",
            post(backtest::cancel_backtest_job),
        )
        .route(
            "/backtest/jobs/{job_id}/resume",
            post(backtest::resume_backtest_job),
        )
        .route(
            "/backtest/jobs/{job_id}/response",
            get(backtest::get_backtest_job_response),
        )
        .route(
            "/backtests/strategy-catalog",
            get(backtest::strategy_catalog),
        )
        .route(
            "/backtests/strategy-setup-plan",
            post(backtest::strategy_setup_plan),
        )
        .route("/runs", get(backtest::list_runs))
        .route("/runs/{run_id}/response", get(backtest::get_run_response))
        .route("/runs/{run_id}/config", get(backtest::get_run_config))
        .route(
            "/runs/{run_id}/data-profile",
            get(backtest::get_run_data_profile),
        )
        .route(
            "/runs/{run_id}/strategies/{strategy}/trades.csv",
            get(backtest::download_trades_csv),
        )
        .route(
            "/runs/{run_id}/report.html",
            get(backtest::download_run_report_html),
        )
        .route(
            "/scenarios/wege3-regra-a",
            post(backtest::run_wege3_scenario),
        )
        // Datasets
        .route("/datasets", get(datasets::list_datasets))
        .route(
            "/datasets/refresh-due",
            get(datasets::list_due_datasets).post(datasets::refresh_due_datasets),
        )
        .route("/datasets/import", post(datasets::import_dataset))
        .route("/datasets/{dataset_id}", get(datasets::get_dataset))
        .route(
            "/datasets/{dataset_id}/refresh",
            post(datasets::refresh_dataset),
        )
        .route(
            "/datasets/{dataset_id}/refresh-policy",
            post(datasets::set_dataset_refresh_policy),
        )
        // Quant Lab: Experiments, Optimizations, Walk-Forward, Monte Carlo
        .route("/experiments", get(quant_lab::list_experiments))
        .route(
            "/experiments/{experiment_type}/{experiment_id}",
            get(quant_lab::get_experiment),
        )
        .route("/optimizations/plan", post(quant_lab::plan_optimization))
        .route(
            "/optimizations",
            post(quant_lab::run_optimization).get(quant_lab::list_optimizations),
        )
        .route("/optimizations/{id}", get(quant_lab::get_optimization))
        .route(
            "/optimizations/{id}/results",
            get(quant_lab::get_optimization),
        )
        .route(
            "/walkforward",
            post(quant_lab::run_walkforward).get(quant_lab::list_walkforwards),
        )
        .route("/walkforward/{id}", get(quant_lab::get_walkforward))
        .route("/walkforward/{id}/results", get(quant_lab::get_walkforward))
        .route(
            "/montecarlo",
            post(quant_lab::run_montecarlo).get(quant_lab::list_montecarlos),
        )
        .route("/montecarlo/{id}", get(quant_lab::get_montecarlo))
        .route("/montecarlo/{id}/results", get(quant_lab::get_montecarlo))
        // Pairs Trading
        .route("/pairs/universes", get(pairs::list_universes))
        .route("/pairs/universe/resolve", post(pairs::resolve_universe))
        .route("/pairs/screener", post(pairs::screen_pairs))
        .route(
            "/pairs/backtests",
            post(pairs::run_pairs_backtest).get(pairs::list_pairs_backtests),
        )
        .route("/pairs/backtests/batch", post(pairs::run_pairs_batch))
        .route(
            "/pairs/backtests/jobs",
            post(pairs::create_pairs_job).get(pairs::list_pairs_jobs),
        )
        .route(
            "/pairs/backtests/jobs/batch",
            post(pairs::create_pairs_job),
        )
        .route("/pairs/backtests/jobs/{job_id}", get(pairs::get_pairs_job))
        .route(
            "/pairs/backtests/jobs/{job_id}/cancel",
            post(pairs::cancel_pairs_job),
        )
        .route(
            "/pairs/backtests/jobs/{job_id}/resume",
            post(pairs::resume_pairs_job),
        )
        .route(
            "/pairs/backtests/jobs/{job_id}/response",
            get(pairs::get_pairs_job_response),
        )
        .route("/pairs/backtests/{id}", get(pairs::get_pairs_backtest))
        .route(
            "/pairs/backtests/{id}/results",
            get(pairs::get_pairs_backtest),
        )
        // Allocations, Research Workspaces, Investment Workspaces & Radars
        .route(
            "/allocations/rebalance-plan",
            post(workspaces::build_allocation_rebalance_plan),
        )
        .route(
            "/allocations/workspaces",
            get(workspaces::list_allocation_workspaces).post(workspaces::save_allocation_workspace),
        )
        .route(
            "/allocations/workspaces/import",
            post(workspaces::save_allocation_workspace),
        )
        .route(
            "/allocations/workspaces/{id}",
            get(workspaces::get_allocation_workspace)
                .patch(workspaces::update_allocation_workspace)
                .delete(workspaces::delete_allocation_workspace),
        )
        .route(
            "/research-workspaces",
            get(workspaces::list_research_workspaces).post(workspaces::save_research_workspace),
        )
        .route(
            "/research-workspaces/import",
            post(workspaces::save_research_workspace),
        )
        .route(
            "/research-workspaces/{id}",
            get(workspaces::get_research_workspace)
                .patch(workspaces::update_research_workspace),
        )
        .route(
            "/research-workspaces/{id}/report",
            get(workspaces::get_research_workspace_report),
        )
        .route(
            "/investments/workspaces/portfolios",
            get(workspaces::list_saved_portfolios).post(workspaces::save_portfolio),
        )
        .route(
            "/investments/workspaces/portfolios/{id}",
            delete(workspaces::delete_portfolio),
        )
        .route(
            "/investments/workspaces/pairs-radar",
            get(workspaces::list_pairs_radar).post(workspaces::save_pairs_radar),
        )
        .route(
            "/investments/workspaces/pairs-radar/{id}",
            delete(workspaces::delete_pairs_radar),
        )
        .route(
            "/investments/workspaces/strategy-radar",
            get(workspaces::list_strategy_radar).post(workspaces::save_strategy_radar),
        )
        .route(
            "/investments/workspaces/strategy-radar/{id}",
            delete(workspaces::delete_strategy_radar),
        )
        .route(
            "/investments/workspaces/strategy-setup-runs",
            get(workspaces::list_strategy_setup_runs).post(workspaces::save_strategy_setup_run),
        )
        .route(
            "/investments/workspaces/strategy-setup-scores",
            get(workspaces::list_strategy_setup_scores),
        )
        // AI Assistant (Adro Bridge + Cloud API)
        .route("/assistant/status", get(assistant::assistant_status))
        .route(
            "/assistant/threads",
            get(assistant::list_threads).post(assistant::create_thread),
        )
        .route("/assistant/threads/{id}", get(assistant::get_thread))
        .route("/assistant/turns", post(assistant::start_turn))
        .route("/assistant/turns/{id}", get(assistant::get_turn))
        .route("/assistant/turns/{id}/cancel", post(assistant::cancel_turn))
        // Keep `patch` import used cleanly (already used above)
        .route("/health", patch(system::health_live))
}
