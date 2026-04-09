use std::net::SocketAddr;
use std::sync::Arc;

use http::Response;
use http_body_util::Full;
use hyper::body::{Bytes, Incoming};

use crate::load_balancer::{collect_incoming_body, error_response, LoadBalancer};

/// Route admin vs proxy; `admin_token` if `Some` protects `/__lb/*`.
pub async fn dispatch(
    lb: Arc<LoadBalancer>,
    req: http::Request<Incoming>,
    remote: SocketAddr,
    admin_token: Option<&str>,
) -> http::Response<Full<Bytes>> {
    let path = req.uri().path().to_string();
    match path.as_str() {
        "/__lb/stats" | "/__lb/health" => {
            if !admin_authorized(req.headers(), admin_token) {
                return error_response(401, "Unauthorized");
            }
            admin(&lb, path.as_str(), req).await
        }
        _ => proxy(lb, req, remote).await,
    }
}

fn admin_authorized(headers: &http::HeaderMap, token: Option<&str>) -> bool {
    match token {
        None => true,
        Some(expected) => {
            let bearer = headers
                .get(http::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.strip_prefix("Bearer "))
                .is_some_and(|t| t == expected);
            let header = headers
                .get("x-admin-token")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|t| t == expected);
            bearer || header
        }
    }
}

async fn admin(
    lb: &Arc<LoadBalancer>,
    path: &str,
    req: http::Request<Incoming>,
) -> http::Response<Full<Bytes>> {
    if let Err(e) = collect_incoming_body(req.into_body()).await {
        tracing::warn!(error = %e, "admin request body");
    }
    match path {
        "/__lb/stats" => {
            let json =
                serde_json::to_string_pretty(&lb.stats()).unwrap_or_else(|_| "{}".to_string());
            Response::builder()
                .status(200)
                .header(http::header::CONTENT_TYPE, "application/json")
                .body(Full::new(Bytes::from(json)))
                .unwrap_or_else(|_| error_response(500, "Internal Server Error"))
        }
        "/__lb/health" => {
            let h = lb.healthy_backends().len();
            let t = lb.total_backends();
            let s = if h > 0 { 200 } else { 503 };
            let body = serde_json::json!({ "healthy": h, "total": t }).to_string();
            Response::builder()
                .status(s)
                .header(http::header::CONTENT_TYPE, "application/json")
                .body(Full::new(Bytes::from(body)))
                .unwrap_or_else(|_| error_response(500, "Internal Server Error"))
        }
        _ => error_response(404, "Not Found"),
    }
}

async fn proxy(
    lb: Arc<LoadBalancer>,
    req: http::Request<Incoming>,
    remote: SocketAddr,
) -> http::Response<Full<Bytes>> {
    let client_ip = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next().map(str::trim))
        .map_or_else(|| remote.ip().to_string(), std::string::ToString::to_string);

    let (parts, body) = req.into_parts();
    let body_bytes = match collect_incoming_body(body).await {
        Ok(b) => b,
        Err(e) => {
            tracing::error!(error = %e, "read client body");
            return error_response(400, "Bad Request");
        }
    };

    match lb
        .forward(
            &parts.method,
            &parts.uri,
            &parts.headers,
            body_bytes,
            &client_ip,
        )
        .await
    {
        Ok(r) => r,
        Err(e) => {
            tracing::error!(error = %e, "forward");
            error_response(502, "Bad Gateway")
        }
    }
}
