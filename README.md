# 🦀 Rust Load Balancer

Un load balancer HTTP haute performance écrit en Rust avec Tokio + Hyper.

## Compilation

```bash
cargo build --release
```

## Utilisation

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

# IP-Hash (affinité de session)
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 \
  --algorithm ip-hash

# Désactiver le health check
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --health-check-interval 0
```

## Serveur de test

```bash
# Démarre 3 faux backends sur les ports 3001, 3002, 3003
./target/release/backend_server 3001 &
./target/release/backend_server 3002 &
./target/release/backend_server 3003 &
```

## API d'administration

| Endpoint | Description |
|---|---|
| `GET /__lb/stats` | Statistiques JSON détaillées par backend |
| `GET /__lb/health` | Santé globale (`{"healthy":2,"total":3}`) |

## Options

| Option | Défaut | Description |
|---|---|---|
| `--listen` | `127.0.0.1:8080` | Adresse d'écoute |
| `--backends` | (requis) | URL des backends |
| `--algorithm` | `round-robin` | Algorithme d'équilibrage |
| `--health-check-interval` | `5` | Intervalle health check (s), 0=désactivé |
| `--timeout` | `30` | Timeout requête (s) |
| `--max-retries` | `2` | Tentatives max en cas d'erreur |

## Algorithmes

- **round-robin** — Distribution cyclique égale
- **least-connections** — Vers le backend le moins chargé
- **random** — Sélection aléatoire
- **ip-hash** — Affinité par IP client (consistent hashing FNV-1a)
- **weighted-round-robin** — Round-robin lissé Nginx avec poids

## Architecture

```
Client → Load Balancer (Tokio async)
              ├─ Health Checker (task tokio)
              ├─ Round-Robin / LC / Random / IP-Hash / WRR
              ├─ Connection Pool (hyper)
              ├─ Retry automatique
              └─ Stats atomiques (lock-free)
```
