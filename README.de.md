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

Drei **Test-Backends** und den Load Balancer starten (z. B. `config.toml` mit `127.0.0.1:3001–3003`):

```bash
./target/release/backend_server --port 3001 &
./target/release/backend_server --port 3002 &
./target/release/backend_server --port 3003 &
./target/release/load_balancer --config config.toml
```

Last auf den Front-End-Port (**Port bei Bedarf anpassen**):

### wrk

```bash
wrk -t4 -c100 -d30s --latency http://127.0.0.1:8080/
```

### hey

```bash
hey -n 50000 -c 50 -m GET http://127.0.0.1:8080/
```

### Apache Bench (`ab`)

```bash
ab -n 20000 -c 100 http://127.0.0.1:8080/
```

### curl

```bash
for i in $(seq 1 200); do curl -s -o /dev/null http://127.0.0.1:8080/ & done; wait
```

Verteilung prüfen: `curl -s http://127.0.0.1:8080/__lb/stats | jq .`

Der Proxy **puffert** Antwortkörper; **Algorithmen** auf derselben Maschine vergleichen.

## Test-Backend

`backend_server` bietet `GET /health` (JSON) für Health-Probes.

```bash
./target/release/backend_server --port 3001
./target/release/backend_server 3002 --bind 127.0.0.1
```

## Admin-API

| Endpoint | Beschreibung |
|----------|----------------|
| `GET /__lb/stats` | JSON-Statistiken pro Backend |
| `GET /__lb/health` | Globale Gesundheit (`{"healthy":2,"total":3}`) |

Mit `--admin-token`: `Authorization: Bearer <token>` oder `X-Admin-Token: <token>`.

## CLI-Optionen

| Option | Standard | Beschreibung |
|--------|----------|--------------|
| `--config` | (keine) | TOML-Datei |
| `--listen` | `127.0.0.1:8080` | Listen-Adresse |
| `--backends` | (Pflicht*) | Upstream-URLs (* außer mit `--config`) |
| `--algorithm` | `round-robin` | Algorithmus |
| `--health-check-interval` | `5` | Intervall (s), `0` = aus |
| `--timeout` | `30` | Timeout (s) |
| `--max-retries` | `2` | Max. Wiederholungen |
| `--ip-hash-cache` | `10000` | LRU-Größe IP-Hash |
| `--admin-token` | (keine) | Geheimnis für `/__lb/*` |

## Algorithmen

- **round-robin** — Gleichmäßige Verteilung
- **least-connections** — Wenigste aktive Verbindungen
- **random** — Zufällig
- **ip-hash** — Client-IP-Affinität (FNV-1a), LRU
- **weighted-round-robin** — Nginx-ähnlich, Gewichte bei Ausfall zurücksetzen

## Architektur

```
Client → Load Balancer (Tokio, HTTP/1.1 pro Verbindung)
              ├─ Health-Checker (GET {backend}/health)
              ├─ Auswahl: RR / LC / Random / IP-Hash / WRR
              ├─ Upstream-HTTP-Client (hyper-util, Pool)
              ├─ Retry bei 5xx / Fehler / Timeout
              ├─ Gepufferte Bodies (Full<Bytes>)
              └─ Atomare Zähler + LRU für IP-Hash
```

Health-Probe: **`{backend_url}/health`**.

## Versionierung

Tags **`vMAJOR.MINOR.PATCH`**. Git-Patches exportieren:

```bash
mkdir -p patches
git format-patch 37a1c74..v1.0.0 -o patches/
```

Verzeichnis `patches/` ist in `.gitignore`.
