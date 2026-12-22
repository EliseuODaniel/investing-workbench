use axum::extract::State;
use axum::http::{header, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Response};
use rust_embed::RustEmbed;

use crate::state::AppState;

#[derive(RustEmbed)]
#[folder = "$IWB_FRONTEND_DIST"]
struct FrontendAssets;

/// Serve embedded SPA assets, falling back to `index.html` for client-side routes
/// (`/`, `/comparar`, `/renda-fixa`, `/carteiras`, `/catalogo`, `/simular`, `/resultados`,
/// `/laboratorio/*`), honoring optional `IWB_BASE_PATH`.
pub async fn spa_handler(State(state): State<AppState>, uri: Uri) -> Response {
    let mut path = uri.path();
    if let Some(base) = state.base_path() {
        if let Some(stripped) = path.strip_prefix(base) {
            path = stripped;
        }
    }
    let raw_path = path.trim_start_matches('/');

    // Never shadow `/api/...` routes with the SPA HTML fallback.
    if raw_path == "api" || raw_path.starts_with("api/") {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({
                "code": "not_found",
                "message": format!("API endpoint '/{raw_path}' not found")
            })),
        )
            .into_response();
    }

    let candidate = if raw_path.is_empty() {
        "index.html"
    } else {
        raw_path
    };

    if let Some(asset) = FrontendAssets::get(candidate) {
        return asset_response(candidate, asset.data.into_owned());
    }

    // SPA client-side deep-link fallback to index.html if embedded.
    if let Some(index) = FrontendAssets::get("index.html") {
        return asset_response("index.html", index.data.into_owned());
    }

    (
        StatusCode::OK,
        Html(
            "<!doctype html><html><head><meta charset=\"utf-8\"><title>Investing Workbench v2</title></head>\
             <body><h1>Investing Workbench v2 (Rust Server)</h1>\
             <p>Frontend assets were not embedded in this build. Build <code>frontend/dist</code> or query <code>/api/v1/system/status</code> and <code>/api/v1/openapi.json</code>.</p>\
             </body></html>",
        ),
    )
        .into_response()
}

fn asset_response(path: &str, bytes: Vec<u8>) -> Response {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let cache_control = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    (
        [
            (header::CONTENT_TYPE, mime.as_ref()),
            (header::CACHE_CONTROL, cache_control),
        ],
        bytes,
    )
        .into_response()
}
