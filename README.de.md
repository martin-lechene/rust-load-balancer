# Rust Load Balancer

**Sprachen:** [English](README.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

Ein HTTP-Load-Balancer in Rust mit **Tokio** und **Hyper 1** (`http` 1.x). Version **1.0.0**.

## Voraussetzungen

- [Rust](https://rustup.rs/) (stabile Toolchain; minimale `rust-version` steht in `Cargo.toml`)

## Schnelle Installation (zuerst konfigurieren, dann bauen)

Im Repository liegt eine Vorlage **`config.example.toml`**. Ihre **`config.toml`** ist per Git ignoriert (Geheimnisse / lokale URLs).

### Ein Befehl (Linux / macOS / Git Bash)

```bash
bash scripts/install.sh
```

Das Skript kopiert `config.example.toml` → `config.toml`, falls nicht vorhanden, und führt `cargo build --release` aus.

### Windows (PowerShell)

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
.\scripts\install.ps1
```

### Installation in den PATH (`cargo install`)

Nach dem Bearbeiten von `config.toml` im Repository-Root:

```bash
cargo install --path . --locked
load_balancer --config /pfad/zu/config.toml
```

### Ohne Installation (nur CLI)

```bash
cargo run --release -- --backends http://127.0.0.1:3001 http://127.0.0.1:3002
```

## TOML-Konfigurationsdatei

1. Vorlage kopieren: `cp config.example.toml config.toml` (oder `scripts/install.sh`).
2. `listen`, `backends`, `algorithm` usw. anpassen.
3. Start: `cargo run --release -- --config config.toml`

Mit **`--config`** kommen die Einstellungen aus der Datei; nur **`--backends`** (nicht leer) und **`--listen`** (wenn nicht der Standard `127.0.0.1:8080`) überschreiben die Datei. Alle anderen Werte bleiben aus der TOML.

Alle Schlüssel: siehe `config.example.toml`.

## Manueller Build

```bash
cargo build --release
```

Qualität: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.

## Kommandozeile

```bash
# Round-Robin (Standard)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://10.0.0.1:3000 http://10.0.0.2:3000 http://10.0.0.3:3000 \
  --algorithm round-robin

# Least Connections
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://10.0.0.1:3000 http://10.0.0.2:3000 \
  --algorithm least-connections \
  --timeout 10 \
  --max-retries 3

# Gewichteter Round-Robin (Gewichte 1, 2, 3…)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 http://s3:3000 \
  --algorithm weighted-round-robin

# IP-Hash (Session-Affinität, LRU-Cache)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 \
  --algorithm ip-hash \
  --ip-hash-cache 10000

# Admin-Endpunkte schützen
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --admin-token "$LB_ADMIN_TOKEN"

# Health-Checks deaktivieren
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --health-check-interval 0
```

## Benchmark (übliche HTTP-Lastwerkzeuge)

### Gemessene Ergebnisse (Beispiel)

Diese Werte wurden am **2026-04-09** unter **Windows** mit **`cargo build --release`**, **Python 3.13**, drei `backend_server`-Instanzen (`127.0.0.1:13001–13003`), Load Balancer auf **`127.0.0.1:18080`** und Konfigurationen unter `bench/` (Health-Checks **aus**) erfasst. Lastgenerator: **`scripts/bench_http.py`** (stdlib-`urllib`, mehrfädig; misst End-to-End über den Proxy).

| Algorithmus | Anfragen | Parallelität | Dauer (s) | RPS | Erfolg % | p50 (ms) | p95 (ms) |
|-------------|----------|--------------|-----------|-----|----------|----------|----------|
| round-robin | 4000 | 40 | 3.88 | 1032 | 99.0 | 26.2 | 53.7 |
| round-robin | 4000 | 80 | 3.62 | 1106 | 98.8 | 27.5 | 53.5 |
| least-connections | 2500 | 40 | 2.10 | 1191 | 100 | 23.3 | 44.9 |
| random | 2500 | 40 | 4.30 | 582 | 100 | 29.9 | 63.1 |

**Hinweise:** Absolutes RPS hängt von CPU, OS-Scheduler und Loopback ab; der Proxy **puffert** Antwortkörper. Eine geringe Fehlerrate bei hoher Parallelität mit dem Python-Client ist normal (Grenzen der Verbindungswiederverwendung). Messen Sie auf Ihrer Hardware neu, bevor Sie mit anderen Stacks vergleichen.

**Reproduzieren (PowerShell, Repo-Root):**

```powershell
pwsh -File scripts/run-benchmark.ps1
```

**Manuell** — drei Backends und Load Balancer (Ports wie `bench/bench-config.toml`):

```bash
./target/release/backend_server --port 13001 &
./target/release/backend_server --port 13002 &
./target/release/backend_server --port 13003 &
./target/release/load_balancer --config bench/bench-config.toml
```

Dann:

```bash
python scripts/bench_http.py -n 4000 -c 40 http://127.0.0.1:18080/
```

### Vergleich mit anderen Load-Balancern (gleiche Backends)

Um **dieses Projekt** gegen **nginx**, **HAProxy** und **Caddy** auf denselben drei `backend_server`-Ports (`127.0.0.1:13001–13003`) zu messen, Konfigurationen unter [`bench/competitors/`](bench/competitors/README.md) verwenden:

| Front | Listen | Rolle |
|-------|--------|-------|
| `load_balancer` (round-robin) | `127.0.0.1:18080` | aus `bench/bench-config.toml` |
| nginx | `127.0.0.1:18081` | Upstream Round-Robin |
| HAProxy | `127.0.0.1:18082` | `balance roundrobin`, ohne Checks |
| Caddy | `127.0.0.1:18083` | `reverse_proxy` `round_robin` |

**Automatisierter Durchlauf** (Release-Build, Backends starten, `scripts/bench_http.py` pro Front; fehlende Tools im `PATH` werden übersprungen):

```powershell
pwsh -File scripts/run-benchmark-compare.ps1
pwsh -File scripts/run-benchmark-compare.ps1 -N 4000 -C 40
```

```bash
bash scripts/run-benchmark-compare.sh
BENCH_N=4000 BENCH_C=40 bash scripts/run-benchmark-compare.sh
```

**Fairness:** gleicher Python-Client, gleiche `-n`/`-c`, gleiche Backends; nur der Front-Proxy wechseln. Eigene Zahlen eintragen — Durchsatz hängt von OS, Build-Flags und Stack ab (hier HTTP auf Loopback).

| Front (Beispielzeile) | n | c | RPS | p50 (ms) | p95 (ms) |
|------------------------|---|---|-----|----------|----------|
| rust (round-robin) | 2500 | 40 | *Compare-Skript ausführen* | … | … |
| nginx | 2500 | 40 | … | … | … |
| HAProxy | 2500 | 40 | … | … | … |
| Caddy | 2500 | 40 | … | … | … |

### wrk (Durchsatz, aggregierte Latenz)

```bash
wrk -t4 -c100 -d30s --latency http://127.0.0.1:8080/
```

### hey (Go, schnell installierbar)

```bash
hey -n 50000 -c 50 -m GET http://127.0.0.1:8080/
```

### Apache Bench (`ab`)

```bash
ab -n 20000 -c 100 http://127.0.0.1:8080/
```

### curl (Smoke / leichte Last)

```bash
for i in $(seq 1 200); do curl -s -o /dev/null http://127.0.0.1:8080/ & done; wait
```

Während oder danach die Verteilung prüfen: `curl -s http://127.0.0.1:8080/__lb/stats | jq .` (oder ohne `jq`).

Ergebnisse hängen von Hardware, Kernen, Loopback und Puffern ab; vergleichen Sie **Algorithmen** auf derselben Maschine für aussagekräftige relative Werte.

## Test-Backend

`backend_server` bietet `GET /health` (JSON) für Health-Probes.

```bash
./target/release/backend_server --port 3001
./target/release/backend_server --port 3002 --bind 127.0.0.1
```

## Admin-API

| Endpoint | Beschreibung |
|----------|--------------|
| `GET /__lb/stats` | JSON-Statistiken pro Backend |
| `GET /__lb/health` | Globale Gesundheit (`{"healthy":2,"total":3}`) |

Mit `--admin-token` müssen `/__lb/*`-Anfragen  
`Authorization: Bearer <token>` oder `X-Admin-Token: <token>` senden. Ohne Token sind diese URLs öffentlich: Netzwerk einschränken oder Token setzen.

## CLI-Optionen

| Option | Standard | Beschreibung |
|--------|----------|--------------|
| `--config` | (keine) | TOML-Datei (siehe `config.example.toml`) |
| `--listen` | `127.0.0.1:8080` | Listen-Adresse |
| `--backends` | (Pflicht*) | Upstream-URLs (* außer mit `--config`) |
| `--algorithm` | `round-robin` | Balancing-Algorithmus |
| `--health-check-interval` | `5` | Health-Intervall (s), `0` = aus |
| `--timeout` | `30` | Upstream-Timeout (s) |
| `--max-retries` | `2` | Max. Wiederholungen |
| `--ip-hash-cache` | `10000` | Max. LRU-Einträge IP-Hash |
| `--admin-token` | (keine) | Geheimnis für `/__lb/*` |

## Algorithmen

- **round-robin** — Gleichmäßige zyklische Verteilung
- **least-connections** — Backend mit den wenigsten aktiven Verbindungen
- **random** — Zufälliges gesundes Backend
- **ip-hash** — Client-IP-Affinität (FNV-1a), LRU-Cache
- **weighted-round-robin** — Nginx-ähnlich; Gewichte werden bei Ausfall zurückgesetzt

## Architektur

```
Client → Load Balancer (Tokio, HTTP/1.1 pro Verbindung)
              ├─ Health-Checker (GET {backend}/health)
              ├─ Auswahl: RR / LC / Random / IP-Hash / WRR
              ├─ Upstream-HTTP-Client (hyper-util legacy, Pool)
              ├─ Retry bei 5xx / Fehler / Timeout
              ├─ Gepufferte Request-/Response-Bodies (Full<Bytes>)
              └─ Atomare Zähler + LRU für IP-Hash
```

Health-Probe: **`{backend_url}/health`** (gleiches Schema/Host/Port wie die konfigurierte URL).

## Mitwirken

- **[CONTRIBUTING.md](CONTRIBUTING.md)** (EN) — Branching (GitHub Flow), lokale Checks, CI/CD, Releases  
- **[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)** — Verhaltenskodex  
- **[SECURITY.md](SECURITY.md)** — Sicherheitsmeldungen vertraulich  

PRs sollten die **CI** bestehen (`fmt`, `clippy`, `test`, Release-Build auf Ubuntu und Windows). Tags `v*.*.*` lösen eine **GitHub Release** mit vorgebauten Binärdateien aus.

## Versionierung

Releases nutzen Tags **`vMAJOR.MINOR.PATCH`** (z. B. `v1.0.0`). Git-Patches exportieren (eine `.patch` pro Commit, mit `git am` anwendbar):

```bash
mkdir -p patches
git format-patch 37a1c74..v1.0.0 -o patches/
```

Das Verzeichnis `patches/` ist in `.gitignore` eingetragen, damit regenerierbare Exporte nicht committed werden.
