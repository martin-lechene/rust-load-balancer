use hyper::service::{make_service_fn, service_fn};
use hyper::{Body, Request, Response, Server};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

struct State {
    name: String,
    request_count: AtomicU64,
}

async fn handle(req: Request<Body>, state: Arc<State>) -> Result<Response<Body>, hyper::Error> {
    let count = state.request_count.fetch_add(1, Ordering::Relaxed) + 1;
    let path = req.uri().path().to_string();
    let method = req.method().to_string();

    if path == "/health" {
        return Ok(Response::builder()
            .status(200)
            .header("content-type", "application/json")
            .body(Body::from(format!(r#"{{"status":"ok","server":"{}","requests":{}}}"#, state.name, count)))
            .unwrap());
    }

    let body = format!(
        r#"{{"server":"{}","method":"{}","path":"{}","request_number":{},"forwarded_for":"{}","forwarded_by":"{}"}}"#,
        state.name, method, path, count,
        req.headers().get("x-forwarded-for").and_then(|v| v.to_str().ok()).unwrap_or("-"),
        req.headers().get("x-forwarded-by").and_then(|v| v.to_str().ok()).unwrap_or("-"),
    );

    Ok(Response::builder()
        .status(200)
        .header("content-type", "application/json")
        .header("x-served-by", state.name.clone())
        .body(Body::from(body))
        .unwrap())
}

#[tokio::main]
async fn main() {
    let port: u16 = std::env::args().nth(1).and_then(|p| p.parse().ok()).unwrap_or(3001);
    let name = format!("backend-{}", port);
    let state = Arc::new(State { name: name.clone(), request_count: AtomicU64::new(0) });
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    let make_svc = make_service_fn(move |_| {
        let s = state.clone();
        async move { Ok::<_, hyper::Error>(service_fn(move |req| handle(req, s.clone()))) }
    });

    eprintln!("Backend '{}' listening on http://{}", name, addr);
    Server::bind(&addr).serve(make_svc).await.unwrap();
}
