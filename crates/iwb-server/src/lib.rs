//! HTTP/SPA server and CLI entrypoint (`iwb`) for Investing Workbench v2.

pub mod cli;
pub mod market_data;
pub mod middleware;
pub mod openapi;
pub mod routes;
pub mod spa;
pub mod state;

use axum::extract::{Request, State};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::Response;
use axum::Router;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;

use crate::middleware::{loopback_guard_middleware, request_id_middleware};
use crate::state::AppState;

/// Default maximum HTTP request body size (2 MiB).
pub const DEFAULT_BODY_LIMIT_BYTES: usize = 2 * 1024 * 1024;

async fn metrics_middleware(State(state): State<AppState>, req: Request, next: Next) -> Response {
    state.metrics().record_request();
    let resp = next.run(req).await;
    if resp.status().is_server_error() {
        state.metrics().record_error();
    }
    resp
}

/// Build the Axum application router with `/api` + `/api/v1` routes, middlewares, and embedded SPA fallback.
pub fn build_app(state: AppState) -> Router {
    let v1_router = routes::api_subrouter();
    let legacy_api_router = routes::api_subrouter();

    Router::new()
        .nest("/api/v1", v1_router)
        .nest("/api", legacy_api_router)
        .fallback(spa::spa_handler)
        .layer(from_fn_with_state(state.clone(), metrics_middleware))
        .layer(from_fn_with_state(
            state.clone(),
            loopback_guard_middleware,
        ))
        .layer(axum::middleware::from_fn(request_id_middleware))
        .layer(RequestBodyLimitLayer::new(DEFAULT_BODY_LIMIT_BYTES))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use iwb_data::Database;
    use tower::ServiceExt;

    fn test_state() -> AppState {
        let db = Database::open_in_memory().expect("in-memory db");
        AppState::new(db, "127.0.0.1".into(), false)
    }

    #[tokio::test]
    async fn health_status_metrics_and_openapi_endpoints_respond_ok() {
        let app = build_app(test_state());

        for uri in [
            "/api/v1/health/live",
            "/api/health/live",
            "/api/v1/system/status",
            "/api/system/status",
            "/api/v1/system/metrics",
            "/api/v1/openapi.json",
            "/api/configs",
            "/api/investments/catalog",
            "/api/backtests/strategy-catalog",
            "/api/v1/assistant/status",
        ] {
            let resp = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(uri)
                        .header("host", "127.0.0.1:8774")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "failed on {uri}");
            assert!(resp.headers().contains_key("x-request-id"));
        }
    }

    #[tokio::test]
    async fn fixed_income_gross_up_and_mtm_stress_return_api_source() {
        let app = build_app(test_state());

        let gross_req = serde_json::json!({
            "initial_capital": 50000.0,
            "holding_days": 365,
            "cdi_annual_pct": 11.25,
            "ipca_annual_pct": 4.5,
            "cdb_pct_cdi": 100.0,
            "lci_lca_pct_cdi": 90.0,
            "debenture_ipca_spread_pct": 6.5,
            "tesouro_selic_spread_pct": 0.1,
            "tesouro_ipca_spread_pct": 6.2
        });
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/fixed-income/gross-up")
                    .header("host", "127.0.0.1:8774")
                    .header("content-type", "application/json")
                    .body(Body::from(gross_req.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["source"], "api");
        assert_eq!(body["rows"].as_array().unwrap().len(), 5);

        let mtm_req = serde_json::json!({
            "initial_capital": 50000.0,
            "real_rate_shock_bps": 150.0,
            "ipca_coupon_rate_pct": 6.2,
            "ipca_annual_pct": 4.5,
            "selic_annual_pct": 11.25,
            "modified_duration_years": 7.5,
            "holding_months": 12
        });
        let mtm_resp = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/fixed-income/mark-to-market-stress")
                    .header("host", "127.0.0.1:8774")
                    .header("content-type", "application/json")
                    .body(Body::from(mtm_req.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(mtm_resp.status(), StatusCode::OK);
        let mtm_bytes = to_bytes(mtm_resp.into_body(), 1024 * 1024).await.unwrap();
        let mtm_body: serde_json::Value = serde_json::from_slice(&mtm_bytes).unwrap();
        assert_eq!(mtm_body["source"], "api");
        assert!(mtm_body["tesouro_ipca"]["pnl_impact_brl"].as_f64().unwrap() < 0.0);
    }

    #[tokio::test]
    async fn strategy_catalog_matches_frontend_contract_shape() {
        let app = build_app(test_state());
        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/backtests/strategy-catalog")
                    .header("host", "127.0.0.1:8774")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let strategies = body["strategies"].as_array().expect("strategies array");
        assert!(!strategies.is_empty());
        assert!(strategies[0]["required_inputs"]
            .as_array()
            .is_some_and(|a| !a.is_empty()));
        assert!(strategies[0]["supported_timeframes"].is_array());
        assert!(strategies[0]["risk_notes"].is_array());
        assert!(body["score_dimensions"].is_array());
        assert!(body["radar_plan"].is_array());
    }

    #[tokio::test]
    async fn loopback_guard_rejects_non_loopback_host_when_disabled() {
        let app = build_app(test_state());
        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health/live")
                    .header("host", "evil.example.com:8774")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    }
}
