# Rust Load Balancer

**Langues :** [English](README.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

Un load balancer HTTP écrit en Rust avec **Tokio** et **Hyper 1** (`http` 1.x). Version **1.0.0**.

## Prérequis

- [Rust](https://rustup.rs/) (toolchain stable, `rust-version` minimale indiquée dans `Cargo.toml`)

## Installation rapide (config d’abord, puis build)

Le dépôt fournit un modèle **`config.example.toml`**. Votre fichier **`config.toml`** est ignoré par Git (secrets / URLs locales).

### Une commande (Linux / macOS / Git Bash)

```bash
bash scripts/install.sh
```

Le script copie `config.example.toml` → `config.toml` s’il n’existe pas, puis lance `cargo build --release`.

### Windows (PowerShell)

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
.\scripts\install.ps1
```

### Installation dans le PATH (`cargo install`)

Après avoir édité `config.toml` à la racine du clone :

```bash
cargo install --path . --locked
load_balancer --config /chemin/vers/config.toml
```

### Lancer sans installer (CLI pure)

```bash
cargo run --release -- --backends http://127.0.0.1:3001 http://127.0.0.1:3002
```

## Fichier de configuration TOML

1. Copier le modèle : `cp config.example.toml config.toml` (ou via `scripts/install.sh`).
2. Éditer `listen`, `backends`, `algorithm`, etc.
3. Démarrer : `cargo run --release -- --config config.toml`

Avec **`--config`**, les réglages viennent du fichier ; seuls **`--backends`** (liste non vide) et **`--listen`** (si différent de `127.0.0.1:8080`) remplacent le fichier. Les autres clés restent celles du TOML (évite les ambiguïtés avec les valeurs par défaut de clap).

Référence des clés : voir `config.example.toml`.

## Compilation manuelle

```bash
cargo build --release
```

Qualité : `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.

## Utilisation (ligne de commande)

```bash
# Round-robin (défaut)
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

# Weighted round-robin (poids auto 1, 2, 3…)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 http://s3:3000 \
  --algorithm weighted-round-robin

# IP hash (affinité de session, cache LRU borné)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 \
  --algorithm ip-hash \
  --ip-hash-cache 10000

# Protéger les endpoints d’admin
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --admin-token "$LB_ADMIN_TOKEN"

# Désactiver les health checks
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --health-check-interval 0
```

## Benchmark (outils classiques de charge HTTP)

### Résultats mesurés (exemple)

Ces chiffres ont été enregistrés le **2026-04-09** sous **Windows** avec **`cargo build --release`**, **Python 3.13**, trois instances `backend_server` (`127.0.0.1:13001–13003`), load balancer sur **`127.0.0.1:18080`** et fichiers sous `bench/` (health checks **désactivés**). Générateur : **`scripts/bench_http.py`** (`urllib` stdlib, multithread ; mesure bout en bout via le proxy).

| Algorithme | Requêtes | Concurrence | Durée (s) | RPS | Succès % | p50 (ms) | p95 (ms) |
|------------|----------|-------------|-----------|-----|----------|----------|----------|
| round-robin | 4000 | 40 | 3.88 | 1032 | 99.0 | 26.2 | 53.7 |
| round-robin | 4000 | 80 | 3.62 | 1106 | 98.8 | 27.5 | 53.5 |
| least-connections | 2500 | 40 | 2.10 | 1191 | 100 | 23.3 | 44.9 |
| random | 2500 | 40 | 4.30 | 582 | 100 | 29.9 | 63.1 |

**Remarques :** le RPS absolu dépend du CPU, du planificateur et du loopback ; le proxy **bufferise** les corps de réponse. Un faible taux d’erreur à forte concurrence avec le client Python est normal (limites de réutilisation des connexions). Relancez sur votre machine avant de comparer à d’autres stacks.

**Rejouer (PowerShell, racine du dépôt) :**

```powershell
pwsh -File scripts/run-benchmark.ps1
```

**Rejouer manuellement** — trois backends et le LB (ports comme `bench/bench-config.toml`) :

```bash
./target/release/backend_server --port 13001 &
./target/release/backend_server --port 13002 &
./target/release/backend_server --port 13003 &
./target/release/load_balancer --config bench/bench-config.toml
```

Puis :

```bash
python scripts/bench_http.py -n 4000 -c 40 http://127.0.0.1:18080/
```

### Comparer avec d’autres load balancers (mêmes backends)

Pour mesurer **ce projet** face à **nginx**, **HAProxy** et **Caddy** sur les **mêmes trois** ports `backend_server` (`127.0.0.1:13001–13003`), utilisez les configs sous [`bench/competitors/`](bench/competitors/README.md) :

| Front | Écoute | Rôle |
|-------|--------|------|
| `load_balancer` (round-robin) | `127.0.0.1:18080` | `bench/bench-config.toml` |
| nginx | `127.0.0.1:18081` | Upstream round-robin |
| HAProxy | `127.0.0.1:18082` | `balance roundrobin`, sans checks |
| Caddy | `127.0.0.1:18083` | `reverse_proxy` `round_robin` |

**Script automatique** (build release, démarre les backends, lance `scripts/bench_http.py` sur chaque front ; outils absents du `PATH` ignorés avec un message) :

```powershell
pwsh -File scripts/run-benchmark-compare.ps1
pwsh -File scripts/run-benchmark-compare.ps1 -N 4000 -C 40
```

```bash
bash scripts/run-benchmark-compare.sh
BENCH_N=4000 BENCH_C=40 bash scripts/run-benchmark-compare.sh
```

**Équité :** même client Python, mêmes `-n`/`-c`, mêmes backends ; seul le proxy frontal change. Renseignez vos propres chiffres — le débit varie selon l’OS, les options de build et la pile (ici HTTP en loopback).

| Front (exemple) | n | c | RPS | p50 (ms) | p95 (ms) |
|-----------------|---|---|-----|----------|----------|
| rust (round-robin) | 2500 | 40 | *lancer le script compare* | … | … |
| nginx | 2500 | 40 | … | … | … |
| HAProxy | 2500 | 40 | … | … | … |
| Caddy | 2500 | 40 | … | … | … |

### wrk (débit, latence agrégée)

```bash
wrk -t4 -c100 -d30s --latency http://127.0.0.1:8080/
```

### hey (Go, installation rapide)

```bash
hey -n 50000 -c 50 -m GET http://127.0.0.1:8080/
```

### Apache Bench (`ab`)

```bash
ab -n 20000 -c 100 http://127.0.0.1:8080/
```

### curl (smoke / charge légère)

```bash
for i in $(seq 1 200); do curl -s -o /dev/null http://127.0.0.1:8080/ & done; wait
```

Pendant ou après la charge, inspectez la distribution : `curl -s http://127.0.0.1:8080/__lb/stats | jq .` (ou sans `jq`).

Les résultats dépendent du matériel, des cœurs, du loopback et du buffering ; comparez surtout les **algorithmes** sur la même machine pour des chiffres relatifs utiles.

## Serveur de test

Le binaire `backend_server` expose `GET /health` (JSON) pour les probes du load balancer.

```bash
./target/release/backend_server --port 3001
./target/release/backend_server --port 3002 --bind 127.0.0.1
```

## API d’administration

| Endpoint | Description |
|----------|-------------|
| `GET /__lb/stats` | Statistiques JSON détaillées par backend |
| `GET /__lb/health` | Santé globale (`{"healthy":2,"total":3}`) |

Si `--admin-token` est défini, chaque requête vers `/__lb/*` doit inclure soit  
`Authorization: Bearer <token>`, soit `X-Admin-Token: <token>`. Sans token en production, ces URLs sont publiques : isolez le réseau ou activez le token.

## Options CLI

| Option | Défaut | Description |
|--------|--------|-------------|
| `--config` | (aucun) | Fichier TOML (voir `config.example.toml`) |
| `--listen` | `127.0.0.1:8080` | Adresse d’écoute |
| `--backends` | (requis*) | URL des backends (* sauf si `--config`) |
| `--algorithm` | `round-robin` | Algorithme d’équilibrage |
| `--health-check-interval` | `5` | Intervalle health check (s), `0` = désactivé |
| `--timeout` | `30` | Timeout requête (s) |
| `--max-retries` | `2` | Tentatives max en cas d’erreur |
| `--ip-hash-cache` | `10000` | Taille max du cache LRU IP-hash |
| `--admin-token` | (aucun) | Secret pour `/__lb/*` |

## Algorithmes

- **round-robin** — Distribution cyclique égale
- **least-connections** — Backend avec le moins de connexions actives
- **random** — Backend sain au hasard
- **ip-hash** — Affinité par IP client (FNV-1a), cache LRU
- **weighted-round-robin** — Style Nginx, poids réinitialisés si backend indisponible

## Architecture

```
Client → Load Balancer (Tokio, HTTP/1.1 par connexion)
              ├─ Health checker (GET {backend}/health)
              ├─ Sélection RR / LC / Random / IP-hash / WRR
              ├─ Client HTTP upstream (hyper-util legacy, pool)
              ├─ Retry sur 5xx / erreur / timeout
              ├─ Corps requête/réponse bufferisés (Full<Bytes>)
              └─ Compteurs atomiques + LRU pour IP-hash
```

Le probe santé appelle **`{backend_url}/health`** (même schéma/hôte/port que l’URL configurée).

## Contribuer

- **[CONTRIBUTING.md](CONTRIBUTING.md)** (EN) — branches (GitHub Flow), vérifications locales, CI/CD, releases  
- **[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)** — code de conduite  
- **[SECURITY.md](SECURITY.md)** — signalement confidentiel des vulnérabilités  

Les PR doivent passer la **CI** (`fmt`, `clippy`, `test`, build release sur Ubuntu et Windows). Les tags `v*.*.*` déclenchent une **GitHub Release** avec binaires précompilés.

## Versioning

Les releases suivent des tags **`vMAJOR.MINOR.PATCH`** (ex. `v1.0.0`). Pour exporter des patches Git (un fichier `.patch` par commit, applicables avec `git am`) :

```bash
mkdir -p patches
git format-patch 37a1c74..v1.0.0 -o patches/
```

Le dossier `patches/` est ignoré par Git (voir `.gitignore`) pour éviter de versionner des exports régénérables.
