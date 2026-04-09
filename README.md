# Rust Load Balancer

[![CI](https://github.com/martin-lechene/rust-load-balancer/actions/workflows/ci.yml/badge.svg)](https://github.com/martin-lechene/rust-load-balancer/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](./LICENSE)

**Languages:** [English](README.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

An HTTP load balancer written in Rust using **Tokio** and **Hyper 1** (`http` 1.x). Version **1.0.0**.

## Prerequisites

- [Rust](https://rustup.rs/) (stable toolchain; minimum `rust-version` is set in `Cargo.toml`)

## Quick install (configure first, then build)

The repo ships a **`config.example.toml`** template. Your **`config.toml`** is gitignored (secrets / local URLs).

### One command (Linux / macOS / Git Bash)

```bash
bash scripts/install.sh
```

The script copies `config.example.toml` → `config.toml` if missing, then runs `cargo build --release`.

### Windows (PowerShell)

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
.\scripts\install.ps1
```

### Install into PATH (`cargo install`)

After editing `config.toml` at the repo root:

```bash
cargo install --path . --locked
load_balancer --config /path/to/config.toml
```

### Run without installing (CLI only)

```bash
cargo run --release -- --backends http://127.0.0.1:3001 http://127.0.0.1:3002
```

## TOML configuration file

1. Copy the template: `cp config.example.toml config.toml` (or use `scripts/install.sh`).
2. Edit `listen`, `backends`, `algorithm`, etc.
3. Start: `cargo run --release -- --config config.toml`

With **`--config`**, settings come from the file; only **`--backends`** (non-empty list) and **`--listen`** (if not the default `127.0.0.1:8080`) override the file. Other keys stay from the TOML (avoids ambiguity with clap defaults).

See `config.example.toml` for all keys.

## Manual build

```bash
cargo build --release
```

Quality checks: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.

## Command-line usage

```bash
# Round-robin (default)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://10.0.0.1:3000 http://10.0.0.2:3000 http://10.0.0.3:3000 \
  --algorithm round-robin

# Least connections
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://10.0.0.1:3000 http://10.0.0.2:3000 \
  --algorithm least-connections \
  --timeout 10 \
  --max-retries 3

# Weighted round-robin (auto weights 1, 2, 3…)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 http://s3:3000 \
  --algorithm weighted-round-robin

# IP hash (session affinity, bounded LRU cache)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 \
  --algorithm ip-hash \
  --ip-hash-cache 10000

# Protect admin endpoints
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --admin-token "$LB_ADMIN_TOKEN"

# Disable health checks
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --health-check-interval 0
```

## Benchmark (common HTTP load tools)

### Measured results (sample run)

These numbers were recorded on **2026-04-09** on **Windows** with **`cargo build --release`**, **Python 3.13**, three `backend_server` instances (`127.0.0.1:13001–13003`), load balancer on **`127.0.0.1:18080`** using configs under `bench/` (health checks **off**). Load generator: **`scripts/bench_http.py`** (stdlib `urllib`, threaded; measures end-to-end through the proxy).

| Algorithm | Requests | Concurrency | Duration (s) | RPS | Success % | p50 (ms) | p95 (ms) |
|-----------|----------|-------------|--------------|-----|-----------|----------|----------|
| round-robin | 4000 | 40 | 3.88 | 1032 | 99.0 | 26.2 | 53.7 |
| round-robin | 4000 | 80 | 3.62 | 1106 | 98.8 | 27.5 | 53.5 |
| least-connections | 2500 | 40 | 2.10 | 1191 | 100 | 23.3 | 44.9 |
| random | 2500 | 40 | 4.30 | 582 | 100 | 29.9 | 63.1 |

**Notes:** Absolute RPS depends on CPU, OS scheduler, and loopback tuning; the proxy **buffers** response bodies. A small error rate at high concurrency with the Python client is normal (connection reuse limits). Re-run on your machine before comparing to other stacks.

**Reproduce (PowerShell, repo root):**

```powershell
pwsh -File scripts/run-benchmark.ps1
```

**Reproduce manually** — three backends and the load balancer (ports match `bench/bench-config.toml`):

```bash
./target/release/backend_server --port 13001 &
./target/release/backend_server --port 13002 &
./target/release/backend_server --port 13003 &
./target/release/load_balancer --config bench/bench-config.toml
```

Then:

```bash
python scripts/bench_http.py -n 4000 -c 40 http://127.0.0.1:18080/
```

### Comparing with other load balancers (same backends)

To benchmark **this project** against **nginx**, **HAProxy**, and **Caddy** on the **same three** `backend_server` ports (`127.0.0.1:13001–13003`), use the configs under [`bench/competitors/`](bench/competitors/README.md):

| Front | Listen | Role |
|-------|--------|------|
| `load_balancer` (round-robin) | `127.0.0.1:18080` | From `bench/bench-config.toml` |
| nginx | `127.0.0.1:18081` | Upstream round-robin |
| HAProxy | `127.0.0.1:18082` | `balance roundrobin`, no checks |
| Caddy | `127.0.0.1:18083` | `reverse_proxy` `round_robin` |

**Automated sweep** (builds release, starts backends, runs `scripts/bench_http.py` on each front; skips tools not on `PATH`):

```powershell
pwsh -File scripts/run-benchmark-compare.ps1
# optional: same workload as above
pwsh -File scripts/run-benchmark-compare.ps1 -N 4000 -C 40
```

```bash
bash scripts/run-benchmark-compare.sh
BENCH_N=4000 BENCH_C=40 bash scripts/run-benchmark-compare.sh
```

Fairness: same Python client, same `-n`/`-c`, same backends; only the listening proxy changes. Fill your own numbers — throughput varies by OS, build flags, and TLS (all HTTP here on loopback).

| Front (example row) | n | c | RPS | p50 (ms) | p95 (ms) |
|---------------------|---|---|-----|----------|----------|
| rust (round-robin) | 2500 | 40 | *run compare script* | … | … |
| nginx | 2500 | 40 | … | … | … |
| HAProxy | 2500 | 40 | … | … | … |
| Caddy | 2500 | 40 | … | … | … |

### wrk (throughput, aggregate latency)

```bash
wrk -t4 -c100 -d30s --latency http://127.0.0.1:8080/
```

### hey (Go, quick to install)

```bash
hey -n 50000 -c 50 -m GET http://127.0.0.1:8080/
```

### Apache Bench (`ab`)

```bash
ab -n 20000 -c 100 http://127.0.0.1:8080/
```

### curl (smoke / light load)

```bash
for i in $(seq 1 200); do curl -s -o /dev/null http://127.0.0.1:8080/ & done; wait
```

During or after the run, inspect distribution: `curl -s http://127.0.0.1:8080/__lb/stats | jq .` (or without `jq`).

Results still depend on hardware, CPU cores, loopback networking, and buffered bodies; compare **algorithms** on the same machine for meaningful relative numbers.

## Test backend

The `backend_server` binary exposes `GET /health` (JSON) for load-balancer probes.

```bash
./target/release/backend_server --port 3001
./target/release/backend_server --port 3002 --bind 127.0.0.1
```

## Admin API

| Endpoint | Description |
|----------|-------------|
| `GET /__lb/stats` | Per-backend JSON statistics |
| `GET /__lb/health` | Global health (`{"healthy":2,"total":3}`) |

If `--admin-token` is set, every `/__lb/*` request must send either  
`Authorization: Bearer <token>` or `X-Admin-Token: <token>`. Without a token in production, these URLs are public: restrict by network or enable the token.

## CLI options

| Option | Default | Description |
|--------|---------|-------------|
| `--config` | (none) | TOML file (see `config.example.toml`) |
| `--listen` | `127.0.0.1:8080` | Listen address |
| `--backends` | (required*) | Upstream base URLs (* unless `--config`) |
| `--algorithm` | `round-robin` | Balancing algorithm |
| `--health-check-interval` | `5` | Health probe interval (s), `0` = off |
| `--timeout` | `30` | Upstream request timeout (s) |
| `--max-retries` | `2` | Max retries on failure |
| `--ip-hash-cache` | `10000` | Max LRU entries for IP-hash |
| `--admin-token` | (none) | Secret for `/__lb/*` |

## Algorithms

- **round-robin** — Equal cyclic distribution
- **least-connections** — Pick the backend with fewest active connections
- **random** — Random healthy backend
- **ip-hash** — Client IP affinity (FNV-1a), LRU cache
- **weighted-round-robin** — Nginx-style smooth weighted RR; weights reset for unhealthy nodes

## Architecture

```
Client → Load Balancer (Tokio, HTTP/1.1 per connection)
              ├─ Health checker (GET {backend}/health)
              ├─ Selection: RR / LC / Random / IP-hash / WRR
              ├─ Upstream HTTP client (hyper-util legacy, pool)
              ├─ Retry on 5xx / error / timeout
              ├─ Buffered request/response bodies (Full<Bytes>)
              └─ Atomic counters + LRU for IP-hash
```

The health probe calls **`{backend_url}/health`** (same scheme/host/port as the configured URL).

## Contributing

- **[CONTRIBUTING.md](CONTRIBUTING.md)** — branching (GitHub Flow), local checks, CI/CD, releases  
- **[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)** — community expectations  
- **[SECURITY.md](SECURITY.md)** — report vulnerabilities privately (not via public issues)

Pull requests should pass **CI** (`fmt`, `clippy`, `test`, release build on Ubuntu and Windows). Tag pushes matching `v*.*.*` trigger a **GitHub Release** with prebuilt binaries.

## Versioning

Releases use tags **`vMAJOR.MINOR.PATCH`** (e.g. `v1.0.0`). To export Git patches (one `.patch` per commit, applicable with `git am`):

```bash
mkdir -p patches
git format-patch 37a1c74..v1.0.0 -o patches/
```

The `patches/` directory is gitignored (see `.gitignore`) so regeneratable exports are not committed.
