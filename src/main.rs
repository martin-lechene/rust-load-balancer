use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::{Parser, ValueEnum};
use dashmap::DashMap;
use hyper::service::{make_service_fn, service_fn};
use hyper::{Body, Client, Request, Response, Server, StatusCode, Uri};
use parking_lot::RwLock;
use rand::Rng;
use serde::Serialize;
use tracing::{error, info, warn};

#[derive(Parser, Debug)]
#[command(name = "load_balancer", about = "A high-performance HTTP load balancer in Rust", version = "0.1.0")]
struct Cli {
    #[arg(short, long, default_value = "127.0.0.1:8080")]
    listen: String,
    #[arg(short, long, num_args = 1.., required = true)]
    backends: Vec<String>,
    #[arg(short, long, default_value = "round-robin")]
    algorithm: Algorithm,
    #[arg(long, default_value = "5")]
    health_check_interval: u64,
    #[arg(long, default_value = "30")]
    timeout: u64,
    #[arg(long, default_value = "2")]
    max_retries: usize,
}

#[derive(ValueEnum, Clone, Debug, PartialEq)]
enum Algorithm {
    RoundRobin,
    LeastConnections,
    Random,
    IpHash,
    WeightedRoundRobin,
}

struct Backend {
    url: String,
    weight: u32,
    active_connections: Arc<AtomicU64>,
    total_requests: Arc<AtomicU64>,
    total_errors: Arc<AtomicU64>,
    total_latency_ms: Arc<AtomicU64>,
    healthy: Arc<RwLock<bool>>,
}

impl Backend {
    fn new(url: String, weight: u32) -> Self {
        Self {
            url, weight,
            active_connections: Arc::new(AtomicU64::new(0)),
            total_requests: Arc::new(AtomicU64::new(0)),
            total_errors: Arc::new(AtomicU64::new(0)),
            total_latency_ms: Arc::new(AtomicU64::new(0)),
            healthy: Arc::new(RwLock::new(true)),
        }
    }
    fn is_healthy(&self) -> bool { *self.healthy.read() }
    fn set_healthy(&self, v: bool) { *self.healthy.write() = v; }
    fn stats(&self) -> BackendStats {
        let req = self.total_requests.load(Ordering::Relaxed);
        let err = self.total_errors.load(Ordering::Relaxed);
        let lat = self.total_latency_ms.load(Ordering::Relaxed);
        BackendStats {
            url: self.url.clone(), healthy: self.is_healthy(), weight: self.weight,
            active_connections: self.active_connections.load(Ordering::Relaxed),
            total_requests: req, total_errors: err,
            error_rate: if req > 0 { err as f64 / req as f64 } else { 0.0 },
            avg_latency_ms: if req > 0 { lat / req } else { 0 },
        }
    }
}

#[derive(Serialize)]
struct BackendStats {
    url: String, healthy: bool, weight: u32,
    active_connections: u64, total_requests: u64, total_errors: u64,
    error_rate: f64, avg_latency_ms: u64,
}

struct WeightedState { current_weights: Vec<i64> }

struct LoadBalancer {
    backends: Vec<Arc<Backend>>,
    algorithm: Algorithm,
    rr_index: AtomicUsize,
    client: Client<hyper::client::HttpConnector>,
    timeout: Duration,
    max_retries: usize,
    request_count: AtomicU64,
    weighted_state: RwLock<WeightedState>,
    ip_map: DashMap<String, usize>,
}

#[derive(Serialize)]
struct LbStats { total_requests: u64, algorithm: String, backends: Vec<BackendStats> }

impl LoadBalancer {
    fn new(backends: Vec<Arc<Backend>>, algorithm: Algorithm, timeout: Duration, max_retries: usize) -> Arc<Self> {
        let n = backends.len();
        Arc::new(Self {
            backends, algorithm,
            rr_index: AtomicUsize::new(0),
            client: Client::builder().pool_idle_timeout(Duration::from_secs(90)).build_http(),
            timeout, max_retries,
            request_count: AtomicU64::new(0),
            weighted_state: RwLock::new(WeightedState { current_weights: vec![0; n] }),
            ip_map: DashMap::new(),
        })
    }

    fn healthy_backends(&self) -> Vec<(usize, &Arc<Backend>)> {
        self.backends.iter().enumerate().filter(|(_, b)| b.is_healthy()).collect()
    }

    fn select_backend(&self, client_ip: &str) -> Option<Arc<Backend>> {
        let healthy = self.healthy_backends();
        if healthy.is_empty() { return None; }
        let (idx, _) = match self.algorithm {
            Algorithm::RoundRobin => {
                let pos = self.rr_index.fetch_add(1, Ordering::Relaxed) % healthy.len();
                healthy[pos]
            }
            Algorithm::LeastConnections => {
                *healthy.iter().min_by_key(|(_, b)| b.active_connections.load(Ordering::Relaxed)).unwrap()
            }
            Algorithm::Random => {
                let pos = rand::thread_rng().gen_range(0..healthy.len());
                healthy[pos]
            }
            Algorithm::IpHash => {
                if let Some(r) = self.ip_map.get(client_ip) {
                    let cached = *r;
                    if let Some(b) = self.backends.get(cached) {
                        if b.is_healthy() { return Some(b.clone()); }
                    }
                }
                let hash = {
                    let mut h: u64 = 14695981039346656037;
                    for byte in client_ip.bytes() { h ^= byte as u64; h = h.wrapping_mul(1099511628211); }
                    h as usize
                };
                let pos = hash % healthy.len();
                let sel = healthy[pos];
                self.ip_map.insert(client_ip.to_string(), sel.0);
                sel
            }
            Algorithm::WeightedRoundRobin => {
                let mut state = self.weighted_state.write();
                let total_w: i64 = healthy.iter().map(|(_, b)| b.weight as i64).sum();
                for (oi, b) in &healthy { state.current_weights[*oi] += b.weight as i64; }
                let (best_oi, _) = *healthy.iter().max_by_key(|(oi, _)| state.current_weights[*oi]).unwrap();
                state.current_weights[best_oi] -= total_w;
                (best_oi, &self.backends[best_oi])
            }
        };
        Some(self.backends[idx].clone())
    }

    async fn forward(&self, req: Request<Body>, client_ip: String) -> Result<Response<Body>, hyper::Error> {
        self.request_count.fetch_add(1, Ordering::Relaxed);
        let method = req.method().clone();
        let uri = req.uri().clone();
        let headers = req.headers().clone();
        let body_bytes = hyper::body::to_bytes(req.into_body()).await?;
        let mut last_resp = error_response(503, "No healthy backends");

        for attempt in 0..=self.max_retries {
            let Some(backend) = self.select_backend(&client_ip) else {
                return Ok(error_response(503, "No healthy backends available"));
            };
            backend.active_connections.fetch_add(1, Ordering::Relaxed);
            backend.total_requests.fetch_add(1, Ordering::Relaxed);
            let start = Instant::now();

            let target_url = format!("{}{}", backend.url.trim_end_matches('/'), uri.path_and_query().map(|pq| pq.as_str()).unwrap_or("/"));
            let Ok(target_uri) = target_url.parse::<Uri>() else {
                backend.active_connections.fetch_sub(1, Ordering::Relaxed);
                return Ok(error_response(500, "Invalid backend URI"));
            };

            let mut builder = Request::builder().method(method.clone()).uri(target_uri);
            {
                let h = builder.headers_mut().unwrap();
                for (k, v) in &headers {
                    if !matches!(k.as_str(), "host" | "connection" | "transfer-encoding") {
                        h.insert(k.clone(), v.clone());
                    }
                }
                h.insert("x-forwarded-for", client_ip.parse().unwrap_or_else(|_| "unknown".parse().unwrap()));
                h.insert("x-forwarded-by", "rust-lb/0.1".parse().unwrap());
            }
            let proxy_req = builder.body(Body::from(body_bytes.clone())).unwrap();
            let result = tokio::time::timeout(self.timeout, self.client.request(proxy_req)).await;
            let elapsed_ms = start.elapsed().as_millis() as u64;
            backend.total_latency_ms.fetch_add(elapsed_ms, Ordering::Relaxed);
            backend.active_connections.fetch_sub(1, Ordering::Relaxed);

            match result {
                Ok(Ok(resp)) => {
                    let status = resp.status();
                    if status.is_server_error() && attempt < self.max_retries {
                        backend.total_errors.fetch_add(1, Ordering::Relaxed);
                        warn!("Backend {} → {} (retry {}/{})", backend.url, status, attempt+1, self.max_retries);
                        last_resp = error_response(status.as_u16(), "Backend error");
                        continue;
                    }
                    info!("{} {} → {} {}ms [{}]", method, uri, status, elapsed_ms, backend.url);
                    return Ok(resp);
                }
                Ok(Err(e)) => {
                    backend.total_errors.fetch_add(1, Ordering::Relaxed);
                    error!("Backend {} error: {}", backend.url, e);
                    last_resp = error_response(502, "Bad Gateway");
                }
                Err(_) => {
                    backend.total_errors.fetch_add(1, Ordering::Relaxed);
                    warn!("Backend {} timeout after {}ms", backend.url, elapsed_ms);
                    last_resp = error_response(504, "Gateway Timeout");
                }
            }
        }
        Ok(last_resp)
    }

    fn stats(&self) -> LbStats {
        LbStats {
            total_requests: self.request_count.load(Ordering::Relaxed),
            algorithm: format!("{:?}", self.algorithm),
            backends: self.backends.iter().map(|b| b.stats()).collect(),
        }
    }
}

fn error_response(code: u16, msg: &'static str) -> Response<Body> {
    Response::builder().status(code).header("content-type", "application/json")
        .body(Body::from(format!(r#"{{"error":"{msg}","code":{code}}}"#))).unwrap()
}

async fn handle(lb: Arc<LoadBalancer>, req: Request<Body>, addr: SocketAddr) -> Result<Response<Body>, hyper::Error> {
    match req.uri().path() {
        "/__lb/stats" => {
            let json = serde_json::to_string_pretty(&lb.stats()).unwrap_or_default();
            Ok(Response::builder().status(200).header("content-type", "application/json").body(Body::from(json)).unwrap())
        }
        "/__lb/health" => {
            let h = lb.healthy_backends().len();
            let t = lb.backends.len();
            let s = if h > 0 { 200 } else { 503 };
            Ok(Response::builder().status(s).header("content-type","application/json").body(Body::from(format!(r#"{{"healthy":{h},"total":{t}}}"#))).unwrap())
        }
        _ => {
            let ip = req.headers().get("x-forwarded-for")
                .and_then(|v| v.to_str().ok()).map(|s| s.to_string())
                .unwrap_or_else(|| addr.ip().to_string());
            lb.forward(req, ip).await
        }
    }
}

async fn health_checker(backends: Vec<Arc<Backend>>, interval: Duration) {
    let client = Client::new();
    loop {
        for b in &backends {
            let url = format!("{}/health", b.url.trim_end_matches('/'));
            let result = tokio::time::timeout(Duration::from_secs(3), client.get(url.parse::<Uri>().unwrap_or_else(|_| b.url.parse().unwrap()))).await;
            let was = b.is_healthy();
            let now = matches!(result, Ok(Ok(r)) if r.status().is_success());
            b.set_healthy(now);
            if was && !now { warn!("⚠  Backend {} UNHEALTHY", b.url); }
            else if !was && now { info!("✅ Backend {} HEALTHY", b.url); }
        }
        tokio::time::sleep(interval).await;
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")))
        .init();
    let cli = Cli::parse();
    let backends: Vec<Arc<Backend>> = cli.backends.iter().enumerate()
        .map(|(i, url)| Arc::new(Backend::new(url.trim_end_matches('/').to_string(), (i + 1) as u32)))
        .collect();

    info!("🚀 Rust Load Balancer v0.1.0");
    info!("   Algorithm : {:?}", cli.algorithm);
    info!("   Listen    : {}", cli.listen);
    for b in &backends { info!("   Backend   : {} (weight={})", b.url, b.weight); }

    let lb = LoadBalancer::new(backends.clone(), cli.algorithm, Duration::from_secs(cli.timeout), cli.max_retries);

    if cli.health_check_interval > 0 {
        let bk = backends.clone();
        let iv = Duration::from_secs(cli.health_check_interval);
        tokio::spawn(async move { health_checker(bk, iv).await; });
        info!("   Health checks every {}s", cli.health_check_interval);
    }

    let addr: SocketAddr = cli.listen.parse().expect("Invalid listen address");
    let make_svc = make_service_fn(move |conn: &hyper::server::conn::AddrStream| {
        let lb = lb.clone();
        let ca = conn.remote_addr();
        async move { Ok::<_, hyper::Error>(service_fn(move |req| handle(lb.clone(), req, ca))) }
    });
    let server = Server::bind(&addr).serve(make_svc);
    info!("✅ Ready → http://{}  stats: http://{}/__lb/stats", addr, addr);
    if let Err(e) = server.await { error!("Server error: {}", e); }
}
