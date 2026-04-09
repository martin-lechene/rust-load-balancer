use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use clap::Parser;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;

#[derive(Parser, Debug)]
#[command(about = "Test HTTP backend for the load balancer", version = env!("CARGO_PKG_VERSION"))]
struct Cli {
    /// TCP port to listen on
    #[arg(short, long, default_value_t = 3001)]
    port: u16,

    /// Bind address
    #[arg(long, default_value = "127.0.0.1")]
    bind: String,
}

struct State {
    name: String,
    request_count: AtomicU64,
}

async fn handle(
    req: http::Request<Incoming>,
    state: Arc<State>,
) -> Result<http::Response<Full<Bytes>>, Infallible> {
    let count = state.request_count.fetch_add(1, Ordering::Relaxed) + 1;
    let path = req.uri().path().to_string();
    let method = req.method().to_string();
    let (parts, body) = req.into_parts();
    if let Ok(c) = body.collect().await {
        drop(c.to_bytes());
    }

    if path == "/health" {
        let json = format!(
            r#"{{"status":"ok","server":"{}","requests":{}}}"#,
            state.name, count
        );
        return Ok(http::Response::builder()
            .status(200)
            .header(http::header::CONTENT_TYPE, "application/json")
            .body(Full::new(Bytes::from(json)))
            .unwrap());
    }

    let body = format!(
        r#"{{"server":"{}","method":"{}","path":"{}","request_number":{},"forwarded_for":"{}","forwarded_by":"{}"}}"#,
        state.name,
        method,
        path,
        count,
        parts
            .headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-"),
        parts
            .headers
            .get("x-forwarded-by")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-"),
    );

    Ok(http::Response::builder()
        .status(200)
        .header(http::header::CONTENT_TYPE, "application/json")
        .header("x-served-by", state.name.clone())
        .body(Full::new(Bytes::from(body)))
        .unwrap())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let name = format!("backend-{}", cli.port);
    let state = Arc::new(State {
        name: name.clone(),
        request_count: AtomicU64::new(0),
    });
    let bind: std::net::IpAddr = cli.bind.parse()?;
    let addr = SocketAddr::from((bind, cli.port));
    let listener = TcpListener::bind(addr).await?;
    eprintln!("Backend '{name}' listening on http://{addr}");

    loop {
        let (stream, _) = listener.accept().await?;
        let state = Arc::clone(&state);
        tokio::spawn(async move {
            let io = TokioIo::new(stream);
            let svc = service_fn(move |req| {
                let state = Arc::clone(&state);
                async move { handle(req, state).await }
            });
            let _ = http1::Builder::new().serve_connection(io, svc).await;
        });
    }
}
