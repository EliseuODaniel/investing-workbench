use axum::extract::{Request, State};
use axum::http::{header, HeaderName, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use uuid::Uuid;

use iwb_domain::common::ApiErrorBody;

use crate::state::AppState;

pub static X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// Attach or propagate `x-request-id` on every HTTP request and response.
pub async fn request_id_middleware(mut req: Request, next: Next) -> Response {
    let request_id = req
        .headers()
        .get(&X_REQUEST_ID)
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.trim().is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    if let Ok(val) = HeaderValue::from_str(&request_id) {
        req.headers_mut().insert(X_REQUEST_ID.clone(), val);
    }

    let mut response = next.run(req).await;
    if let Ok(val) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert(X_REQUEST_ID.clone(), val);
    }
    response
}

/// Loopback-first Host header guard to prevent DNS rebinding / accidental remote exposure.
pub async fn loopback_guard_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    if state.allow_non_loopback() {
        return next.run(req).await;
    }

    if let Some(host_header) = req.headers().get(header::HOST).and_then(|v| v.to_str().ok()) {
        if !is_loopback_host(host_header) {
            let request_id = req
                .headers()
                .get(&X_REQUEST_ID)
                .and_then(|v| v.to_str().ok())
                .map(ToOwned::to_owned);
            let body = ApiErrorBody {
                code: "loopback_only".into(),
                message: format!(
                    "Host '{host_header}' rejected: server is running in loopback-first mode"
                ),
                request_id,
            };
            return (StatusCode::FORBIDDEN, Json(body)).into_response();
        }
    }

    next.run(req).await
}

/// Check whether a `Host` header value refers to a loopback address.
pub fn is_loopback_host(host_header: &str) -> bool {
    let host = host_header.trim();
    if let Some(bracketed) = host.strip_prefix('[') {
        let ipv6 = bracketed.split(']').next().unwrap_or("");
        return ipv6 == "::1";
    }
    let hostname = host.split(':').next().unwrap_or("").to_ascii_lowercase();
    matches!(hostname.as_str(), "localhost" | "127.0.0.1" | "::1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_host_detection_handles_ipv4_ipv6_and_localhost() {
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("127.0.0.1:8000"));
        assert!(is_loopback_host("localhost:5173"));
        assert!(is_loopback_host("[::1]:8000"));
        assert!(!is_loopback_host("0.0.0.0:8000"));
        assert!(!is_loopback_host("192.168.1.10:8000"));
        assert!(!is_loopback_host("example.com"));
    }
}
