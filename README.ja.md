# Rust Load Balancer

**言語：** [English](README.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

**Tokio** と **Hyper 1**（`http` 1.x）で書かれた HTTP ロードバランサーです。バージョン **1.0.0**。

## 前提条件

- [Rust](https://rustup.rs/)（stable ツールチェーン。最低 `rust-version` は `Cargo.toml` に記載）

## クイックインストール（先に設定、次にビルド）

リポジトリには **`config.example.toml`** テンプレートがあります。手元の **`config.toml`** は Git で無視されます（秘密情報・ローカル URL 用）。

### 1 コマンド（Linux / macOS / Git Bash）

```bash
bash scripts/install.sh
```

存在しなければ `config.example.toml` → `config.toml` をコピーし、`cargo build --release` を実行します。

### Windows（PowerShell）

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
.\scripts\install.ps1
```

### PATH にインストール（`cargo install`）

リポジトリルートで `config.toml` を編集したあと：

```bash
cargo install --path . --locked
load_balancer --config /path/to/config.toml
```

### インストールせず実行（CLI のみ）

```bash
cargo run --release -- --backends http://127.0.0.1:3001 http://127.0.0.1:3002
```

## TOML 設定ファイル

1. テンプレートをコピー：`cp config.example.toml config.toml`（または `scripts/install.sh`）。
2. `listen`、`backends`、`algorithm` などを編集。
3. 起動：`cargo run --release -- --config config.toml`

**`--config`** 指定時はファイルの設定が使われます。上書きできるのは **`--backends`**（空でないリスト）と、デフォルト以外の **`--listen`**（デフォルト `127.0.0.1:8080` 以外）のみです。その他のキーは TOML のままです（clap の既定値との曖昧さを避けるため）。

キー一覧は `config.example.toml` を参照してください。

## 手動ビルド

```bash
cargo build --release
```

品質チェック：`cargo fmt`、`cargo clippy --all-targets -- -D warnings`、`cargo test`。

## コマンドライン例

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

# 重み付きラウンドロビン（重み 1, 2, 3…）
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

# 管理 API の保護
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --admin-token "$LB_ADMIN_TOKEN"

# ヘルスチェック無効
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --health-check-interval 0
```

## ベンチマーク（代表的な HTTP 負荷ツール）

**3 台**のテストバックエンドとロードバランサーを起動（例：`config.toml` で `127.0.0.1:3001–3003`）：

```bash
./target/release/backend_server --port 3001 &
./target/release/backend_server --port 3002 &
./target/release/backend_server --port 3003 &
./target/release/load_balancer --config config.toml
```

フロントへ負荷（**ポートは環境に合わせて変更**）：

### wrk

```bash
wrk -t4 -c100 -d30s --latency http://127.0.0.1:8080/
```

### hey

```bash
hey -n 50000 -c 50 -m GET http://127.0.0.1:8080/
```

### Apache Bench（`ab`）

```bash
ab -n 20000 -c 100 http://127.0.0.1:8080/
```

### curl

```bash
for i in $(seq 1 200); do curl -s -o /dev/null http://127.0.0.1:8080/ & done; wait
```

配分確認：`curl -s http://127.0.0.1:8080/__lb/stats | jq .`

プロキシはレスポンス本文を **バッファ** します。同じマシン上では主に **アルゴリズム間** の比較が有効です。

## テスト用バックエンド

`backend_server` は `GET /health`（JSON）でプローブに応答します。

```bash
./target/release/backend_server --port 3001
./target/release/backend_server 3002 --bind 127.0.0.1
```

## 管理 API

| エンドポイント | 説明 |
|----------------|------|
| `GET /__lb/stats` | バックエンド別 JSON 統計 |
| `GET /__lb/health` | 全体の健全性（`{"healthy":2,"total":3}`） |

`--admin-token` 指定時は `/__lb/*` に  
`Authorization: Bearer <token>` または `X-Admin-Token: <token>` が必要です。

## CLI オプション

| オプション | 既定 | 説明 |
|------------|------|------|
| `--config` | なし | TOML ファイル |
| `--listen` | `127.0.0.1:8080` | 待ち受けアドレス |
| `--backends` | 必須* | アップストリーム URL（* `--config` 時はファイルから可） |
| `--algorithm` | `round-robin` | 分散アルゴリズム |
| `--health-check-interval` | `5` | ヘルス間隔（秒）、`0` で無効 |
| `--timeout` | `30` | タイムアウト（秒） |
| `--max-retries` | `2` | 最大リトライ |
| `--ip-hash-cache` | `10000` | IP ハッシュ LRU 上限 |
| `--admin-token` | なし | `/__lb/*` 用シークレット |

## アルゴリズム

- **round-robin** — 均等な順番送り
- **least-connections** — アクティブ接続が最も少ないバックエンド
- **random** — ランダム
- **ip-hash** — クライアント IP 親和（FNV-1a）、LRU
- **weighted-round-robin** — Nginx 風の重み付き RR、不健康ノードで重みリセット

## アーキテクチャ

```
Client → Load Balancer（Tokio、接続ごとに HTTP/1.1）
              ├─ ヘルスチェック（GET {backend}/health）
              ├─ 選択：RR / LC / Random / IP-hash / WRR
              ├─ アップストリーム HTTP クライアント（hyper-util legacy、プール）
              ├─ 5xx / エラー / タイムアウト時のリトライ
              ├─ リクエスト/レスポンス本文のバッファ（Full<Bytes>）
              └─ アトミックカウンタ + IP-hash 用 LRU
```

ヘルスプローブは **`{backend_url}/health`**（設定 URL と同じスキーム/ホスト/ポート）。

## バージョニング

リリースは **`vMAJOR.MINOR.PATCH`** タグ（例：`v1.0.0`）。Git パッチをエクスポート（コミットごとに `.patch`、`git am` で適用可）：

```bash
mkdir -p patches
git format-patch 37a1c74..v1.0.0 -o patches/
```

`patches/` は `.gitignore` で無視されます。
