# Competitor load balancers (comparison)

Configs proxy **the same three** `backend_server` instances as `bench/bench-config.toml`:

| Front            | Listen address        | Upstream                          |
|------------------|-----------------------|-----------------------------------|
| This project     | `127.0.0.1:18080`     | `13001`–`13003` (via TOML)        |
| nginx            | `127.0.0.1:18081`     | round-robin upstream              |
| HAProxy          | `127.0.0.1:18082`     | `balance roundrobin`              |
| Caddy            | `127.0.0.1:18083`     | `reverse_proxy` round_robin       |

Health checks are **off** on the Rust LB for steady synthetic load; competitor configs avoid active checks where possible so behavior is comparable.

## nginx

Uses prefix directory `nginx-prefix/` (contains `nginx.conf` and `logs/`).

```bash
# Linux / macOS (example)
nginx -p "$(pwd)/bench/competitors/nginx-prefix/" -c nginx.conf
# stop: nginx -p "$(pwd)/bench/competitors/nginx-prefix/" -s quit
```

On Windows, pass the **absolute** path to `-p`. The automation script does this for you.

## HAProxy

```bash
haproxy -f bench/competitors/haproxy.cfg -db
```

`-db` runs in foreground (Linux). Stop with Ctrl+C or `SIGTERM`.

## Caddy

From repo root:

```bash
caddy run --config bench/competitors/Caddyfile --adapter caddyfile
```

Requires [Caddy](https://caddyserver.com/docs/install) v2.

## Automation

- **PowerShell:** `pwsh -File scripts/run-benchmark-compare.ps1` from repo root  
- **Bash:** `bash scripts/run-benchmark-compare.sh` from repo root  

Optional: `-N` / `-C` (PowerShell) or `BENCH_N` / `BENCH_C` (bash) to match your `bench_http.py` workload.

Install competitors via your OS package manager (e.g. Chocolatey, Homebrew, apt) or WSL on Windows.
