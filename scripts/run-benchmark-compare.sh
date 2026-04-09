#!/usr/bin/env bash
# Benchmark rust load_balancer vs nginx / HAProxy / Caddy on the same backends.
# Usage: bash scripts/run-benchmark-compare.sh
# Optional: BENCH_N=4000 BENCH_C=40 bash scripts/run-benchmark-compare.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
RELEASE="$ROOT/target/release"
PY="$ROOT/scripts/bench_http.py"
NGINX_PREFIX="$ROOT/bench/competitors/nginx-prefix"
HAPROXY_CFG="$ROOT/bench/competitors/haproxy.cfg"
CADDYFILE="$ROOT/bench/competitors/Caddyfile"
N="${BENCH_N:-2500}"
C="${BENCH_C:-40}"

stop_nginx_if_any() {
  if command -v nginx >/dev/null 2>&1; then
    nginx -p "$NGINX_PREFIX/" -s quit 2>/dev/null || true
    sleep 1
  fi
}

stop_proxies() {
  stop_nginx_if_any
  if [[ -n "${LB_PID:-}" ]] && kill -0 "$LB_PID" 2>/dev/null; then kill "$LB_PID" 2>/dev/null || true; fi
  if [[ -n "${HPID:-}" ]] && kill -0 "$HPID" 2>/dev/null; then kill "$HPID" 2>/dev/null || true; fi
  if [[ -n "${CPID:-}" ]] && kill -0 "$CPID" 2>/dev/null; then kill "$CPID" 2>/dev/null || true; fi
  LB_PID=; HPID=; CPID=
  sleep 1
}

bench() {
  local url="$1" label="$2"
  code="$(curl -s -o /dev/null -w '%{http_code}' "$url" || true)"
  echo "[$label] GET -> HTTP $code"
  python3 "$PY" -n "$N" -c "$C" -t 120 "$url"
}

LB_PID=; HPID=; CPID=
stop_proxies

cd "$ROOT"
cargo build --release -q

BACKEND_PIDS=()
for p in 13001 13002 13003; do
  "$RELEASE/backend_server" --port "$p" &
  BACKEND_PIDS+=($!)
done
sleep 2

cleanup() {
  stop_proxies
  for pid in "${BACKEND_PIDS[@]:-}"; do kill "$pid" 2>/dev/null || true; done
}
trap cleanup EXIT

echo "=== Same workload: n=$N c=$C (scripts/bench_http.py) ==="

# Rust round-robin
"$RELEASE/load_balancer" --config "$ROOT/bench/bench-config.toml" &
LB_PID=$!
sleep 3
bench "http://127.0.0.1:18080/" "rust load_balancer (round-robin)"
kill "$LB_PID" 2>/dev/null || true
wait "$LB_PID" 2>/dev/null || true
LB_PID=

if command -v nginx >/dev/null 2>&1; then
  nginx -p "$NGINX_PREFIX/" -c nginx.conf
  sleep 2
  bench "http://127.0.0.1:18081/" "nginx (upstream round-robin)"
  stop_nginx_if_any
else
  echo "[skip] nginx not in PATH"
fi

if command -v haproxy >/dev/null 2>&1; then
  haproxy -f "$HAPROXY_CFG" -db &
  HPID=$!
  sleep 2
  bench "http://127.0.0.1:18082/" "HAProxy (roundrobin)"
  kill "$HPID" 2>/dev/null || true
  wait "$HPID" 2>/dev/null || true
  HPID=
else
  echo "[skip] haproxy not in PATH"
fi

if command -v caddy >/dev/null 2>&1; then
  caddy run --config "$CADDYFILE" --adapter caddyfile &
  CPID=$!
  sleep 2
  bench "http://127.0.0.1:18083/" "Caddy (round_robin)"
  kill "$CPID" 2>/dev/null || true
  wait "$CPID" 2>/dev/null || true
  CPID=
else
  echo "[skip] caddy not in PATH"
fi

echo "Done."
