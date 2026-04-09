# Rust Load Balancer

**言語:** [English](README.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

**Tokio** と **Hyper 1**（`http` 1.x）で書かれた HTTP ロードバランサー。バージョン **1.0.0**。

## 前提条件

- [Rust](https://rustup.rs/)（stable ツールチェーン。最小 `rust-version` は `Cargo.toml` を参照）

## クイックインストール（先に設定、次にビルド）

リポジトリには **`config.example.toml`** テンプレートがあります。あなたの **`config.toml`** は Git で無視されます（秘密情報・ローカル URL）。

### 1 コマンド（Linux / macOS / Git Bash）

```bash
bash scripts/install.sh
```

`config.toml` が無ければ `config.example.toml` → `config.toml` をコピーし、`cargo build --release` を実行します。

### Windows（PowerShell）

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
.\scripts\install.ps1
```

### PATH にインストール（`cargo install`）

クローンのルートで `config.toml` を編集したあと：

```bash
cargo install --path . --locked
load_balancer --config /path/to/config.toml
```

### インストールせず実行（CLI のみ）

```bash
cargo run --release -- --backends http://127.0.0.1:3001 http://127.0.0.1:3002
```

## TOML 設定ファイル

1. テンプレートをコピー: `cp config.example.toml config.toml`（または `scripts/install.sh`）。
2. `listen`、`backends`、`algorithm` などを編集。
3. 起動: `cargo run --release -- --config config.toml`

**`--config`** 指定時はファイルの設定が使われます。上書きできるのは空でない **`--backends`** と、デフォルトでない **`--listen`**（`127.0.0.1:8080` 以外）だけです。その他のキーは TOML のままです（clap のデフォルトとの曖昧さを避けるため）。

キー一覧は `config.example.toml` を参照。

## 手動ビルド

```bash
cargo build --release
```

品質: `cargo fmt`、`cargo clippy --all-targets -- -D warnings`、`cargo test`。

## コマンドライン

```bash
# ラウンドロビン（既定）
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://10.0.0.1:3000 http://10.0.0.2:3000 http://10.0.0.3:3000 \
  --algorithm round-robin

# 最小接続数
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://10.0.0.1:3000 http://10.0.0.2:3000 \
  --algorithm least-connections \
  --timeout 10 \
  --max-retries 3

# 重み付きラウンドロビン（重みは自動で 1, 2, 3…）
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 http://s3:3000 \
  --algorithm weighted-round-robin

# IP ハッシュ（セッション親和、上限付き LRU）
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 \
  --algorithm ip-hash \
  --ip-hash-cache 10000

# 管理エンドポイントを保護
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --admin-token "$LB_ADMIN_TOKEN"

# ヘルスチェックを無効化
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --health-check-interval 0
```

## ベンチマーク（一般的な HTTP 負荷ツール）

### 計測結果（サンプル）

**2026-04-09**、**Windows**、**`cargo build --release`**、**Python 3.13**、3 つの `backend_server`（`127.0.0.1:13001–13003`）、ロードバランサー **`127.0.0.1:18080`**、`bench/` 配下の設定（ヘルスチェック**オフ**）で記録。負荷生成: **`scripts/bench_http.py`**（stdlib `urllib`、スレッド；プロキシ経由の E2E 計測）。

| アルゴリズム | リクエスト | 同時実行 | 時間 (s) | RPS | 成功率 % | p50 (ms) | p95 (ms) |
|--------------|------------|----------|----------|-----|----------|----------|----------|
| round-robin | 4000 | 40 | 3.88 | 1032 | 99.0 | 26.2 | 53.7 |
| round-robin | 4000 | 80 | 3.62 | 1106 | 98.8 | 27.5 | 53.5 |
| least-connections | 2500 | 40 | 2.10 | 1191 | 100 | 23.3 | 44.9 |
| random | 2500 | 40 | 4.30 | 582 | 100 | 29.9 | 63.1 |

**注:** 絶対 RPS は CPU、OS スケジューラ、ループバックに依存します。プロキシはレスポンス本文を**バッファ**します。Python クライアントで高同時時にわずかなエラー率は正常（接続再利用の制限）です。他スタックと比較する前に自機で再計測してください。

**再現（PowerShell、リポジトリルート）:**

```powershell
pwsh -File scripts/run-benchmark.ps1
```

**手動再現** — 3 バックエンドと LB（ポートは `bench/bench-config.toml` と一致）:

```bash
./target/release/backend_server --port 13001 &
./target/release/backend_server --port 13002 &
./target/release/backend_server --port 13003 &
./target/release/load_balancer --config bench/bench-config.toml
```

続けて:

```bash
python scripts/bench_http.py -n 4000 -c 40 http://127.0.0.1:18080/
```

### 他のロードバランサとの比較（同一バックエンド）

**同じ** 3 つの `backend_server` ポート（`127.0.0.1:13001–13003`）で **本プロジェクト** と **nginx**、**HAProxy**、**Caddy** を比べるには、[`bench/competitors/`](bench/competitors/README.md) の設定を使います。

| フロント | 待ち受け | 役割 |
|----------|----------|------|
| `load_balancer`（ラウンドロビン） | `127.0.0.1:18080` | `bench/bench-config.toml` |
| nginx | `127.0.0.1:18081` | upstream ラウンドロビン |
| HAProxy | `127.0.0.1:18082` | `balance roundrobin`、チェックなし |
| Caddy | `127.0.0.1:18083` | `reverse_proxy` `round_robin` |

**自動スイープ**（release ビルド、バックエンド起動、各フロントで `scripts/bench_http.py` を実行。`PATH` に無いツールはスキップしてメッセージ表示）:

```powershell
pwsh -File scripts/run-benchmark-compare.ps1
pwsh -File scripts/run-benchmark-compare.ps1 -N 4000 -C 40
```

```bash
bash scripts/run-benchmark-compare.sh
BENCH_N=4000 BENCH_C=40 bash scripts/run-benchmark-compare.sh
```

**公平性:** 同じ Python クライアント、同じ `-n`/`-c`、同じバックエンド。変えるのは手前のプロキシだけ。数値は各自で記入（スループットは OS・ビルド・スタック依存。ここではループバック HTTP）。

| フロント（例） | n | c | RPS | p50 (ms) | p95 (ms) |
|----------------|---|---|-----|----------|----------|
| rust（ラウンドロビン） | 2500 | 40 | *compare スクリプト実行* | … | … |
| nginx | 2500 | 40 | … | … | … |
| HAProxy | 2500 | 40 | … | … | … |
| Caddy | 2500 | 40 | … | … | … |

### wrk（スループット、集約レイテンシ）

```bash
wrk -t4 -c100 -d30s --latency http://127.0.0.1:8080/
```

### hey（Go、インストールが速い）

```bash
hey -n 50000 -c 50 -m GET http://127.0.0.1:8080/
```

### Apache Bench（`ab`）

```bash
ab -n 20000 -c 100 http://127.0.0.1:8080/
```

### curl（スモーク / 軽負荷）

```bash
for i in $(seq 1 200); do curl -s -o /dev/null http://127.0.0.1:8080/ & done; wait
```

実行中または後に分布を確認: `curl -s http://127.0.0.1:8080/__lb/stats | jq .`（`jq` なしでも可）。

結果はハードウェア、CPU コア、ループバック、バッファリングに依存します。**同一マシン**で**アルゴリズム**同士を比較するのが意味があります。

## テスト用バックエンド

`backend_server` はロードバランサー向けに `GET /health`（JSON）を提供します。

```bash
./target/release/backend_server --port 3001
./target/release/backend_server --port 3002 --bind 127.0.0.1
```

## 管理 API

| エンドポイント | 説明 |
|----------------|------|
| `GET /__lb/stats` | バックエンド別 JSON 統計 |
| `GET /__lb/health` | 全体の健全性（`{"healthy":2,"total":3}`） |

`--admin-token` がある場合、`/__lb/*` には  
`Authorization: Bearer <token>` または `X-Admin-Token: <token>` が必要です。本番でトークンなしだとこれらの URL は公開になります。ネットワークで制限するかトークンを有効にしてください。

## CLI オプション

| オプション | 既定 | 説明 |
|------------|------|------|
| `--config` | （なし） | TOML ファイル（`config.example.toml` 参照） |
| `--listen` | `127.0.0.1:8080` | 待ち受けアドレス |
| `--backends` | （必須*） | アップストリームのベース URL（* `--config` 使用時は除く） |
| `--algorithm` | `round-robin` | 分散アルゴリズム |
| `--health-check-interval` | `5` | ヘルス間隔（秒）、`0` でオフ |
| `--timeout` | `30` | アップストリームタイムアウト（秒） |
| `--max-retries` | `2` | 失敗時の最大再試行 |
| `--ip-hash-cache` | `10000` | IP ハッシュ LRU の最大エントリ |
| `--admin-token` | （なし） | `/__lb/*` 用シークレット |

## アルゴリズム

- **round-robin** — 均等なサイクル配分
- **least-connections** — アクティブ接続が最も少ないバックエンド
- **random** — ランダムな健全バックエンド
- **ip-hash** — クライアント IP 親和（FNV-1a）、LRU キャッシュ
- **weighted-round-robin** — Nginx 風スムーズ重み付き RR；不健全ノードは重みリセット

## アーキテクチャ

```
Client → Load Balancer (Tokio, HTTP/1.1 per connection)
              ├─ Health checker (GET {backend}/health)
              ├─ Selection: RR / LC / Random / IP-hash / WRR
              ├─ Upstream HTTP client (hyper-util legacy, pool)
              ├─ Retry on 5xx / error / timeout
              ├─ Buffered request/response bodies (Full<Bytes>)
              └─ Atomic counters + LRU for IP-hash
```

ヘルスプローブは **`{backend_url}/health`**（設定 URL と同じ scheme/ホスト/ポート）。

## コントリビューション

- **[CONTRIBUTING.md](CONTRIBUTING.md)**（英語）— ブランチ運用（GitHub Flow）、ローカル検証、CI/CD、リリース  
- **[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)** — 行動規範  
- **[SECURITY.md](SECURITY.md)** — 脆弱性は非公開で報告  

PR は **CI**（`fmt`、`clippy`、`test`、Ubuntu / Windows の release ビルド）を通す必要があります。タグ `v*.*.*` の push でプリビルド付き **GitHub Release** が作成されます。

## バージョニング

リリースは **`vMAJOR.MINOR.PATCH`** タグ（例: `v1.0.0`）。Git パッチをエクスポート（コミットごとに 1 つの `.patch`、`git am` で適用可）:

```bash
mkdir -p patches
git format-patch 37a1c74..v1.0.0 -o patches/
```

`patches/` は `.gitignore` 済みで、再生成可能なエクスポートをコミットしないためです。
