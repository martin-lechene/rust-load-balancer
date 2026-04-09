# Rust Load Balancer

**语言：** [English](README.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

使用 **Tokio** 与 **Hyper 1**（`http` 1.x）编写的 HTTP 负载均衡器。版本 **1.0.0**。

## 环境要求

- [Rust](https://rustup.rs/)（稳定版工具链；最低 `rust-version` 见 `Cargo.toml`）

## 快速安装（先配置再构建）

仓库提供 **`config.example.toml`** 模板。你的 **`config.toml`** 已被 Git 忽略（密钥 / 本地 URL）。

### 一条命令（Linux / macOS / Git Bash）

```bash
bash scripts/install.sh
```

脚本会在缺少 `config.toml` 时复制 `config.example.toml` → `config.toml`，并执行 `cargo build --release`。

### Windows（PowerShell）

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
.\scripts\install.ps1
```

### 安装到 PATH（`cargo install`）

在克隆根目录编辑好 `config.toml` 后：

```bash
cargo install --path . --locked
load_balancer --config /path/to/config.toml
```

### 不安装直接运行（仅 CLI）

```bash
cargo run --release -- --backends http://127.0.0.1:3001 http://127.0.0.1:3002
```

## TOML 配置文件

1. 复制模板：`cp config.example.toml config.toml`（或通过 `scripts/install.sh`）。
2. 编辑 `listen`、`backends`、`algorithm` 等。
3. 启动：`cargo run --release -- --config config.toml`

使用 **`--config`** 时，设置来自文件；只有非空的 **`--backends`** 以及非默认的 **`--listen`**（非 `127.0.0.1:8080`）会覆盖文件。其余键仍来自 TOML（避免与 clap 默认值混淆）。

键说明见 `config.example.toml`。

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

# 加权轮询（权重自动为 1、2、3…）
./target/release/load_balancer \
  --listen 0.0.0.0:8080 \
  --backends http://s1:3000 http://s2:3000 http://s3:3000 \
  --algorithm weighted-round-robin

# IP 哈希（会话亲和，有界 LRU 缓存）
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

### 实测结果（样例）

数据于 **2026-04-09** 在 **Windows** 上记录：使用 **`cargo build --release`**、**Python 3.13**、三个 `backend_server`（`127.0.0.1:13001–13003`）、负载均衡器监听 **`127.0.0.1:18080`**，`bench/` 下配置（健康检查**关闭**）。压测脚本：**`scripts/bench_http.py`**（stdlib `urllib`、多线程；经代理端到端测量）。

| 算法 | 请求数 | 并发 | 时长 (s) | RPS | 成功率 % | p50 (ms) | p95 (ms) |
|------|--------|------|----------|-----|----------|----------|----------|
| round-robin | 4000 | 40 | 3.88 | 1032 | 99.0 | 26.2 | 53.7 |
| round-robin | 4000 | 80 | 3.62 | 1106 | 98.8 | 27.5 | 53.5 |
| least-connections | 2500 | 40 | 2.10 | 1191 | 100 | 23.3 | 44.9 |
| random | 2500 | 40 | 4.30 | 582 | 100 | 29.9 | 63.1 |

**说明：** 绝对 RPS 取决于 CPU、操作系统调度与回环；代理会**缓冲**响应体。Python 客户端在高并发下出现少量失败属正常（连接复用限制）。与其他栈对比前请在本机重跑。

**复现（PowerShell，仓库根目录）：**

```powershell
pwsh -File scripts/run-benchmark.ps1
```

**手动复现** — 三个后端与负载均衡器（端口与 `bench/bench-config.toml` 一致）：

```bash
./target/release/backend_server --port 13001 &
./target/release/backend_server --port 13002 &
./target/release/backend_server --port 13003 &
./target/release/load_balancer --config bench/bench-config.toml
```

然后：

```bash
python scripts/bench_http.py -n 4000 -c 40 http://127.0.0.1:18080/
```

### 与其他负载均衡器对比（相同后端）

在 **相同** 三个 `backend_server` 端口（`127.0.0.1:13001–13003`）上对比 **本项目** 与 **nginx**、**HAProxy**、**Caddy**，请使用 [`bench/competitors/`](bench/competitors/README.md) 下的配置：

| 前端 | 监听 | 说明 |
|------|------|------|
| `load_balancer`（轮询） | `127.0.0.1:18080` | `bench/bench-config.toml` |
| nginx | `127.0.0.1:18081` | upstream 轮询 |
| HAProxy | `127.0.0.1:18082` | `balance roundrobin`，无 check |
| Caddy | `127.0.0.1:18083` | `reverse_proxy` `round_robin` |

**自动跑一轮**（release 构建、启动后端、对每个前端跑 `scripts/bench_http.py`；`PATH` 中不存在的工具会跳过并提示）：

```powershell
pwsh -File scripts/run-benchmark-compare.ps1
pwsh -File scripts/run-benchmark-compare.ps1 -N 4000 -C 40
```

```bash
bash scripts/run-benchmark-compare.sh
BENCH_N=4000 BENCH_C=40 bash scripts/run-benchmark-compare.sh
```

**公平性：** 同一 Python 客户端、相同 `-n`/`-c`、相同后端；仅更换前置代理。请填入你自己的数据——吞吐受 OS、编译选项与栈影响（此处为回环 HTTP）。

| 前端（示例行） | n | c | RPS | p50 (ms) | p95 (ms) |
|----------------|---|---|-----|----------|----------|
| rust（轮询） | 2500 | 40 | *运行 compare 脚本* | … | … |
| nginx | 2500 | 40 | … | … | … |
| HAProxy | 2500 | 40 | … | … | … |
| Caddy | 2500 | 40 | … | … | … |

### wrk（吞吐、聚合延迟）

```bash
wrk -t4 -c100 -d30s --latency http://127.0.0.1:8080/
```

### hey（Go，安装快）

```bash
hey -n 50000 -c 50 -m GET http://127.0.0.1:8080/
```

### Apache Bench（`ab`）

```bash
ab -n 20000 -c 100 http://127.0.0.1:8080/
```

### curl（冒烟 / 轻量压测）

```bash
for i in $(seq 1 200); do curl -s -o /dev/null http://127.0.0.1:8080/ & done; wait
```

运行中或结束后查看分布：`curl -s http://127.0.0.1:8080/__lb/stats | jq .`（也可不用 `jq`）。

结果仍受硬件、CPU 核心、回环与缓冲影响；请在**同一台机器**上比较**算法**的相对表现。

## 测试后端

`backend_server` 提供 `GET /health`（JSON）供负载均衡器探测。

```bash
./target/release/backend_server --port 3001
./target/release/backend_server --port 3002 --bind 127.0.0.1
```

## 管理 API

| 端点 | 说明 |
|------|------|
| `GET /__lb/stats` | 各后端 JSON 统计 |
| `GET /__lb/health` | 全局健康（`{"healthy":2,"total":3}`） |

若设置了 `--admin-token`，访问 `/__lb/*` 须携带  
`Authorization: Bearer <token>` 或 `X-Admin-Token: <token>`。生产环境不设 token 时这些 URL 为公开：请限制网络或启用 token。

## CLI 选项

| 选项 | 默认值 | 说明 |
|------|--------|------|
| `--config` | （无） | TOML 文件（见 `config.example.toml`） |
| `--listen` | `127.0.0.1:8080` | 监听地址 |
| `--backends` | （必填*） | 上游基础 URL（* 除非使用 `--config`） |
| `--algorithm` | `round-robin` | 均衡算法 |
| `--health-check-interval` | `5` | 健康探测间隔（秒），`0` 关闭 |
| `--timeout` | `30` | 上游请求超时（秒） |
| `--max-retries` | `2` | 失败最大重试次数 |
| `--ip-hash-cache` | `10000` | IP 哈希 LRU 最大条目 |
| `--admin-token` | （无） | `/__lb/*` 密钥 |

## 算法

- **round-robin** — 均等循环分发
- **least-connections** — 选活跃连接最少的后端
- **random** — 随机健康后端
- **ip-hash** — 客户端 IP 亲和（FNV-1a），LRU 缓存
- **weighted-round-robin** — 类 Nginx 平滑加权；不健康节点权重重置

## 架构

```
Client → Load Balancer (Tokio, HTTP/1.1 per connection)
              ├─ Health checker (GET {backend}/health)
              ├─ Selection: RR / LC / Random / IP-hash / WRR
              ├─ Upstream HTTP client (hyper-util legacy, pool)
              ├─ Retry on 5xx / error / timeout
              ├─ Buffered request/response bodies (Full<Bytes>)
              └─ Atomic counters + LRU for IP-hash
```

健康探测请求 **`{backend_url}/health`**（与配置的 scheme/主机/端口一致）。

## 参与贡献

- **[CONTRIBUTING.md](CONTRIBUTING.md)**（英文）— 分支策略（GitHub Flow）、本地检查、CI/CD、发版  
- **[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)** — 行为准则  
- **[SECURITY.md](SECURITY.md)** — 漏洞请私下报告  

PR 需通过 **CI**（`fmt`、`clippy`、`test`、Ubuntu 与 Windows 上的 release 构建）。推送 `v*.*.*` 标签会触发带预编译二进制文件的 **GitHub Release**。

## 版本与补丁

发布使用标签 **`vMAJOR.MINOR.PATCH`**（如 `v1.0.0`）。导出 Git 补丁（每个提交一个 `.patch`，可用 `git am` 应用）：

```bash
mkdir -p patches
git format-patch 37a1c74..v1.0.0 -o patches/
```

`patches/` 目录已加入 `.gitignore`，避免提交可再生成的导出文件。
