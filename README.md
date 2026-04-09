# Rust Load Balancer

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
# Round-Robin (défaut)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://10.0.0.1:3000 http://10.0.0.2:3000 http://10.0.0.3:3000 \
  --algorithm round-robin

# Least-Connections
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://10.0.0.1:3000 http://10.0.0.2:3000 \
  --algorithm least-connections \
  --timeout 10 \
  --max-retries 3

# Weighted Round-Robin (poids auto 1, 2, 3…)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 http://s3:3000 \
  --algorithm weighted-round-robin

# IP-Hash (affinité de session, cache LRU borné)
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

# Désactiver le health check
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --health-check-interval 0
```

## Benchmark (outils classiques de charge HTTP)

Préparer **3 backends** de test et le load balancer (ex. `config.toml` pointant vers `127.0.0.1:3001–3003`), puis dans d’autres terminaux :

```bash
./target/release/backend_server --port 3001 &
./target/release/backend_server --port 3002 &
./target/release/backend_server --port 3003 &
./target/release/load_balancer --config config.toml
```

Charge sur le front (**remplacer le port si besoin**) :

### wrk (throughput, latences agrégées)

```bash
wrk -t4 -c100 -d30s --latency http://127.0.0.1:8080/
```

### hey (Go, rapide à installer)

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

Pendant ou après la charge, contrôler la répartition : `curl -s http://127.0.0.1:8080/__lb/stats | jq .` (ou sans `jq`).

Les chiffres dépendent de la machine, du nombre de cœurs, du réseau loopback et du fait que le proxy **bufferise** les corps de réponse ; comparez surtout **les algorithmes** entre eux sur la même machine.

## Serveur de test

Le binaire `backend_server` expose `GET /health` (JSON) pour les probes du load balancer.

```bash
./target/release/backend_server --port 3001
./target/release/backend_server 3002 --bind 127.0.0.1
```

## API d’administration

| Endpoint | Description |
|----------|-------------|
| `GET /__lb/stats` | Statistiques JSON détaillées par backend |
| `GET /__lb/health` | Santé globale (`{"healthy":2,"total":3}`) |

Si `--admin-token` est défini, chaque requête vers `/__lb/*` doit inclure soit  
`Authorization: Bearer <token>`, soit `X-Admin-Token: <token>`. Sans token en production, ces URLs sont publiques : à isoler réseau ou à protéger.

## Options CLI

| Option | Défaut | Description |
|--------|--------|-------------|
| `--config` | (aucun) | Fichier TOML (voir `config.example.toml`) |
| `--listen` | `127.0.0.1:8080` | Adresse d’écoute |
| `--backends` | (requis*) | URL des backends (* sauf si `--config`) |
| `--algorithm` | `round-robin` | Algorithme d’équilibrage |
| `--health-check-interval` | `5` | Intervalle health check (s), 0=désactivé |
| `--timeout` | `30` | Timeout requête (s) |
| `--max-retries` | `2` | Tentatives max en cas d’erreur |
| `--ip-hash-cache` | `10000` | Taille max du cache LRU IP-hash |
| `--admin-token` | (aucun) | Secret pour `/__lb/*` |

## Algorithmes

- **round-robin** — Distribution cyclique égale
- **least-connections** — Vers le backend le moins chargé
- **random** — Sélection aléatoire
- **ip-hash** — Affinité par IP client (FNV-1a), cache LRU
- **weighted-round-robin** — Round-robin pondéré (style Nginx), réinitialisation des poids pour les backends indisponibles

## Architecture

```
Client → Load Balancer (Tokio, HTTP/1.1 par connexion)
              ├─ Health checker (GET {backend}/health)
              ├─ Sélection RR / LC / Random / IP-hash / WRR
              ├─ Client HTTP upstream (hyper-util legacy, pool)
              ├─ Retry sur 5xx / erreur / timeout
              ├─ Corps requête/réponse proxy bufferisés (Full<Bytes>)
              └─ Compteurs atomiques + LRU pour IP-hash
```

Le probe santé appelle **`{backend_url}/health`** (même schéma/hôte/port que l’URL configurée).

## Versioning

Les releases suivent des tags **`vMAJOR.MINOR.PATCH`** (ex. `v1.0.0`). Pour exporter des patches Git (un fichier `.patch` par commit, relisables avec `git am`) :

```bash
mkdir -p patches
git format-patch 37a1c74..v1.0.0 -o patches/
```

Le dossier `patches/` est ignoré par Git (voir `.gitignore`) pour éviter de versionner des exports régénérables.
