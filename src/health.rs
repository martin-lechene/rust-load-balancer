use std::sync::Arc;
use std::time::Duration;

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use tracing::{info, warn};

use crate::upstream::Backend;

type HealthClient = Client<HttpConnector, Full<Bytes>>;

/// Periodically GET `{backend}/health` and update [`Backend::set_healthy`].
pub async fn health_checker(backends: Vec<Arc<Backend>>, interval: Duration) {
    let client: HealthClient = Client::builder(TokioExecutor::new()).build(HttpConnector::new());
    loop {
        for b in &backends {
            let check_url = format!("{}/health", b.url.trim_end_matches('/'));
            let uri: http::Uri = match check_url.parse() {
                Ok(u) => u,
                Err(e) => {
                    tracing::error!(backend = %b.url, error = %e, "invalid health check URL");
                    b.set_healthy(false);
                    continue;
                }
            };
            let req = match http::Request::get(uri).body(Full::new(Bytes::new())) {
                Ok(r) => r,
                Err(e) => {
                    tracing::error!(backend = %b.url, error = %e, "invalid health request");
                    b.set_healthy(false);
                    continue;
                }
            };
            let result = tokio::time::timeout(Duration::from_secs(3), client.request(req)).await;
            let was = b.is_healthy();
            let now = match result {
                Ok(Ok(resp)) => {
                    let (parts, body) = resp.into_parts();
                    let ok = parts.status.is_success();
                    if let Ok(collected) = body.collect().await {
                        drop(collected.to_bytes());
                    }
                    ok
                }
                Ok(Err(e)) => {
                    tracing::debug!(backend = %b.url, error = %e, "health check request error");
                    false
                }
                Err(_) => false,
            };
            b.set_healthy(now);
            if was && !now {
                warn!(backend = %b.url, "backend unhealthy");
            } else if !was && now {
                info!(backend = %b.url, "backend healthy");
            }
        }
        tokio::time::sleep(interval).await;
    }
}
