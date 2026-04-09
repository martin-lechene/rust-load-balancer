use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use http::Uri;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use lru::LruCache;
use parking_lot::{Mutex, RwLock};
use rand::Rng;
use serde::Serialize;
use tracing::{error, info, warn};

use crate::cli::Algorithm;
use crate::http_common::{header_should_strip, x_forwarded_for_value};
use crate::upstream::{Backend, BackendStats};

type HttpClient = Client<HttpConnector, Full<Bytes>>;

struct WeightedState {
    current_weights: Vec<i64>,
}

/// HTTP reverse proxy with pluggable selection algorithms.
pub struct LoadBalancer {
    backends: Vec<Arc<Backend>>,
    algorithm: Algorithm,
    rr_index: AtomicUsize,
    client: HttpClient,
    timeout: Duration,
    max_retries: usize,
    request_count: AtomicU64,
    weighted_state: RwLock<WeightedState>,
    ip_hash: Mutex<LruCache<String, usize>>,
}

#[derive(Serialize)]
pub struct LbStats {
    pub total_requests: u64,
    pub algorithm: String,
    pub backends: Vec<BackendStats>,
}

impl LoadBalancer {
    #[must_use]
    pub fn new(
        backends: Vec<Arc<Backend>>,
        algorithm: Algorithm,
        timeout: Duration,
        max_retries: usize,
        ip_hash_cache_capacity: usize,
    ) -> Arc<Self> {
        let n = backends.len();
        let cap = NonZeroUsize::new(ip_hash_cache_capacity.max(1)).unwrap();
        Arc::new(Self {
            backends,
            algorithm,
            rr_index: AtomicUsize::new(0),
            client: Client::builder(TokioExecutor::new())
                .pool_idle_timeout(Duration::from_secs(90))
                .build(HttpConnector::new()),
            timeout,
            max_retries,
            request_count: AtomicU64::new(0),
            weighted_state: RwLock::new(WeightedState {
                current_weights: vec![0; n],
            }),
            ip_hash: Mutex::new(LruCache::new(cap)),
        })
    }

    #[must_use]
    pub fn healthy_backends(&self) -> Vec<(usize, &Arc<Backend>)> {
        self.backends
            .iter()
            .enumerate()
            .filter(|(_, b)| b.is_healthy())
            .collect()
    }

    #[must_use]
    pub fn select_backend(&self, client_ip: &str) -> Option<Arc<Backend>> {
        let healthy = self.healthy_backends();
        if healthy.is_empty() {
            return None;
        }

        match self.algorithm {
            Algorithm::RoundRobin => {
                let pos = self.rr_index.fetch_add(1, Ordering::Relaxed) % healthy.len();
                let (idx, _) = healthy[pos];
                Some(self.backends[idx].clone())
            }
            Algorithm::LeastConnections => {
                let (idx, _) = *healthy
                    .iter()
                    .min_by_key(|(_, b)| b.active_connections.load(Ordering::Relaxed))
                    .expect("healthy non-empty");
                Some(self.backends[idx].clone())
            }
            Algorithm::Random => {
                let pos = rand::thread_rng().gen_range(0..healthy.len());
                let (idx, _) = healthy[pos];
                Some(self.backends[idx].clone())
            }
            Algorithm::IpHash => {
                {
                    let mut cache = self.ip_hash.lock();
                    if let Some(&cached_idx) = cache.get(client_ip) {
                        if let Some(b) = self.backends.get(cached_idx) {
                            if b.is_healthy() {
                                return Some(b.clone());
                            }
                        }
                    }
                }
                let hash = fnv1a_ip_hash(client_ip);
                let pos = hash % healthy.len();
                let (idx, _) = healthy[pos];
                {
                    let mut cache = self.ip_hash.lock();
                    cache.put(client_ip.to_string(), idx);
                }
                Some(self.backends[idx].clone())
            }
            Algorithm::WeightedRoundRobin => {
                let mut state = self.weighted_state.write();
                for i in 0..state.current_weights.len() {
                    let in_healthy = healthy.iter().any(|(oi, _)| *oi == i);
                    if !in_healthy {
                        state.current_weights[i] = 0;
                    }
                }
                let total_w: i64 = healthy.iter().map(|(_, b)| i64::from(b.weight)).sum();
                for (oi, b) in &healthy {
                    state.current_weights[*oi] += i64::from(b.weight);
                }
                let (best_oi, _) = *healthy
                    .iter()
                    .max_by_key(|(oi, _)| state.current_weights[*oi])
                    .expect("healthy non-empty");
                state.current_weights[best_oi] -= total_w;
                Some(self.backends[best_oi].clone())
            }
        }
    }

    /// Proxy request to a selected backend; buffers request and response bodies.
    pub async fn forward(
        &self,
        method: &http::Method,
        uri: &http::Uri,
        headers: &http::HeaderMap,
        body_bytes: Bytes,
        client_ip: &str,
    ) -> Result<http::Response<Full<Bytes>>, anyhow::Error> {
        self.request_count.fetch_add(1, Ordering::Relaxed);
        let mut last_resp = error_response(503, "No healthy backends");

        for attempt in 0..=self.max_retries {
            let Some(backend) = self.select_backend(client_ip) else {
                return Ok(error_response(503, "No healthy backends available"));
            };
            backend.active_connections.fetch_add(1, Ordering::Relaxed);
            backend.total_requests.fetch_add(1, Ordering::Relaxed);
            let start = Instant::now();

            let url_string = format!(
                "{}{}",
                backend.url.trim_end_matches('/'),
                uri.path_and_query()
                    .map_or("/", http::uri::PathAndQuery::as_str)
            );
            let outbound: Uri = if let Ok(u) = url_string.parse() {
                u
            } else {
                backend.active_connections.fetch_sub(1, Ordering::Relaxed);
                return Ok(error_response(500, "Invalid backend URI"));
            };

            let xff = x_forwarded_for_value(headers, client_ip);
            let xfb = format!("rust-lb/{}", env!("CARGO_PKG_VERSION"));
            let xfb_hv = http::HeaderValue::try_from(xfb.as_str())
                .unwrap_or_else(|_| http::HeaderValue::from_static("rust-lb"));

            let mut req_builder = http::Request::builder()
                .method(method.clone())
                .uri(outbound);
            {
                let h = req_builder.headers_mut().expect("builder with uri");
                for (k, v) in headers {
                    if !header_should_strip(k) {
                        h.append(k.clone(), v.clone());
                    }
                }
                h.insert("x-forwarded-for", xff);
                h.insert("x-forwarded-by", xfb_hv);
            }
            let proxy_req = req_builder.body(Full::new(body_bytes.clone()))?;

            let result = tokio::time::timeout(self.timeout, self.client.request(proxy_req)).await;
            let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
            backend
                .total_latency_ms
                .fetch_add(elapsed_ms, Ordering::Relaxed);
            backend.active_connections.fetch_sub(1, Ordering::Relaxed);

            match result {
                Ok(Ok(resp)) => {
                    let status = resp.status();
                    if status.is_server_error() && attempt < self.max_retries {
                        backend.total_errors.fetch_add(1, Ordering::Relaxed);
                        let _ = resp.into_body().collect().await;
                        warn!(
                            backend = %backend.url,
                            %status,
                            attempt = attempt + 1,
                            max = self.max_retries,
                            "backend error, retrying"
                        );
                        last_resp = error_response(status.as_u16(), "Backend error");
                        continue;
                    }
                    let (parts, body) = resp.into_parts();
                    let collected = body.collect().await?;
                    let bytes = collected.to_bytes();
                    info!(
                        method = %method,
                        path = %uri.path(),
                        %status,
                        latency_ms = elapsed_ms,
                        backend = %backend.url,
                        "proxied"
                    );
                    return Ok(http::Response::from_parts(parts, Full::new(bytes)));
                }
                Ok(Err(e)) => {
                    backend.total_errors.fetch_add(1, Ordering::Relaxed);
                    error!(backend = %backend.url, error = %e, "backend request failed");
                    last_resp = error_response(502, "Bad Gateway");
                }
                Err(_) => {
                    backend.total_errors.fetch_add(1, Ordering::Relaxed);
                    warn!(
                        backend = %backend.url,
                        latency_ms = elapsed_ms,
                        "backend timeout"
                    );
                    last_resp = error_response(504, "Gateway Timeout");
                }
            }
        }
        Ok(last_resp)
    }

    #[must_use]
    pub fn stats(&self) -> LbStats {
        LbStats {
            total_requests: self.request_count.load(Ordering::Relaxed),
            algorithm: format!("{:?}", self.algorithm),
            backends: self.backends.iter().map(|b| b.stats()).collect(),
        }
    }

    #[must_use]
    pub fn total_backends(&self) -> usize {
        self.backends.len()
    }
}

#[must_use]
pub fn error_response(code: u16, msg: &'static str) -> http::Response<Full<Bytes>> {
    let body = serde_json::json!({ "error": msg, "code": code }).to_string();
    http::Response::builder()
        .status(code)
        .header(http::header::CONTENT_TYPE, "application/json")
        .body(Full::new(Bytes::from(body)))
        .expect("valid error response")
}

#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn fnv1a_ip_hash(client_ip: &str) -> usize {
    let mut h: u64 = 14_695_981_039_346_656_037;
    for byte in client_ip.bytes() {
        h ^= u64::from(byte);
        h = h.wrapping_mul(1_099_511_628_211);
    }
    h as usize
}

/// Collect request body from Hyper [`Incoming`].
pub async fn collect_incoming_body(body: Incoming) -> Result<Bytes, anyhow::Error> {
    let collected = body
        .collect()
        .await
        .map_err(|e| anyhow::anyhow!("read body: {e}"))?;
    Ok(collected.to_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_url_builds() {
        let uri: http::Uri = "http://lb/foo?x=1".parse().unwrap();
        let base = "http://10.0.0.1:3000";
        let s = format!(
            "{}{}",
            base.trim_end_matches('/'),
            uri.path_and_query()
                .map_or("/", http::uri::PathAndQuery::as_str)
        );
        assert_eq!(s, "http://10.0.0.1:3000/foo?x=1");
    }

    #[test]
    fn fnv_stable() {
        assert_eq!(fnv1a_ip_hash("192.168.0.1"), fnv1a_ip_hash("192.168.0.1"));
    }
}
