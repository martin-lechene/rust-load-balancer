# Rust Load Balancer

**语言：** [English](README.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

使用 **Tokio** 与 **Hyper 1**（`http` 1.x）编写的 HTTP 负载均衡器。版本 **1.0.0**。

## 前置要求

- [Rust](https://rustup.rs/)（稳定工具链；最低 `rust-version` 见 `Cargo.toml`）

## 快速安装（先配置，再构建）

仓库提供 **`config.example.toml`** 模板。你的 **`config.toml`** 已被 Git 忽略（密钥 / 本地 URL）。

### 一条命令（Linux / macOS / Git Bash）

```bash
bash scripts/install.sh
```

若不存在则复制 `config.example.toml` → `config.toml`，然后执行 `cargo build --release`。

### Windows（PowerShell）

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
.\scripts\install.ps1
```

### 安装到 PATH（`cargo install`）

在仓库根目录编辑好 `config.toml` 后：

```bash
cargo install --path . --locked
load_balancer --config /path/to/config.toml
```

### 不安装直接运行（纯 CLI）

```bash
cargo run --release -- --backends http://127.0.0.1:3001 http://127.0.0.1:3002
```

## TOML 配置文件

1. 复制模板：`cp config.example.toml config.toml`（或使用 `scripts/install.sh`）。
2. 编辑 `listen`、`backends`、`algorithm` 等。
3. 启动：`cargo run --release -- --config config.toml`

使用 **`--config`** 时，设置来自文件；只有 **`--backends`**（非空列表）和 **`--listen`**（若不是默认 `127.0.0.1:8080`）会覆盖文件。其余键仍来自 TOML（避免与 clap 默认值混淆）。

完整键说明见 `config.example.toml`。

## 手动构建

```bash
cargo build --release
```

质量检查：`cargo fmt`、`cargo clippy --all-targets -- -D warnings`、`cargo test`。

## 命令行用法

```bash
# 轮询（默认）
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://10.0.0.1:3000 http://10.0.0.2:3000 http://10.0.0.3:3000 \
  --algorithm round-robin

# 最少连接
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://10.0.0.1:3000 http://10.0.0.2:3000 \
  --algorithm least-connections \
  --timeout 10 \
  --max-retries 3

# 加权轮询（权重自动 1、2、3…）
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 http://s3:3000 \
  --algorithm weighted-round-robin

# IP 哈希（会话亲和，有界 LRU）
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 \
  --algorithm ip-hash \
  --ip-hash-cache 10000

# 保护管理端点
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --admin-token "$LB_ADMIN_TOKEN"

# 关闭健康检查
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 \
  --health-check-interval 0
```

## 基准测试（常用 HTTP 压测工具）

启动 **三个** 测试后端与负载均衡器（例如 `config.toml` 指向 `127.0.0.1:3001–3003`）：

```bash
./target/release/backend_server --port 3001 &
./target/release/backend_server --port 3002 &
./target/release/backend_server --port 3003 &
./target/release/load_balancer --config config.toml
```

对前端加压（**按需改端口**）：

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

查看分布：`curl -s http://127.0.0.1:8080/__lb/stats | jq .`

代理会 **缓冲** 响应体；请在同一台机器上主要对比 **不同算法** 的相对表现。

## 测试后端

`backend_server` 提供 `GET /health`（JSON）供探针使用。

```bash
./target/release/backend_server --port 3001
./target/release/backend_server 3002 --bind 127.0.0.1
```

## 管理 API

| 端点 | 说明 |
|------|------|
| `GET /__lb/stats` | 各后端 JSON 统计 |
| `GET /__lb/health` | 全局健康（`{"healthy":2,"total":3}`） |

若设置 `--admin-token`，访问 `/__lb/*` 需携带  
`Authorization: Bearer <token>` 或 `X-Admin-Token: <token>`。

## CLI 选项

| 选项 | 默认 | 说明 |
|------|------|------|
| `--config` | 无 | TOML 文件 |
| `--listen` | `127.0.0.1:8080` | 监听地址 |
| `--backends` | 必填* | 上游 URL（* 使用 `--config` 时可从文件读） |
| `--algorithm` | `round-robin` | 均衡算法 |
| `--health-check-interval` | `5` | 健康检查间隔（秒），`0` 关闭 |
| `--timeout` | `30` | 上游超时（秒） |
| `--max-retries` | `2` | 最大重试 |
| `--ip-hash-cache` | `10000` | IP 哈希 LRU 容量 |
| `--admin-token` | 无 | `/__lb/*` 密钥 |

## 算法

- **round-robin** — 均匀轮询
- **least-connections** — 最少活跃连接
- **random** — 随机
- **ip-hash** — 客户端 IP 亲和（FNV-1a），LRU
- **weighted-round-robin** — 类 Nginx 平滑加权；不可用节点重置权重

## 架构

```
Client → Load Balancer（Tokio，每连接 HTTP/1.1）
              ├─ 健康检查（GET {backend}/health）
              ├─ 选择：RR / LC / Random / IP-hash / WRR
              ├─ 上游 HTTP 客户端（hyper-util legacy，连接池）
              ├─ 5xx / 错误 / 超时重试
              ├─ 缓冲请求/响应体（Full<Bytes>）
              └─ 原子计数 + IP-hash LRU
```

健康探针请求 **`{backend_url}/health`**（与配置的 URL 同 scheme/主机/端口）。

## 版本与补丁

发布使用标签 **`v主版本.次版本.修订`**（如 `v1.0.0`）。导出 Git 补丁（每个提交一个 `.patch`，可用 `git am` 应用）：

```bash
mkdir -p patches
git format-patch 37a1c74..v1.0.0 -o patches/
```

`patches/` 目录已在 `.gitignore` 中忽略。
