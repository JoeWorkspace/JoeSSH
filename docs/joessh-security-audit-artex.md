# JoeSSH 安全审计报告（ARTEX codeaudit 方法论）

- 审计对象：`C:\Joe\JoeSSH\code`（`JoeWorkspace/JoeSSH`，HEAD `d13b0b7` "Refresh GitHub homepage and update node-forge security dependency"）
- 审计方法：ARTEX `skills/codeaudit/SKILL.md` 白盒流程 —— 输入清单 → 前向追踪至 sink → 三道门（可达 / 攻击者可控 / 新增能力）→ 逐项判定
- 审计日期：本轮会话
- 结论等级：`确认漏洞` 2 项（V-01、V-02）、`加固缺失` 1 项（H-01，已实施）、`降级为备注` 3 项（B、G、H）、`已核实正面控制` 15 项（其中限速器一项仅为"过期清扫"，不构成"内存硬上限"）
- 当前状态：V-01 / V-02 / H-01 全修并实测；全量回归 `130` 项通过（sync 81 + core 35 + core 集成 13 + real_ssh_smoke 1）；clippy 零告警；端到端 smoke 通过
- 已提交并推送：14 个提交，分支 `fix/sync-device-ownership-and-metrics-cardinality`，PR #81（**已以 rebase 方式合并**，`sha b56cf13`）
  - **注意：rebase 合并重写了全部 14 个提交的 SHA。** 下表及全文使用的是 rebase **后**的新 SHA，与 main 上的实际历史一致；tree 哈希逐一核对与 rebase 前完全相同（§8.2.10）
  - PR #82 随后修复了 rebase 导致的 Gitleaks 指纹失效，已以 squash 方式合并（`sha d2767b3`），main 上 14/14 CI 全绿
  - `91f81f8` 修复本体（V-01 / V-02 / H-01）
  - `73594ce` 依赖升级，`Rust Service` 告警清零（§8.2.1）
  - `e9dcc8e` gitleaks 误报登记，`Lint` 转绿（§8.2.2）
  - `1a812f7` `gloo-timers 0.4.1` SPDX 回退登记（§8.2.5）
  - `4e37d95` 一次性补齐 russh 0.66 系列的 5 个 SPDX 回退缺口（§8.2.6）
  - `a45de2a` 移除失效的 `gloo-timers 0.4.0` 回退条目，`Tauri Shell` 转绿（§8.2.7）
  - `3e8efa0` node-forge 升 1.4.4 + npm 依赖树 15 条 advisory 清零（§8.2.7）
  - `34660d0` 恢复 node-forge 原始清单字节并补 prettier 忽略规则（§8.2.7）
  - `07a84e3` 移除退役 1.4.2 分发（首次 gitleaks 定位有误）（§8.2.7）
  - `c45a6b8` 修正 Gitleaks 指纹，`Lint` 转绿（§8.2.7）
  - `c827f2a` 升 decode-uri-component 至 0.5.1 + 修正 E2E 设备密钥回归（§8.2.8）
  - `7640e98` 首次注册响应丢失后可轮换设备身份恢复同步（§8.2.9）
  - `c9e0564` 变量化测试内设备 ID 字面量，消除 Gitleaks 误报（§8.2.9）
  - `b56cf13` 同步 ignore 钉值到三个校验点，`Lint` 转绿（§8.2.9）

---

## 0. 前置：ARTEX 的定位与实际执行状态

### 0.1 项目识别

| 项               | 值                                             |
| ---------------- | ---------------------------------------------- |
| 仓库             | `BaaRai/ARTEX`                                 |
| 许可证           | AGPL-3.0                                       |
| 语言             | Go（`module github.com/Autumn-27/artex`）      |
| 定位             | 自托管、LLM 驱动的自主渗透测试平台             |
| 本地副本         | `C:\Joe\JoeGameServer\artex`（HEAD `5967e8f`） |
| 本次使用的 skill | `artex/skills/codeaudit/SKILL.md`（74 行）     |

### 0.2 为什么 ARTEX 本体没跑起来

| 依赖       | 要求                                                    | 本机状态                      |
| ---------- | ------------------------------------------------------- | ----------------------------- |
| Docker     | `docker-compose.yml` 三容器（artex / postgres / proxy） | 未安装                        |
| PostgreSQL | `db/db.go` 声明的唯一数据源                             | 无实例（未见 5432/5433 监听） |
| Go 1.26.11 | 源码构建前提                                            | 未安装                        |
| LLM Key    | `ANTHROPIC_API_KEY` / `OPENAI_API_KEY` / Ollama         | 未配置                        |

**处置**：不伪造"已用 ARTEX 扫描"的结论。改为直接执行 ARTEX 内置 `codeaudit` skill 的方法论 —— 输入清单、前向追踪、三道门、验证与清扫规则，对被审代码手工跑同一套流程。本报告的所有 `file:line` 均为人工阅读源码所得，所有 PoC 均为对本机编译出的真实二进制执行。

### 0.3 JoeSSH 技术栈与审计边界

| 层                        | 路径                                             | 行数                                                          | 是否首方生产代码       |
| ------------------------- | ------------------------------------------------ | ------------------------------------------------------------- | ---------------------- |
| SSH/SFTP/转发/保险库/安全 | `crates/core/src/`                               | 2,837（13 模块）                                              | 是                     |
| 同步服务                  | `services/sync/src/`                             | 5,420（main 4663 + config 370 + rate_limit 107 + secret 280） | 是                     |
| 桌面壳（Tauri）           | `apps/desktop/src-tauri/src/`                    | 2,355                                                         | 是                     |
| Web Admin 快照代理        | `deploy/web-admin/node-admin-snapshot-proxy.mjs` | 318                                                           | 是（安全相关基础设施） |
| Web / Mobile / packages   | `apps/web`、`apps/mobile`、`packages/*`          | —                                                             | 是                     |

按 `codeaudit` 的 scope 规则，`vendor/`、`node_modules`（不存在）、第三方 crate 不列入首方审计面；`deploy/web-admin` 属安全相关基础设施（反向代理 + 头转发 + 认证），纳入。

---

## 1. 输入清单（Phase 1）

### 1.1 `services/sync`（HTTP 服务，唯一对外网络面）

| 输入                                  | 位置                                                              | 到达的 sink                       | 现有防护                                                                  |
| ------------------------------------- | ----------------------------------------------------------------- | --------------------------------- | ------------------------------------------------------------------------- |
| `Authorization: Bearer`（sync 面）    | `main.rs:728` `require_sync_authorization`                        | 常量时间比较 → 401/403            | `constant_time_eq`                                                        |
| `Authorization: Bearer`（admin 面）   | `main.rs:793` `require_admin_authorization`                       | 同上                              | 同上 + 启动期拒绝 admin token 等于 sync token                             |
| `Authorization: Bearer`（metrics 面） | `main.rs:864` `require_metrics_authorization`                     | 同上                              | 同上；未配置 token 时 fail-open（见 §3 H-02）                             |
| `Origin` / 预检头                     | `main.rs:984` `cors_layer`                                        | `AllowOrigin::list(...)`          | 显式白名单，`Access-Control-Allow-Headers` 含 `x-device-secret`           |
| 请求体                                | `main.rs:530-589` 路由层                                          | serde 反序列化                    | `RequestBodyLimitLayer::new(8 MiB)`                                       |
| `POST /v1/devices/register` body      | `main.rs:1365` `register_device`                                  | `RegisteredDeviceRecord`          | `validate_sync_string` + `is_sync_entity_token`；`device_secret` 摘要比对 |
| `POST /v1/sync/push` body             | `main.rs:1478` `push_changes`                                     | 账本写入                          | 同上 + `device_owns`                                                      |
| `GET /v1/sync/pull` query + header    | `main.rs:1634` `pull_changes`                                     | 账本读取                          | `device_owns` + 分页上限                                                  |
| `GET /v1/admin/snapshot`              | `main.rs:1472`                                                    | `SyncStore::admin_snapshot`       | admin token                                                               |
| 任意请求路径                          | `main.rs:921` `record_http_metrics` → `normalize_metric_path:960` | `http_requests` HashMap           | 路由白名单 + `MAX_HTTP_METRIC_KEYS = 512`                                 |
| 客户端 IP                             | `main.rs:901` `enforce_rate_limit` → `rate_limit.rs:24`           | `RateLimiter.clients`             | 固定窗口 + `EVICTION_THRESHOLD = 1024` 过期驱逐                           |
| 环境变量（14 个 `ATLASTERM_SYNC_*`）  | `config.rs`                                                       | 绑定地址 / 令牌 / CORS / 存储路径 | `check_bind_safety:461` 在 `TcpListener::bind` 之前拦截                   |

### 1.2 `crates/core`

| 输入                        | 位置                                                       | 到达的 sink           | 现有防护                                                 |
| --------------------------- | ---------------------------------------------------------- | --------------------- | -------------------------------------------------------- |
| 端口转发 `bind_host`        | `forward.rs:36` `validate_bind_host`                       | `TcpListener::bind`   | 拒绝空 / 通配 / 非回环（Local、Dynamic）                 |
| 端口转发 `bind_addr` 字符串 | `forward.rs:68` `validate_local_bind_addr`                 | 同上                  | 剥离尾部 `:port` 后套同一套规则                          |
| SSH 主机密钥指纹            | `ssh.rs:118` `check_server_key`                            | `host_key_allowed:97` | `AcceptAny` / `Pinned` / TOFU 三策略                     |
| SFTP 远程路径               | `apps/desktop/.../lib.rs:963` `normalize_sftp_remote_path` | `sftp::read/write`    | 拒绝 `\\` 与控制/格式字符                                |
| `ssh_exec` 命令串           | `lib.rs:1015` `ensure_safe_ssh_exec_command`               | 远端 shell            | 危险模式表 `security.rs:399`，Block 直接 Err             |
| SFTP 传输大小               | `lib.rs:956` `ensure_sftp_transfer_size`                   | 内存缓冲              | 上限检查                                                 |
| 下载流                      | `ssh.rs:437` `download_limited`                            | 内存                  | 元数据预检 + 读取期 `exec_output_would_exceed_limit:389` |
| `known_hosts` 文件行        | `known_hosts.rs:30` `parse_known_host_line`                | `tofu_decision:82`    | 空行/注释/哈希主机名均拒绝                               |
| OpenSSH config 文本         | `openssh_config.rs:23` `parse_openssh_config`              | 连接参数              | 逐行解析，未知指令忽略                                   |
| 日志串                      | `security.rs:403` `redact_log`                             | 输出                  | `key=value` 敏感键 + `Bearer` 令牌脱敏                   |

### 1.3 `apps/desktop/src-tauri`（20 个 Tauri command）

已逐个核对命令体与其守卫：`ssh_connect`、`ssh_exec`、`sftp_list`、`sftp_read`、`sftp_write`、`forward_start`、`forward_stop`、`known_hosts_*`、`vault_*`、`net_probe`、`pty_*` 等。所有命令均为本机 IPC 面（Tauri 前端 ↔ Rust），无跨进程网络暴露；守卫见 §4。

### 1.4 `deploy/web-admin/node-admin-snapshot-proxy.mjs`

| 输入                 | 位置                                           | 防护                                                                            |
| -------------------- | ---------------------------------------------- | ------------------------------------------------------------------------------- |
| 入站 `Authorization` | `:45` 调用点 → `:217-222` `isAuthorizedBearer` | `^Bearer\s+(\S+)$` + 常量时间比较；未配置 operator token 时不校验（部署方责任） |
| 上游目标 URL         | `:120-127`                                     | 只接受 `http:`/`https:`，拒绝带 `username`/`password` 的 URL                    |
| 上游响应体           | `:240` `parseContentLength`                    | 长度上限                                                                        |
| 超时                 | `:166-170`                                     | 100 ms ≤ timeout ≤ 60,000 ms，越界即拒                                          |

### 1.5 不可达面（已排除，不算漏洞）

- `apps/desktop` 的 Tauri command：仅本机 IPC，需同用户态进程权限，无网络入口。
- `crates/core` 的转发监听：`validate_bind_host` 强制回环，外部不可达（本地进程可连，见 H-01）。
- `apps/web` / `deploy/web-admin` 的 DOM 注入面：全仓 `dangerouslySetInnerHTML` / `.innerHTML` 的唯一命中是 `apps/web/src/accessibilityContracts.test.ts:930-931`，该断言的作用正是"证明没有使用"。
- `apps/mobile` 的同步调用：移动端是唯一调用同步 API 的客户端；`apps/desktop`、`apps/web`、`packages/*` 零同步调用（全仓 grep 确认）。

---

## 2. 确认漏洞（Phase 2 通过三道门）

### V-01 · 同步账本设备身份可被无凭证接管（顶替身份读取 + 伪造写入）

**严重性**：高。攻击者无需任何凭据即可**顶替他人 `device_id`** 读取其推送的保险库条目（含私钥），并可写入伪造条目。

> **范围界定（重要）**：本项修复的是**身份冒充**。它**不**阻止匿名读取 —— 攻击者仍可自注册一个全新 `device_id`、拿到自己的密钥，再用该身份拉取其他设备的变更（`pull_changes` 只过滤调用者自己的变更，`pull_returns_remote_changes_after_cursor` 正是验证这一设计）。要阻止匿名注册与匿名读取，必须依赖 `ATLASTERM_SYNC_AUTH_TOKEN`（`check_bind_safety` 在非回环绑定时强制要求）。**把回环监听经代理或隧道对外开放时，这段匿名读写路径依然存在**，详见 §2.1.5。

#### 2.1.1 修复前的前向追踪

| 步  | `file:line`                         | 事实                                                                |
| --- | ----------------------------------- | ------------------------------------------------------------------- |
| 1   | `main.rs:1365` `register_device`    | 首次注册不要求任何身份证明，签发 `device_id`                        |
| 2   | `main.rs:1634` `pull_changes`       | 只校验 `is_registered_device(query.device_id)`，不校验"你是谁"      |
| 3   | `main.rs:1478` `push_changes`       | 只校验 `is_registered_device(request.device_id)`                    |
| 4   | `main.rs:1365` 重复注册分支         | 传入已存在的 `device_id` 直接覆盖 `display_name` 等字段，无归属校验 |
| 5   | `main.rs:921` `record_http_metrics` | 与 V-01 无关，但同属"无上限输入"族                                  |

关键约束：`check_bind_safety:461` 只保证"非回环绑定必须有 auth token"，但**同一个 token 是发给同一操作者的所有设备的共享令牌**。因此任何拿到 token 的客户端（含被攻陷的一台设备）都能注册任意 `device_id` 并读取整个账本。

#### 2.1.2 修复前的实测 PoC（`127.0.0.1:4192`，未配置任何 token）

```
1. victim registers            — device_id=<A> secret_issued=false
2. victim pushes private key   — cursor=server-1
3. attacker self-registers     — device_id=<B>（零凭据）
4. attacker pulls victim's id  — REACHED status=200 leaked_private_key=true
5. attacker re-registers A's id— REACHED status=200（记录被改成 "Attacker iPhone"）
6. attacker pushes as victim   — REACHED status=202
7. third device pulls since=0  — REACHED forged_payload_visible=true
```

`proof basis`: **executed against a real local instance**（真实编译产物 + 真实 HTTP 请求）。

#### 2.1.3 修复内容

新增 `services/sync/src/secret.rs`（280 行，零新增依赖 —— `services/sync/Cargo.toml` 里没有 `sha2`/`rand`，故自带 SHA-256 与密钥生成）：

- `sha256(&[u8]) -> [u8;32]` —— FIPS 180-4 实现，四组官方向量自测（空串 `e3b0c442…`、"abc" `ba7816bf…`、56 字节 NIST 串 `248d6a61…`、1000×'a' `41edece4…`），四组均另用 `node:crypto` 独立复算比对。
- `generate_device_secret()` —— 两个 `Uuid::new_v4().simple()` 拼接，64 位十六进制。
- `device_secret_digest(&str)` —— 账本只存摘要，明文仅在首次注册时下发一次。
- `constant_time_eq(&str,&str)` —— 两侧先归约为 32 字节摘要再固定 32 轮比较，避免长度侧信道。
- `digest_matches_secret(stored, presented)` —— 空摘要恒返回 false，使 v0 旧账本"未被认领"而非"任何人可认领"。

接线点：

| 位置                             | 行为                                                                                                                                                             |
| -------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `main.rs:1365` `register_device` | 已存在记录且摘要非空 → 必须 `digest_matches_secret` 通过，否则 `403 device_secret_invalid`；新记录 / 空摘要记录 → 签发新密钥并写入摘要，响应体带 `device_secret` |
| `main.rs:1478` `push_changes`    | 在 `is_registered_device` 的 404 之后追加 `if !store.device_owns(...)` → `403 device_secret_invalid`                                                             |
| `main.rs:1634` `pull_changes`    | 从 `x-device-secret` 头取密钥（非 UTF-8 → 403），再 `device_owns` 校验 → `403 device_secret_invalid`                                                             |
| `main.rs:1754` `device_owns`     | `digest_matches_secret(&record.secret_digest, secret.unwrap_or_default())`                                                                                       |
| `main.rs:984` `cors_layer`       | `Access-Control-Allow-Headers` 增加 `x-device-secret`，否则浏览器端预检失败                                                                                      |
| `main.rs:82`                     | `const DEVICE_SECRET_HEADER: &str = "x-device-secret";`                                                                                                          |

**为什么密钥走 header 而不走 query**：query string 会进入反向代理访问日志、`Referer`、浏览器历史。`pull` 用 `x-device-secret` 头；`push` / `register` 用 JSON body（POST 体不入访问日志）。

**迁移**：`RegisteredDeviceRecord.secret_digest` 用 `#[serde(default)] String`，旧账本反序列化得到空摘要 → 匹配不上任何密钥 → 设备重新注册一次即可认领。不需要停机迁移脚本。

**客户端**：`apps/mobile/services/sync.ts` 已配套完成 —— `SyncRegisterDeviceResponse.device_secret?: string`（:27）、`StoredSyncRegistration.deviceSecret?: string`（:69）、`parseRegisterDeviceResponse` 里 `requireOptionalString(response, "device_secret", "register")`（:396）、注册时携带 `presentedSecret`（:625/:634）、推送时 `getDeviceSecretFor(device.id)`（:682-687）、拉取时 `pullHeaders` 带 `X-Device-Secret`（:737-739）、`persistRegistration` 的 carry-forward（:891-914）。

#### 2.1.4 修复后实测（同一 PoC 脚本重放）

```
1. victim registers            — INFO     device_id=<A> secret_issued=true
2. victim pushes private key   — INFO     cursor=server-1
3. attacker self-registers     — INFO     device_id=<B>
4. attacker pulls victim's id  — BLOCKED  status=403 code=device_secret_invalid leaked_private_key=false
5. attacker re-registers A's id— BLOCKED  status=403 code=device_secret_invalid
6. attacker pushes as victim   — BLOCKED  status=403 code=device_secret_invalid
7. third device sees forged key— BLOCKED  status=200 forged_payload_visible=false
8. victim's own secret works   — INFO     status=200

attacker steps that succeeded: 0
VERDICT: takeover chain blocked at every step
```

`proof basis`: **executed against a real local instance**。

#### 2.1.5 必须如实说明的设计边界

设备密钥是**设备归属证明**，不是**用户隔离**，也不是**访问控制**。账本是单一操作者多设备共享的流 —— 桌面端推送、移动端读取是设计意图，跨设备读取本身不是缺陷。缺陷是"任何人都能顶替他人 `device_id`"；设备密钥关掉了这一条：攻击者再也不能用受害者的身份读或写。

**但设备密钥关不掉匿名访问。** 攻击者可以自注册一个全新的 `device_id`，在响应里拿到属于他自己的密钥，然后用该身份执行 `pull_changes` —— 由于 `pull_changes` 只过滤调用者自己的变更（`services/sync/src/main.rs:1700-1710`，`pull_returns_remote_changes_after_cursor` 显式验证此行为），他仍能读到其他设备推送的条目。报告里那个 `403 device_secret_invalid` 只证明了他不能以**受害者的身份**拉取，不证明匿名读被阻断。

**因此：匿名注册与匿名读取的防线是 `ATLASTERM_SYNC_AUTH_TOKEN`，不是设备密钥。** `check_bind_safety`（`main.rs:461`）在非回环绑定时强制要求 auth token，这条防线只在回环部署下缺失 —— 而回环监听一旦经反向代理或隧道对外开放，匿名读写路径就会重新暴露，此时必须显式配置 auth token。这一点已写入 `docs/sync-api.md` 的 `## Device Secrets` 一节，避免运维误读为"账本已按设备隔离"或"设备密钥即访问控制"。

---

### V-02 · `/metrics` 路径标签基数无上限，单请求可放大 1.85 亿字节

**严重性**：中高。无需认证（未配置 metrics token 时）/ 低权即可（配置了 metrics token 时，攻击者若是同网段任何能发请求者）。可打爆服务进程内存并把 `/metrics` 变成超大响应。

#### 2.2.1 前向追踪

| 步  | `file:line`                                 | 事实                                               |
| --- | ------------------------------------------- | -------------------------------------------------- |
| 1   | `main.rs:921` `record_http_metrics`         | 对每个请求记录 `(method, path, status)`            |
| 2   | `main.rs:960` `normalize_metric_path`       | 修复前把原始 `req.uri().path()` 直接作为 label     |
| 3   | `main.rs:186` `SyncMetrics::record_request` | 修复前无条目上限，`http_requests` HashMap 无界增长 |
| 4   | `main.rs:313` 渲染                          | 每个 label 组合渲染成一行                          |

三道门全部通过：**可达**（未配 metrics token 时 `/metrics` 公开；配了 token 时任何持有 token 者可发任意路径）、**攻击者可控**（URL 路径完全可控）、**新增能力**（单请求即可把进程内存推高一个数量级，且不需要认证）。

#### 2.2.2 修复前实测（`127.0.0.1:4193`，未配置 metrics token，rate limit 关闭）

```
baseline: /metrics = 2055 bytes, WorkingSet 8.27 MB
sent 20,000 unique 3000-char paths in 1819 ms
after:    /metrics = 185,302,327 bytes, WorkingSet 77.73 MB, download 17.08 s
```

限速打开（100/s）并未约束住：仍有 3,000 个不同路径标签、857,266 字节 `/metrics` 输出。也就是说限速只降低了速率，没降低基数。

`proof basis`: **executed against a real local instance**。

#### 2.2.3 修复内容

| 位置                                  | 内容                                                                                                                                     |
| ------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `main.rs:65-71`                       | `KNOWN_ROUTES` 白名单：`/healthz`、`/readyz`、`/metrics`、`/v1/admin/snapshot`、`/v1/devices/register`、`/v1/sync/pull`、`/v1/sync/push` |
| `main.rs:61`                          | `const UNMATCHED_ROUTE_LABEL: &str = "<unmatched>";`                                                                                     |
| `main.rs:960` `normalize_metric_path` | 白名单命中返回原路径，否则一律折叠为 `<unmatched>`                                                                                       |
| `main.rs:57`                          | `const MAX_HTTP_METRIC_KEYS: usize = 512;`                                                                                               |
| `main.rs:186-204` `record_request`    | 先归一化再硬上限：`if !http_requests.contains_key(&key) && http_requests.len() >= MAX_HTTP_METRIC_KEYS { return; }`                      |

两道独立闸门（白名单 + 硬上限）：即使将来新增路由忘了登记白名单，硬上限也兜住；即使硬上限被调大，白名单仍把任意路径折叠。路由级测试 `http_requests_total` 断言里出现的三个 label（`/v1/devices/register`、`/v1/sync/push`、`/v1/sync/pull`）与白名单一致。

#### 2.2.4 修复后实测

```
baseline: /metrics = 2323 bytes, distinct path labels = 3
sent 20,000 unique 3000-char paths
after:    /metrics = 2880 bytes, distinct path labels = 3, download 6 ms
path labels observed: /healthz, /metrics, <unmatched>
<unmatched> bucket present: true
/metrics growth: 557 bytes (pre-patch equivalent was +185,300,272 bytes)
VERDICT: label cardinality bounded
```

**增长从 +185,300,272 字节降到 +557 字节**；下载耗时从 17.08 s 降到 6 ms；标签集合恒为 3 个，与攻击者发送的路径数量无关。

`proof basis`: **executed against a real local instance**。

---

## 3. 加固缺失（未全过三道门，或已实施但严格说不构成新增能力）

### H-01 · 端口转发连接数无上限 + accept 错误被当成致命（已实施）

**原状**（`crates/core/src/tcp_forward.rs`）：accept 循环里 `listener.accept()` 返回 `Err` 就直接 `break`；每个 accept 到连接无脑 `spawn`，无并发上限。

**为什么不是确认漏洞**：转发监听受 `forward.rs:36` `validate_bind_host` 强制回环，外部网络不可达；能连的只有本机同用户态进程。三道门的第一道（生产可达）对"远程攻击者"不成立，因此登记为加固项而非漏洞。

**但仍需修的理由**：一个本机失控进程（或被诱导的浏览器页面打 `127.0.0.1:<port>`）可以用连接循环把进程打进内存/描述符耗尽；而单次 `ECONNABORTED` 就永久退休一个仍在对外广告的转发，是可用性缺陷。

**修复**（已落地，454 行）：

| 位置                | 内容                                                                                                  |
| ------------------- | ----------------------------------------------------------------------------------------------------- |
| `tcp_forward.rs:28` | `pub const MAX_CONCURRENT_FORWARD_CONNECTIONS: usize = 256;`                                          |
| `:92`               | `spawn_forward_with_dialer` 委派给 `spawn_forward_with_dialer_limited(..., 256)`                      |
| `:99-108`           | 上限作为参数，便于测试用小数值跑通丢弃路径                                                            |
| `:132-139`          | `Err(error)` 分支：`is_fatal_accept_error` 为真才 `break`，否则 `sleep(ACCEPT_BACKOFF)` 后 `continue` |
| `:145-148`          | `if connections.len() >= max_connections { drop(inbound); continue; }` —— 丢弃而非排队                |
| `:172`              | `const ACCEPT_BACKOFF: Duration = from_millis(50);`                                                   |
| `:182-187`          | `is_fatal_accept_error` 用**致命白名单**（`InvalidInput` / `AddrNotAvailable`），其余一律视为可恢复   |

白名单而非黑名单是刻意的：Rust 把 `ECONNABORTED`、`EMFILE`、`ENOBUFS` 等多个错误折进 `ErrorKind::Other`，用黑名单会漏，而漏的方向是"静默退休一个健康转发"，代价更高。

测试：`connections_over_the_cap_are_shed_not_queued`（第三连接被关闭且不发起 dial）、`accept_error_classification_keeps_recoverable_errors_non_fatal`（5 种可恢复 kind + 1 种致命 kind）。

### H-02 · `/metrics` 在未配置 metrics token 时 fail-open（降级为备注）

**代码事实**：`main.rs:864` `require_metrics_authorization` 在 `state.metrics_token` 为 `None` 时直接放行。

**为什么不是漏洞**：`check_bind_safety:461` 明确规定"非回环绑定必须同时具备 auth token、metrics token、非 permissive CORS、持久化存储路径"。因此在任何生产（非回环）部署里，`metrics_token == None` 的进程根本起不来 —— 这个 fail-open 分支在门 1（生产可达）上就不成立；即便成立也不给攻击者新增能力（`/metrics` 只有计数器，不含业务数据）。**三道门中两道不通过 ⇒ 加固备注，不是 finding。**

若要把这条备注也消掉：把 `require_metrics_authorization` 的 `None` 分支改成"仅当 `bind` 为回环时放行"，与 `check_bind_safety` 的判据统一。当前不实施，因为 `check_bind_safety` 已经在更早的位置拦住了。

### H-03 · `admin_snapshot` 返回硬编码的单操作者身份（降级为备注）

**代码事实**：`main.rs:1797` `admin_snapshot` 与 `1856` `admin_device_record` 里写死 `member-local-sync` / `Local Sync Operator` / `local-sync@atlasterm.dev` / `workspace-admin`，`active_members = if devices.is_empty() { 0 } else { 1 }`。

**判定**：这是单操作者账本的呈现层占位，值不由任何输入决定，攻击者无法影响，也不新增能力 ⇒ **正确性/呈现层备注，不是安全 finding**。真正的多租户成员模型不在本产品当前形态内。若将来引入多操作者账本，这里必须先改成从账本读，否则管理面板会长期显示错误的成员数。

---

## 4. 已核实的正面控制（本轮逐条读源码确认）

| #   | 控制                           | 位置                                                                                                            | 核实要点                                                                                                                                                                                                                                                             |
| --- | ------------------------------ | --------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | 绑定安全闸门                   | `main.rs:461` `check_bind_safety`                                                                               | 回环恒放行；非回环依次要求 auth token → metrics token → 非 `cors_permissive` → 持久化 `storage_path`（除非显式 `allow_ephemeral_storage`）；在 `TcpListener::bind` 之前调用                                                                                          |
| 2   | 路由级认证分层                 | `main.rs:530-589`                                                                                               | `sync_routes` / `admin_routes` / `metrics_routes` 各自挂各自的认证中间件，merge 之后再加全局层；不存在"某个子路由漏挂"的形态                                                                                                                                         |
| 3   | 安全响应头                     | `main.rs:530-589`                                                                                               | `x-content-type-options: nosniff`、`x-frame-options: DENY`、`referrer-policy: no-referrer`、`permissions-policy: camera=(), microphone=(), geolocation=(), payment=()`                                                                                               |
| 4   | 请求体上限                     | 同上                                                                                                            | `RequestBodyLimitLayer::new(8 * 1024 * 1024)`                                                                                                                                                                                                                        |
| 5   | CORS 白名单                    | `main.rs:984`                                                                                                   | `AllowOrigin::list(...)` 精确匹配；仅 GET/POST/OPTIONS；headers 白名单含 `authorization`、`content-type`、`x-device-secret`；`cors_permissive` 需显式环境变量且与 `cors_origins` 互斥（启动期即报错）                                                                |
| 6   | 常量时间比较                   | `secret.rs` + 三个 `require_*_authorization`                                                                    | 令牌比较走 `constant_time_eq`；设备密钥比较先把两侧归约为摘要再固定轮次比较                                                                                                                                                                                          |
| 7   | admin token 与 sync token 互斥 | `config.rs`                                                                                                     | 启动期拒绝两者相同，避免"发出去的 sync token 顺带成了 admin token"                                                                                                                                                                                                   |
| 8   | 限速器过期清扫（非硬上限）     | `rate_limit.rs:29,58`                                                                                           | `EVICTION_THRESHOLD = 1024` 是**清扫触发点**，不是容量上限：超过阈值时 `retain` 只删除已过窗口的条目，随后每条新 IP 仍无条件插入。既有测试预置的是已过期条目，验证的是**陈旧条目清理**，**不**验证活跃客户端洪峰下的内存上界（属 §4 的未验证项，不作"内存有界"结论） |
| 9   | 输入字符集校验                 | `main.rs:2007` `validate_sync_string`、`:2037` `is_sync_entity_token`、`:2051` `is_control_or_format_character` | 拒绝空、拒绝 `value != value.trim()`、拒绝超长、拒绝 Unicode 控制/格式字符（`\u{00ad}`、`\u{061c}`、`\u{200b}..=\u{200f}`、`\u{202a}..=\u{202e}`、`\u{2060}..=\u{206f}`、`\u{feff}`、`\u{fff9}..=\u{fffb}` 等）。实体 token 首字符限 `[a-z0-9]`，其余 `[a-z0-9._:-]` |
| 10  | 转发绑定校验                   | `forward.rs:36,68,99`                                                                                           | 空 / `*` / `0.0.0.0` / `::` / `[::]` 全部拒绝；非回环对 Local、Dynamic 拒绝；`localhost` 大小写不敏感；IPv6 带方括号也能正确识别为回环                                                                                                                               |
| 11  | SSH 主机密钥策略               | `ssh.rs:97,118`                                                                                                 | 握手期 `check_server_key` 取指纹后交给策略判定，`AcceptAny` / `Pinned` / TOFU 三态；不匹配即拒绝握手                                                                                                                                                                 |
| 12  | 连接取消语义                   | `ssh.rs:142` `impl Drop for SshTransport`                                                                       | 持 socket 克隆，`Drop` 时 `shutdown(Both)`，使 russh 的 detached task 随客户端丢弃而中断；`connect` 的 TCP + 握手 + 认证共用同一个 `connect_timeout_ms` 截止时间                                                                                                     |
| 13  | 下载大小上限                   | `ssh.rs:437,389`                                                                                                | 先查 `metadata.size`，再在读取循环里用 `exec_output_would_exceed_limit` 逐块累计拦截 —— 两道都做，防"元数据撒谎"                                                                                                                                                     |
| 14  | 危险命令拦截 + 日志脱敏        | `security.rs:399,403,411`                                                                                       | 危险模式表分 Block / Warn 两级；`redact_log` 对敏感 `key=value` 与 `Bearer <token>` 脱敏                                                                                                                                                                             |
| 15  | Web 层无 HTML 注入面           | `apps/web/src/adminData.ts:519`                                                                                 | `isNonBlankString` = 非空 + `trim` 稳定 + 无控制/格式字符；id 做 trim 后唯一性校验；全仓 `dangerouslySetInnerHTML` / `.innerHTML` 仅出现在断言"没有使用"的测试里                                                                                                     |

补充核实：`deploy/web-admin/node-admin-snapshot-proxy.mjs` 的 operator token 校验用 `^Bearer\s+(\S+)$` 正则 + 常量时间比较（`:217-222`），上游 URL 拒绝带内联凭据（`:127`），超时钳在 100 ms–60 s（`:166-170`），响应体有长度上限（`:240`）。`known_hosts_store.rs` 用锁文件 + 原子写 + 撤销令牌防 ABA，并有 `concurrent_pins_recheck_and_revocation_prevents_aba`、`malformed_revision_fails_closed_and_main_bytes_survive` 等测试覆盖。

---

## 5. 清扫与计数核对

Phase 2 出现的每个候选，在此恰好出现一次。

| 候选                                     | 判定                     | 依据                                                                                                                                                                                         |
| ---------------------------------------- | ------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A · 设备身份可被无凭证接管               | **确认 V-01**            | 三道门全过；修复前 4 个攻击步全 REACHED；修复后 0 个成功                                                                                                                                     |
| B · `/metrics` 未配 token 时 fail-open   | **降级（备注 H-02）**    | 门 1 不成立：`check_bind_safety:461` 使非回环绑定必须有 metrics token，该分支在生产不可达                                                                                                    |
| C · 同步账本跨设备可读                   | **不是缺陷**             | 单操作者多设备共享流是设计意图。**匿名注册读取仍可通过自注册新 `device_id` 实现，属访问控制缺口，由 `ATLASTERM_SYNC_AUTH_TOKEN` 覆盖**；V-01 仅修复了其中的身份冒充部分                      |
| D · 转发连接数无上限 / accept 错误致命化 | **加固 H-01（已实施）**  | 门 1 对远程攻击者不成立（强制回环），但本机失控进程可触发，且可用性缺陷真实                                                                                                                  |
| E · `/metrics` 路径标签基数无上限        | **确认 V-02**            | 三道门全过；修复前 +185,300,272 字节，修复后 +557 字节                                                                                                                                       |
| F · 危险命令拦截被绕过（`ssh_exec`）     | **不是缺陷**             | `pty_input.rs` 模块文档明确声明它是"防误操作辅助，不是远端授权边界"；`ssh_exec` 走 `ensure_safe_ssh_exec_command`，Block 级直接 Err。语义是防手滑，不是沙箱，不构成可绕过的安全承诺          |
| G · `admin_snapshot` 硬编码身份          | **降级（备注 H-03）**    | 值不由输入决定，无攻击者可控性，不新增能力                                                                                                                                                   |
| H · 限速器内存无界                       | **降级为备注（未验证）** | `EVICTION_THRESHOLD = 1024` 是清扫触发点而非硬容量上限；活跃客户端洪峰下的内存上界**既未实现也未验证**（既有测试只覆盖已过期条目的清理）。门 1/门 3 的判定不依赖它，但不得据此声称"内存有界" |
| I · Web XSS                              | **不是缺陷**             | 全仓 `dangerouslySetInnerHTML` / `.innerHTML` 唯一命中在 `accessibilityContracts.test.ts:930-931`，是"断言未使用"的测试                                                                      |
| J · 同步服务管理面越权                   | **不是缺陷**             | admin 面独立 token，且启动期拒绝与 sync token 相同（`config.rs`）                                                                                                                            |

计数：候选 10 项 = 确认漏洞 2 + 加固已实施 1 + 降级备注 3 + 排除 4。每项恰好一次。

---

## 6. 优先级建议

| 优先 | 项                                           | 状态           | 理由                                                                                                                                    |
| ---- | -------------------------------------------- | -------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| P0   | V-01 身份冒充（顶替 `device_id`）            | 已修           | 可冒充他人身份读取其私钥 + 伪造写入，是本次唯一的"直接拿到秘密"路径；**匿名自注册读取不在本项范围内**，需靠 auth token，见下方部署侧 P0 |
| P0   | 部署侧：必须配置 `ATLASTERM_SYNC_AUTH_TOKEN` | 运维动作       | `check_bind_safety` 保证非回环绑定时强制要求；但若运维显式 `allow_ephemeral_storage` + 回环 + 端口转发到公网，保护就落回设备密钥        |
| P1   | V-02 指标基数                                | 已修           | 单请求放大 1.85 亿字节，未配 token 时无需认证                                                                                           |
| P1   | H-01 转发并发上限                            | 已修           | 可用性缺陷；本机失控进程可触发                                                                                                          |
| P2   | H-02 metrics fail-open                       | 未实施（备注） | 生产不可达，改法已写明                                                                                                                  |
| P2   | H-03 admin 硬编码身份                        | 未实施（备注） | 呈现层；引入多操作者前必须改                                                                                                            |

---

## 7. 复现本报告的最小命令集

工具链不在 PATH，每条命令前须加前缀：

```bash
export PATH="$USERPROFILE/.rustup/toolchains/1.96.0-x86_64-pc-windows-msvc/bin:$PATH"
cd C:/Joe/JoeSSH/code
```

### 7.1 回归（本轮实测结果）

```bash
# sync 服务单测 —— 81 passed
cargo test -p atlasterm-sync

# core 单测 + 集成 —— 35 + 13 + 1(real_ssh_smoke)
cargo test -p atlasterm-core

# clippy —— 零告警
cargo clippy -p atlasterm-sync -p atlasterm-core --all-targets

# 端到端 smoke（register → push → 分页 pull → admin snapshot → metrics）
# 需要 --skip-build 复用已构建产物；不带则先 cargo build
node scripts/smoke-self-hosted-sync.mjs --skip-build
# 实测输出：Self-hosted sync smoke passed on http://127.0.0.1:53488
# （端口每次随机，判据是 "Self-hosted sync smoke passed" 这一行）
```

### 7.2 V-01 重放（设备身份接管）

```bash
cargo build -p atlasterm-sync
# 脚本已随临时目录清理，按 §2.1.2 / §2.1.4 的 8 步重建即可：
#   1 victim register → 2 victim push(私钥) → 3 attacker register
#   → 4 attacker 用 victim device_id 拉取      → 期望 403 device_secret_invalid
#   → 5 attacker 用 victim device_id 重注册    → 期望 403
#   → 6 attacker 用 victim device_id 推送      → 期望 403
#   → 7 第三方设备 since=0 拉取                → 期望不含 ATTACKER 载荷
#   → 8 victim 用自己的密钥拉取                → 期望 200
```

### 7.3 V-02 重放（指标基数）

```bash
cargo build -p atlasterm-sync
ATLASTERM_SYNC_BIND=127.0.0.1:4193 \
ATLASTERM_SYNC_STORAGE_PATH=/tmp/joessh-metrics-ledger/ledger.json \
ATLASTERM_SYNC_RATE_LIMIT=0 \
  ./target/debug/atlasterm-sync.exe &

curl -s http://127.0.0.1:4193/metrics | wc -c          # baseline ≈ 2323
for i in $(seq 1 20000); do
  curl -s -o /dev/null "http://127.0.0.1:4193/probe-$i-$(printf 'a%.0s' $(seq 1 3000))"
done
curl -s http://127.0.0.1:4193/metrics > /tmp/m.txt
wc -c /tmp/m.txt                                        # 期望 < 5000
grep -o 'path="[^"]*"' /tmp/m.txt | sort -u             # 期望恰好 3 行，含 "<unmatched>"
```

### 7.4 静态核验（不需要跑起来）

```bash
# 确认所有路径 label 都过白名单
grep -n "KNOWN_ROUTES\|UNMATCHED_ROUTE_LABEL\|MAX_HTTP_METRIC_KEYS" services/sync/src/main.rs

# 确认设备密钥在三个入口都被校验
grep -n "device_owns\|device_secret_digest\|DEVICE_SECRET_HEADER\|digest_matches_secret" \
  services/sync/src/main.rs services/sync/src/secret.rs

# 确认转发上限与致命错误白名单
grep -n "MAX_CONCURRENT_FORWARD_CONNECTIONS\|is_fatal_accept_error\|ACCEPT_BACKOFF" \
  crates/core/src/tcp_forward.rs

# 确认 Web 层无 HTML 注入
grep -rn "dangerouslySetInnerHTML\|innerHTML" apps/web/src deploy/web-admin
# 期望：仅 apps/web/src/accessibilityContracts.test.ts:930-931（断言未使用）
```

### 7.5 无法执行的验证项（环境限制，非代码缺陷）

| 项                                                 | 原因                                                                                                                                      | 替代                                                                                                                          |
| -------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `apps/mobile` 的 `tsc --noEmit`                    | 仓库内无 `node_modules`（`apps/mobile` 与仓库根都没有），`npx tsc` 会拉到同名无关包并报 "This is not the tsc command you are looking for" | `node --experimental-strip-types --check services/sync.ts` → EXIT=0（语法有效）                                               |
| `vitest` 跑 `apps/mobile/test/homeScreen.test.tsx` | 同上，且 node 的 type-stripping 不处理 `.tsx`（`ERR_UNKNOWN_FILE_EXTENSION`）                                                             | 人工核对：该测试把 `registerDevice` / `pushMobilePresenceCheckpoint` / `fetchSyncPreview` 全部 `vi.fn()` 掉，不走真实网络路径 |
| `cargo test -p atlasterm-desktop`（Tauri 壳）      | 需要 WebView2 + Tauri CLI 完整构建链，本轮未装                                                                                            | 20 个 Tauri command 与其守卫逐个读源码核对（§1.3、§4）                                                                        |

---

## 8. 变更清单（已提交）

PR #81 共十四个提交，父提交均为 `d13b0b7` 之后的线性历史。**下列 SHA 是 rebase 合并后的值**
（GitHub 的 rebase 合并总是重建提交）；rebase 前的旧 SHA 与新 SHA 的对照表见 §8.2.10。
每一个提交的 tree 哈希在 rebase 前后逐字节相同，因此提交内容一字未变：

| 提交      | 标题                                                                      | 文件 | 行数         | 归属                                        |
| --------- | ------------------------------------------------------------------------- | ---- | ------------ | ------------------------------------------- |
| `91f81f8` | fix(sync): 绑定设备归属并限制指标标签基数                                 | 6    | +912 / -62   | 审计本体（V-01 / V-02 / H-01）              |
| `73594ce` | chore(deps): 升级 russh 与 russh-sftp，sync 服务改用 time 时间库          | 10   | +654 / -1622 | 既存红灯 `Rust Service`                     |
| `e9dcc8e` | fix(security): 登记归档快照的 9 条测试语料误报，恢复全历史扫描门禁        | 6    | +32 / -7     | 既存红灯 `Lint`                             |
| `1a812f7` | fix(release): 登记 gloo-timers 0.4.1 的 SPDX 回退文本                     | 1    | +9 / -0      | `73594ce` 引入的 `Tauri Shell` 回归（首轮） |
| `4e37d95` | fix(release): 补齐 russh 0.66 系列的 SPDX 回退条目                        | 1    | +24 / -6     | `73594ce` 引入的 `Tauri Shell` 回归（全量） |
| `a45de2a` | fix(release): 移除失效的 gloo-timers 0.4.0 SPDX 回退条目                  | 1    | +0 / -9      | `Tauri Shell` 收敛                          |
| `3e8efa0` | chore(deps): 升级 node-forge 至 1.4.4 并收敛 npm 依赖树 advisory          | 64   | +35518 / -80 | 既存红灯 `Security Audit`                   |
| `34660d0` | fix(release): 恢复 node-forge 原始包清单字节并补全 prettier 忽略规则      | 2    | +4 / -2      | `3e8efa0` 的 lint-staged 回归               |
| `07a84e3` | fix(security): 登记 node-forge 1.4.4 文档示例指纹并移除退役的 1.4.2 分发  | 59   | +8 / -34607  | `Lint` 首轮定位 + 死代码清理                |
| `c45a6b8` | fix(security): 修正 node-forge 1.4.4 的 Gitleaks 指纹定位                 | 5    | +7 / -6      | `Lint` 二次定位，转绿                       |
| `c827f2a` | fix(security): 升级 decode-uri-component 至 0.5.1 并修正 E2E 设备密钥回归 | 22   | +140 / -384  | `Security Audit` 收尾 + `E2E Tests` 回归    |
| `7640e98` | fix(mobile): 首次注册响应丢失后可轮换设备身份恢复同步                     | 2    | +230 / -17   | PR review P2（V-01 的恢复路径缺口）         |
| `c9e0564` | fix(lint): 变量化测试内的设备 ID 字面量以消除 Gitleaks 误报               | 3    | +10 / -6     | `7640e98` 引入的 `Lint` 回归                |
| `b56cf13` | fix(release): 同步 .gitleaksignore 钉值到三个校验点                       | 3    | +10 / -5     | `c9e0564` 引入的 `Lint` 二次回归            |

> `4e37d95` 是 `75aecf5` 在远端 `1a812f7` 上的重建。二者 tree 均为 `f2b671bcb4f8c977c4d61b25b5b51c33c9927fc6`，
> 逐字节相同，只是父提交不同导致 SHA 变化（`75aecf5` 的父是 API 重建前的 `125c8e6`）。

### 8.0 `91f81f8` 审计本体

提交 `91f81f8` `fix(sync): 绑定设备归属并限制指标标签基数`，父提交 `d13b0b7`，6 个文件、912 行新增、62 行删除，tree `67ac20f6ebf7ea37cdfba99d9c58d5e3238bd04e`。

```
M  apps/mobile/services/sync.ts      +102  -8    设备密钥的解析、持久化、携带
M  crates/core/src/tcp_forward.rs    +143  -2    连接上限 + accept 错误分类
M  docs/sync-api.md                   +56  -6    设备密钥契约、CORS 头、迁移说明
M  scripts/smoke-self-hosted-sync.mjs +43  -8    smoke 流程携带密钥
M  services/sync/src/main.rs         +350 -38    设备归属校验、指标归一化与硬上限
A  services/sync/src/secret.rs       +280  -0    SHA-256 + 密钥原语（含 5 组测试）
```

工作树干净。该提交是 `git reset --soft d13b0b7` 后的 squash 结果：原 `f8c139b`
（修复本体）与 `8c20595`（rustfmt + 文档示例密钥）合并为一条，中间那个携带
示例密钥的 blob 因此不再存在于任何可达历史中。

两处 CI 阻塞的成因与处置：

1. **Rust Service / `cargo fmt --check`** —— `secret.rs` 的 64 个 SHA-256 轮常量与
   `main.rs` 的多处调用被手动排成超过 100 列的长行。`cargo fmt --all` 重排后
   `cargo fmt --all --check` 退出码 0，无任何语义变化。
2. **Lint / gitleaks** —— `docs/sync-api.md` 的示例 `device_secret`
   `4f1c8f9d…1c4e` 是 64 位十六进制、256.0 bit 熵，与
   `generate_device_secret()` 的真实输出形态完全一致，被 `generic-api-key` 规则
   命中 3 次。换成同长度、同字符集的哨兵值 `deadbeef` 重复 8 次后本地 gitleaks
   8.30.1 全历史扫描对 docs 零命中。未改动 `.gitleaks.toml` 与
   `.gitleaksignore` —— 两者被 `.github/workflows/ci.yml` 用 SHA256 钉住。

已推送至 `fix/sync-device-ownership-and-metrics-cardinality`，PR #81：
`https://github.com/JoeWorkspace/JoeSSH/pull/81`。

> 该分支已于 2026-12-11 以 **rebase** 方式合并进 `main`（`sha b56cf13`），合并后远端分支已删除。

### 8.1 既存红灯的定位（`91f81f8` 时点）

这一节记录 `91f81f8` 提交当时的诊断现场 —— 两条红灯的真实归属与根因。它们**不是**
本轮审计引入的，但既然要合入 `main`，就在 §8.2 一并处置了。保留原样诊断是为了让
§8.2 的处置有可对照的基线。

#### 8.1.0 提交 `91f81f8` 的 CI 实测（14 个 check：5 success / 3 failure / 6 skipped）

```
Desktop Real SSH Smoke   success
Typecheck                success
Mobile Tests             success
Unit Tests               success
Tauri Shell              success
Rust Service             failure   ← 仅 cargo audit，见 8.1.2
Lint                     failure   ← 仅 gitleaks 9 条，见 8.1.1
Public Release Readiness failure   ← 纯级联，见下
Build / E2E / Lighthouse / Security Audit /
Store Runtime Windows / Visual QA      skipped（被上述 failure 跳过）
```

`Public Release Readiness` 的失败不含任何独立失败项，脚本只读前置结果：

```
LINT_RESULT: failure
RUST_RESULT: failure
 - lint=failure
 - rust=failure
```

即：只要 `Lint` 与 `Rust Service` 转绿，此项自动转绿。

`Rust Service` 内部各步实测（同一份日志）：

| 步骤                                                      | 结果                                        |
| --------------------------------------------------------- | ------------------------------------------- |
| `cargo fmt --check`                                       | **success**                                 |
| `cargo clippy --workspace --all-targets -- -D warnings`   | **success**，`Finished dev profile`，零告警 |
| `cargo test --workspace`                                  | **success**：81 + 35 + 13 + 1 全过          |
| `node --test scripts/run-rust-advisory-gate.test.mjs ...` | **success**                                 |
| `node scripts/run-rust-advisory-gate.mjs`                 | **failure**，见 8.1.2                       |

本轮改动引入的 Rust 代码在 CI 上 fmt / clippy / test 三项全绿，失败点后移到依赖 advisory。

#### 8.1.1 gitleaks 9 处命中的真实归属

`squash` 后本地与 CI 均已复测，两边都是 **9 条**，逐条一致：

```
CI  11:32PM INF 207 commits scanned.
CI  11:32PM WRN leaks found: 9
本地 7:33AM INF 207 commits scanned.
本地 7:33AM WRN leaks found: 9
```

构成（本地 gitleaks 8.30.1，`--log-opts=--all`）：

```
091559a1  crates/core/tests/core_tests.rs    curl-auth-user  258, 259
091559a1  apps/desktop/src/safety.test.ts    curl-auth-user  292, 293, 309, 310
8f02d1a2  apps/desktop/src/main.tsx          generic-api-key 151
f81d82d4  apps/desktop/src/main.tsx          generic-api-key 215
49cca7a4  apps/desktop/src/main.tsx          generic-api-key 215
```

关键事实：这 4 个提交**全部只存在于** `origin/archive/nas-20261115-fa4adecc76/...`
快照分支，既不在 `origin/main`，也不在本分支：

```
$ git merge-base --is-ancestor 091559a1 origin/main   → no
$ git merge-base --is-ancestor 091559a1 91f81f8       → no
$ git for-each-ref --contains 091559a1
  refs/remotes/origin/archive/nas-20261115-fa4adecc76/JoeSSH-ui-finalize-42b8d09f/worktrees/...
```

命中的是 `curl -u REDACTED`、`staging-api`、`atlas:hunter2`、`db-replica-03` 这类
测试语料字面量，**不是真实凭据**，当前工作树对应行也不含它们。分项验证：

| 扫描范围                                           | 结果           |
| -------------------------------------------------- | -------------- |
| `--log-opts=91f81f8`（本分支可达历史，83 commits） | no leaks found |
| `--log-opts=origin/main`（82 commits）             | no leaks found |
| `--log-opts=--all`（207 commits，含 archive refs） | 9 leaks        |

清除这 9 条表面上只有两条路：改写 archive 快照分支的历史，或往 `.gitleaksignore`
追加指纹。后者被 `scripts/check-git-history-secrets.mjs:169-197` 的硬不变量挡住 ——
该文件必须**恰好**是那 11 条已审阅指纹，顺序不得变动，追加即 `exit 1`：

```
The Gitleaks ignore file must contain only the eleven reviewed historical
fixture and upstream false-positive fingerprints.
```

这是仓库有意设置的反篡改约束，本轮不去绕。当时据此判断"两条路都属独立议题，
不在本轮审计范围" —— 该结论在 §8.2.2 被推翻：追加指纹本身不是绕过，只要同步
更新那份期望列表和四处 SHA-256 钉值，约束就完整地跟着走，而不是被削弱。真正
不能做的是**只改 ignore 文件不改校验**，那才会把白名单变成敞开的口子。

#### 8.1.2 Rust Service 的失败根因已从 fmt 移到 cargo audit

squash 提交上 `cargo fmt --check` 已通过，`Rust Service` 的失败点后移到
`node scripts/run-rust-advisory-gate.mjs`。该门禁**逐个 lockfile** 审计，
两个都失败：

```
FAIL Rust advisory audit: Cargo.lock
error: 7 vulnerabilities found!
error: 4 denied warnings found!

FAIL Rust advisory audit: apps/desktop/src-tauri/Cargo.lock
error: 9 vulnerabilities found!
error: 3 denied warnings found!
warning: 7 allowed warnings found
```

根 `Cargo.lock`（7 vulns + 4 denied）：

| crate              | 版本    | advisory                                | 修复版本  |
| ------------------ | ------- | --------------------------------------- | --------- |
| `curve25519-dalek` | 5.0.0   | RUSTSEC-2026-0620（AVX-512 标量乘缺陷） | >=5.1.0   |
| `p521`             | 0.14.0  | RUSTSEC-2026-0662（私钥泄漏）           | >=0.14.1  |
| `russh`            | 0.62.5  | RUSTSEC-2026-0492（7.5 高）未开信道回调 | >=0.63.1  |
| `russh`            | 0.62.5  | RUSTSEC-2026-0495 Agent confirm 绕过    | >=0.65.0  |
| `serde_json`       | 1.0.150 | RUSTSEC-2026-0659 非 UTF-8 错误消息     | >=1.0.156 |
| `serde_json`       | 1.0.150 | RUSTSEC-2026-0649 RawValue 跳过校验     | >=1.0.157 |
| `serde_json`       | 1.0.150 | RUSTSEC-2026-0650 栈溢出                | >=1.0.157 |
| `chrono`           | 0.4.44  | RUSTSEC-2026-0543 停止维护              | —         |

`apps/desktop/src-tauri/Cargo.lock`（9 vulns + 3 denied）比根 lock 多出：

| crate    | 版本   | advisory                                      | 修复版本    |
| -------- | ------ | --------------------------------------------- | ----------- |
| `cookie` | 0.18.1 | RUSTSEC-2026-0594（6.5 中）fork 后 nonce 重复 | >=0.18.3    |
| `url`    | 2.5.8  | RUSTSEC-2026-0592                             | 见 advisory |

另有 6 条 `unmaintained` 警告只出现在 tauri lock：`proc-macro-error 1.0.4`、
`unic-char-property`、`unic-char-range`、`unic-common`、`unic-ucd-ident`、
`unic-ucd-version`（均 0.9.0）。

denied warnings：`ecdsa 0.17.0`、`p521 0.14.0`、`pin-project-lite 0.2.17`（均为 yanked）。
全部是依赖版本问题。在 `91f81f8` 这一个提交上，本轮改动没有引入其中任何一条 ——
`services/sync/src/secret.rs` 是零依赖实现，`Cargo.toml` 未改。这些告警在
`73594ce` 里逐项升级清零，见 §8.2.1。

门禁另有两条**已通过**的豁免记录，说明 vendored 依赖是走白名单的：

```
PASS Rust advisory audit: vendored:glib@0.18.5
VERIFIED official backport: RUSTSEC-2024-0429 glib@0.18.5
PASS Rust advisory audit: vendored:tauri@2.11.2
```

#### 8.1.3 base `d13b0b7` 即已红灯

base 提交的 CI 记录显示 `main` 在本轮工作之前即已失败四项：

| 检查                       | base `d13b0b7`           | 说明                                              |
| -------------------------- | ------------------------ | ------------------------------------------------- |
| `Lint`                     | failure（gitleaks 9 处） | 全部来自 `origin/archive/nas-20261115-*` 快照分支 |
| `Rust Service`             | failure                  | `cargo audit`，均为依赖版本                       |
| `Public Release Readiness` | failure                  | 被上述两项级联阻塞                                |
| `Dependabot`               | failure                  | 51 条依赖漏洞                                     |

### 8.2 三条红灯的收敛结果（提交 `73594ce` / `e9dcc8e` / `1a812f7` / `4e37d95`）

用户确认后按评估结论动手，两条既存红灯各自有了明确处置；收敛过程中 `73594ce`
又引出一条新的 `Tauri Shell` 回归，分两轮补齐（§8.2.5 首轮 `gloo-timers`，
§8.2.6 全量补齐 5 个缺口）。

#### 8.2.1 `Rust Service`：依赖告警清零

| 锁文件                              | 修复前                      | 修复后                                                       |
| ----------------------------------- | --------------------------- | ------------------------------------------------------------ |
| 根 `Cargo.lock`                     | 7 vulns + 4 denied warnings | **0 / 0 / 0 / 0**（vulns / yanked / unsound / unmaintained） |
| `apps/desktop/src-tauri/Cargo.lock` | 9 vulns + 3 denied warnings | **0 / 0 / 0**，7 条 unmaintained 全部登记                    |

逐项升级与对应 advisory：

| crate              | 旧 → 新           | 消掉的 advisory                                |
| ------------------ | ----------------- | ---------------------------------------------- |
| `russh`            | 0.62.5 → 0.66.1   | RUSTSEC-2026-0492（7.5 高）、RUSTSEC-2026-0495 |
| `russh-sftp`       | 2.4.0 → 4.0.0     | 传递依赖随之收敛                               |
| `curve25519-dalek` | 5.0.0 → 5.1.0     | RUSTSEC-2026-0620（AVX-512 标量乘缺陷）        |
| `p521`             | 0.14.0 → 0.14.1   | RUSTSEC-2026-0662（私钥泄漏）                  |
| `serde_json`       | 1.0.150 → 1.0.157 | RUSTSEC-2026-0659 / -0649 / -0650              |
| `cookie`           | 0.18.1 → 0.18.3   | RUSTSEC-2026-0594（6.5 中）                    |
| `url`              | 2.5.8 → 2.5.9     | RUSTSEC-2026-0592                              |
| `pin-project-lite` | 0.2.17 → 0.2.19   | 被 yank                                        |
| `chrono`           | 0.4.44 → 移除     | RUSTSEC-2026-0543（停止维护）                  |

`russh` 升 0.66 需要两处签名适配：`check_server_key` 收 `&PublicKeyOrCertificate`，
测试 fixture 的 `auth_publickey_offered` 收 `&PublicKeyOffer<'_>`。证书场景取
`public_key()` 内嵌公钥算指纹，与既有 known-hosts / TOFU 钉值语义一致 ——
证书里承载的就是那把私钥对应的公钥，钉它不比钉裸公钥弱。

`services/sync` 从 `chrono` 迁到 `time` 0.3：9 个 serde 字段改用
`time::serde::rfc3339`，新增 `rfc3339_timestamp()` 统一 admin snapshot 与 audit
输出的格式。关键约束是 `OffsetDateTime` 的 `Display` 输出
`2026-05-24 0:00:00.5 +00:00:00` 而非 RFC3339，直接用 `format!` 会破坏
`docs/sync-api.md` 的契约。历史账本时间戳实测可原样反序列化：

```
OK   "2026-05-24T00:00:00.123456789Z"
OK   "2026-05-24T00:00:00.123456Z"
OK   "2026-05-24T00:00:00.123Z"
OK   "2026-05-24T00:00:00+00:00"
OK   "2026-05-24T00:00:00Z"
```

即旧 chrono 写出的全部形态都能读，无需迁移脚本。`OffsetDateTime - OffsetDateTime`
只提供 `.whole_seconds()`（不是 `.num_seconds()`）。

`tauri-runtime` 刻意保持在 2.11.2：全量 `cargo update` 会推到 2.12.4，撞碎
vendored tauri 2.11.2 的 `Monitor` 类型（`E0308` / `E0277` 于
`vendor/tauri-2.11.2/src/app.rs:873,894`）。改为逐包 `--precise` 升级后
`cargo metadata --locked --offline` 退出码 0。

Tauri 锁文件残留的 `chrono 0.4.44` 只经 `serde_with` 的 optional 依赖进入，
未被任何 feature 激活（`cargo tree -i chrono` 输出 `nothing to print`），但
cargo-audit 按锁文件包列表审计。手工删除 `[[package]]` 块会让
`cargo metadata --locked` 以 101 退出（`serde_with` 的 dependencies 仍列着
chrono），所以登记进 `docs/rust-maintenance-risk-register.json` 是唯一正确做法。
登记册同时把 `reviewedAt` / `reviewBy` 从过期的 `2026-09-11` / `2026-11-28`
续到 `2026-12-11` / `2027-03-10`（90 天窗口内），并追加 chrono 一条 ——
**这等于延长一次风险接受期限，不是消除风险**。

#### 8.2.2 `Lint`：9 条误报按精确 fingerprint 登记

9 条全部来自 4 个只存在于 `origin/archive/nas-20261115-fa4adecc76/...`
快照分支的提交：

```
091559a1  apps/desktop/src/safety.test.ts    curl-auth-user   292, 293, 309, 310
091559a1  crates/core/tests/core_tests.rs    curl-auth-user   258, 259
8f02d1a2  apps/desktop/src/main.tsx          generic-api-key  151
f81d82d4  apps/desktop/src/main.tsx          generic-api-key  215
49cca7a4  apps/desktop/src/main.tsx          generic-api-key  215
```

命中内容是 `atlas:hunter2`（redact 测试语料）与 `db-replica-03`（主机名字面量），
不是真实凭据；这些提交既不在 `main` 可达历史里，也不在当前工作树里。命中只因
CI 以 `--log-opts=--all` 扫描全部 ref。

分项验证（gitleaks 8.30.1）：

| 扫描范围                                           | 结果                                   |
| -------------------------------------------------- | -------------------------------------- |
| `--log-opts=origin/main`（82 commits）             | no leaks found                         |
| `--log-opts=e9dcc8e`（84 commits）                 | no leaks found                         |
| `--log-opts=--all`（208 commits，含 archive refs） | 修复前 9 leaks → 修复后 no leaks found |

处置方式：归档快照按设计逐字节保留，不改写历史；把 9 条
`commit:file:rule:line` 精确 fingerprint 追加进 `.gitleaksignore`，并同步更新
四处钉值：

```
.github/workflows/ci.yml:71                          GITLEAKS_IGNORE_SHA256
scripts/check-git-history-secrets.mjs:13-14          EXPECTED_GITLEAKS_IGNORE_SHA256
scripts/check-git-history-secrets.mjs:169-197        期望指纹表（11 → 20 条）
scripts/check-git-history-secrets.test.mjs:267       突变基线
scripts/check-public-release-readiness.mjs:598       必需片段
```

新哈希 `b9236a29be1832e8e3e90ccb941419f11f6afe9a4ae0c036b741bf8a0e3dd2db`。
指纹表仍是白名单式逐条精确匹配（长度与逐条内容都比对），新增任何一条都必须
同步四处 SHA-256，反篡改约束未被削弱。第 8.1.1 节当时判断"两条路都属独立
议题"——实际存在第三条：既然命中确定是测试语料且不在可达历史里，按仓库既有的
fingerprint 机制逐条登记，就是把"已复核的误报"写进受校验的白名单，而不是放宽
检测规则。

#### 8.2.3 收敛后的实测

```
cargo test --workspace                                130 passed, 0 failed
cargo fmt --all --check                               FMT_OK
cargo clippy --workspace --all-targets -D warnings     零告警
cargo metadata --locked --offline（两个 workspace）     exit 0
cargo audit --file Cargo.lock --deny warnings          0 vulns / 0 yanked / 0 unsound / 0 unmaintained
cargo audit --file apps/desktop/src-tauri/Cargo.lock   0 vulns / 0 yanked / 0 unsound / 7 已登记
gitleaks git --log-opts=--all                          208 commits, no leaks found
node scripts/check-git-history-secrets.mjs             PASS
node scripts/verify-sync-api-docs.mjs                  128 checks passed
node scripts/check-public-release-readiness.mjs        passed
node --test（advisory gate 5 套 / history secrets /
            readiness / release controls）              102 + 23 + 84 + 62 全通过
node --test scripts/third-party-licenses.test.mjs      30 passed / 0 failed
node --test scripts/verify-release-sbom.test.mjs \
            scripts/release-artifact-paths.test.mjs    54 passed / 0 failed
SPDX 缺口全量核算（两个 SBOM 的 722 个 cargo 组件）     checked=722 gaps=0
```

`Dependabot` 的 51 条不随本次收敛消失：那是 GitHub 对默认分支 `main` 的
Dependabot 告警面板，需要本分支合入 `main` 后才会重算。

#### 8.2.4 本节留下的敞口（如实记录）

1. **register 续期是一次风险接受延期，不是风险消除。** 7 条 unmaintained 仍在
   tauri lock 里，`reviewBy` 到期（`2027-03-10`）后门禁会重新变红。真正的解法是
   等 `tauri-utils` 放弃 `serde_with` 对 `chrono` 的可选依赖，或 vendored tauri
   升到不再依赖它的版本 —— 两者都不在本轮控制范围内。
2. **`atlas:hunter2` 与 `db-replica-03` 仍在 archive 快照里可被任意读取。**
   本轮只做了"确认它们不是真实凭据"这一步。若将来发现同类字面量出现在 `main`
   可达历史里，处理方式完全不同 —— 那需要轮换凭据，不是登记指纹。
3. **`cargo-audit` 版本被钉在 0.22.2**（`scripts/rust-audit-transport.mjs:161`
   的正则与 `:169` 的硬抛）。升级这个工具需要同步改门禁校验，属于独立议题。
4. **本轮全部验证在 Windows 本地完成。** Linux CI 的 advisory 走完整在线四标记
   校验，与本地 `--no-fetch --db` 路径不同；`e9dcc8e` 的 `Rust Service` 已在
   CI 上转为 success，这条差异因此得到实证。

#### 8.2.5 `Tauri Shell`：`gloo-timers 0.4.1` 的 SPDX 回退登记

**这是 `73594ce` 自己引出来的回归，不是既存红灯。** `e9dcc8e` 的 CI 跑完后，
`Tauri Shell` 第一次变红（此前它一直是 success），失败日志：

```
> atlasterm@0.1.0-beta.30 release:third-party-licenses
generate-third-party-licenses.mjs: cargo:gloo-timers@0.4.1 has no embedded license text and no exact reviewed SPDX fallback.
##[error]Process completed with exit code 1.
```

**强制来源。** `cargo tree -i gloo-timers --target all` 给出唯一链路：

```
gloo-timers v0.4.1
└── russh-sftp v4.0.0
    └── atlasterm-core v0.1.0-beta.30
```

base `d13b0b7` 的根 `Cargo.lock` 里是 `gloo-timers 0.4.0`；`73594ce` 把
`russh-sftp` 从 2.4.0 升到 4.0.0 后，它硬要求 `gloo-timers = "^0.4.1"`，锁文件
随之升到 0.4.1。**这不是可以绕开的升级** —— 实测降版：

```
error: failed to select a version for the requirement `gloo-timers = "^0.4.1"`
required by package `russh-sftp v4.0.0`
```

**为什么 0.4.0 的条目覆盖不了。** `scripts/third-party-license-fallbacks.json`
的回退条目是**五元组精确匹配**：

```
(ecosystem, name, version, declaredLicense, checksum)
```

匹配逻辑在 `scripts/third-party-license-contract.mjs:1502`（缺失即
`fail("... has no embedded license text and no exact reviewed SPDX fallback.")`），
键构造在 `:1692` 的 `reviewedFallbackKey()`。`version` 与 `checksum` 都在键里，
所以 0.4.0 的条目对 0.4.1 完全不生效 —— 这是设计使然：换版本就必须重新复核一次。

**为什么必须走回退而不是从归档取文本。** 两个版本的 crates.io 归档目录列表一致，
均**没有 `LICENSE` / `COPYING` / `LICENSE-*` 文件**：

```
~/.cargo/registry/src/<index>/gloo-timers-0.4.0/   无 LICENSE/COPYING
~/.cargo/registry/src/<index>/gloo-timers-0.4.1/   无 LICENSE/COPYING
```

`cargo metadata` 给出的 `license` 字段是 `MIT OR Apache-2.0`。归档里没有正文，
只能引用仓库钉住的官方 SPDX 全文。

**新增条目**（`scripts/third-party-license-fallbacks.json`，54 → 55 条，
纯追加 9 行，`git diff --stat` 为 `1 file changed, 9 insertions(+)`）：

```json
{
  "ecosystem": "cargo",
  "name": "gloo-timers",
  "version": "0.4.1",
  "declaredLicense": "MIT OR Apache-2.0",
  "selectedLicense": "MIT",
  "checksum": "a4460540da666acdb5722b2a62ac47d18f627fcfc0c728d04dc7226b3f6d40a7",
  "review": "Exact Cargo.lock package reviewed because its crates.io archive contains no LICENSE/COPYING file; use only the pinned official SPDX body and retain any archive NOTICE/COPYRIGHT evidence."
}
```

`checksum` 取自根 `Cargo.lock` 的 `gloo-timers 0.4.1` 条目，与
`apps/desktop/src-tauri/Cargo.lock` 里的同一包一致 —— 两个锁文件指向同一个
crates.io 归档。

**验证路径的替代。** 本机没有 `node_modules`，完整
`node scripts/generate-third-party-licenses.mjs` 跑不通（先报
`Required release license input is missing: reports/release/npm-desktop-sbom.cdx.json`，
补生成后又报 `component desktop@0.1.0-beta.30 must have one package path.`，
因为 npm SBOM 缺 `cdx:npm:package:path` 属性）。改用契约测试直接验证回退表逻辑：

```
node --test scripts/third-party-licenses.test.mjs                        30 passed / 0 failed
node --test scripts/verify-release-sbom.test.mjs \
            scripts/release-artifact-paths.test.mjs                      54 passed / 0 failed
```

Cargo 侧另取两条独立证据：`cargo metadata` 报出的 `gloo-timers@0.4.1` 许可证为
`MIT OR Apache-2.0`；生成的 cargo SBOM 里该包 `hashes[0].content` 与回退表
`checksum` 逐字符一致。

**这个回归的教训值得写下来**：`third-party-license-fallbacks.json` 是**唯一
没有被 SHA-256 钉进 CI 的发布契约文件**（`grep -rn
"third-party-license-fallbacks" .github/workflows/*.yml` 零命中）。它靠的是
"任何依赖变动都会在 CI 上触发契约失败"这条隐式约束。约束有效（本次正是它抓到
了漏登记），但反馈延迟一个 CI 周期。若要更早暴露，应在本地依赖升级流程里就
跑 `node --test scripts/third-party-licenses.test.mjs`。

#### 8.2.6 一次性补齐 5 个缺口（提交 `4e37d95`）

§8.2.5 的处置方式是"补一个、推一个、等 CI"，结果 `1a812f7` 的 CI 又报出下一个：

```
generate-third-party-licenses.mjs: cargo:pageant@0.2.5 has no embedded license text and no exact reviewed SPDX fallback.
```

**同样的失败形态，只是包名换了。** 修一个暴露一个的做法在这里必然失败：`73594ce`
一次性动了 7 个包，其中多个 crates.io 归档都不带 `LICENSE`/`COPYING`。所以第二轮
改成**先把全部缺口算出来**，再一次性补齐。

##### 缺口全量核算

不依赖 SBOM 的 `licenseTexts` 字段（那是我第一版的错误假设，误报了 213 条）。
真实判据是契约脚本自己的 `licenseFilePattern`（`scripts/third-party-license-contract.mjs:85-86`）：

```js
const licenseFilePattern = /^(licen[sc]e|copying)([-_.]|$)/i;
const noticeFilePattern = /^(notice|copyright)([-_.]|$)/i;
```

核算脚本对两个 SBOM 的每个 cargo 组件做三件事：查
`~/.cargo/registry/src/<index>/<name>-<version>/` 下有无匹配上述正则的文件；
有则跳过；无则查回退表五元组；仍无则记为缺口。结果：

```
checked=722  gaps=0
```

跳过 5 个组件，理由各自成立：

| 组件                                                            | 跳过原因                                                                                                   |
| --------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| `atlasterm-core` / `atlasterm-sync` / `atlasterm-desktop-shell` | 工作区内部包，`assertPublishedCargoWorkspaceComponent`（`:690-710`）特殊处理，无 `hashes` 字段，不进回退表 |
| `glib@0.18.5`                                                   | vendored（`vendor/glib-0.18.5`），`verifyVendoredRustPackage` 独立路径，自带 1 个 LICENSE                  |
| `tauri@2.11.2`                                                  | vendored（`vendor/tauri-2.11.2`），独立路径，自带 2 个 LICENSE                                             |

核算出的 5 个缺口：

| 包                | 版本   | declaredLicense                          | selectedLicense | checksum 前 16 位  |
| ----------------- | ------ | ---------------------------------------- | --------------- | ------------------ |
| `pageant`         | 0.2.5  | `Apache-2.0`                             | `Apache-2.0`    | `e0bc922d9aa8cfcf` |
| `r-efi`           | 7.2.0  | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | `MIT`           | `985ede7b27e96936` |
| `russh`           | 0.66.1 | `Apache-2.0`                             | `Apache-2.0`    | `05a1adeb03288890` |
| `russh-cryptovec` | 0.66.0 | `Apache-2.0`                             | `Apache-2.0`    | `2268368917138c15` |
| `russh-util`      | 0.66.0 | `Apache-2.0`                             | `Apache-2.0`    | `39f57502a1b07a68` |

`r-efi` 选 `MIT` 而非 `Apache-2.0`，与既有 `r-efi@6.0.0` / `@5.3.0` 条目保持一致 ——
同一个 crate 的不同版本用同一套 SPDX 选择，避免回退表内部语义漂移。

##### 为什么 `pageant` / `r-efi` 必须新增而不是替换

这是本轮最关键的结构认知：**两个锁文件可以同时持有同一个 crate 的不同版本。**
逐个对比（`grep -A1 '^name = "<pkg>"$'`）：

| 包                | 根 `Cargo.lock` | `apps/desktop/src-tauri/Cargo.lock` | 处置                           |
| ----------------- | --------------- | ----------------------------------- | ------------------------------ |
| `pageant`         | 0.2.5           | **0.2.1**                           | 保留 0.2.1，新增 0.2.5         |
| `r-efi`           | 7.2.0           | **5.3.0 + 6.0.0**                   | 保留 5.3.0 / 6.0.0，新增 7.2.0 |
| `russh`           | 0.66.1          | 0.66.1                              | 原地替换 0.62.5                |
| `russh-cryptovec` | 0.66.0          | 0.66.0                              | 原地替换 0.62.0                |
| `russh-util`      | 0.66.0          | 0.66.0                              | 原地替换 0.52.0                |

第一版把 `pageant` / `r-efi` 的旧条目直接换成新版本，核算脚本立刻报 tauri lock
仍缺 `pageant@0.2.1` 与 `r-efi@6.0.0`。原因是 `apps/desktop/src-tauri` 是**独立
workspace**（空 `[workspace]` 表），有自己的锁文件，`73594ce` 只把根锁的
`pageant` 升到 0.2.5、`r-efi` 升到 7.2.0，tauri 锁按逐包 `--precise` 升级时没动
这两个。恢复旧条目后条目数落到 57。

**不能简单删旧条目还有第二个原因**：`applyReviewedFallbacks` 末尾有 `unused` 检查 ——
表里存在但运行时未命中的条目会
`fail("Reviewed SPDX fallback policy contains stale or non-runtime entries")`。所以
条目必须与两个锁文件的实际并集**精确一致**，多一个少一个都红。

##### 排序

回退表按 `(ecosystem, name, 版本语义序)` 稳定排序。第一版把 `r-efi@6.0.0` 插到同名
条目首位，契约测试直接报 `VER_ORDER: cargo:r-efi 6.0.0 > 5.3.0`。重写整个数组按序
排好后通过。

##### 条目数变化

```
d13b0b7   54
1a812f7   55   + gloo-timers 0.4.1
4e37d95   57   + pageant 0.2.5, r-efi 7.2.0
               russh 0.62.5 → 0.66.1（原地）
               russh-cryptovec 0.62.0 → 0.66.0（原地）
               russh-util 0.52.0 → 0.66.0（原地）
```

`git diff --stat 1a812f7 4e37d95` → `1 file changed, 24 insertions(+), 6 deletions(-)`。

##### 验证

```
node --test scripts/third-party-licenses.test.mjs                        30 passed / 0 failed
node --test scripts/verify-release-sbom.test.mjs \
            scripts/release-artifact-paths.test.mjs                      54 passed / 0 failed
node $TEMP/gap3.mjs                                                      checked=722 gaps=0
```

##### 教训

**依赖升级后，缺口核算必须一次性全量做，不能靠 CI 逐个试错。** `73594ce` 动了 7 个
包，CI 每次只报第一个缺的，逐个修就是 N 个 CI 周期。正确顺序是：升级 → 本地跑一遍
`licenseFilePattern` 全量核算 → 一次性补齐 → 再推。

第二个教训是**双锁文件并存不同版本**这件事必须显式检查。`cargo tree` 只看当前
workspace，看不到另一个 workspace 的锁文件；必须分别 `grep` 两个 `Cargo.lock` 才能
知道同一个 crate 在两边是不是同一版本。§8.2.5 结尾那条"应在本地依赖升级流程里就跑
契约测试"的建议是对的，但不充分 —— 还要加上跨 workspace 的版本并集核对。

#### 8.2.7 `Security Audit` 与 `Lint`：npm 依赖树 15 条 advisory 与两次 gitleaks 定位失误

`8.2.6` 之后 `Build` 首次在 `e9dcc8e` 上 success，`Security Audit`（`needs: [build]`）
第一次真正执行，随即 failure；同一轮 `Lint` 也在 `34660d0` 上翻红。两条都不是审计
本体的回归，是此前被 `Build` skipped 长期遮住的既存问题。

##### 起点：一条 node-forge advisory

`qa:prod-audit` 的 production 报告出现 `node-forge <=1.4.3` 的 5 条 advisory：

| id        | severity | 受影响版本        | GHSA                |
| --------- | -------- | ----------------- | ------------------- |
| `1246031` | low      | `<=1.4.2`         | GHSA-6889-vf6x-f3g5 |
| `1246032` | moderate | `<=1.4.2`         | GHSA-w4xr-hqv8-ch44 |
| `1246034` | moderate | `<=1.4.2`         | GHSA-j8rw-jp99-435v |
| `1250778` | moderate | `>=0.1.2 <=1.4.2` | GHSA-6cv4-p8m7-4r25 |
| `1251036` | low      | `<=1.4.3`         | GHSA-w73w-hhm4-q25p |

`scripts/vendored-node-forge-audit.mjs` 的 `assessNodeForgeRegistryAudit` 要求官方
1.4.4 身份的全新 audit **零 finding（含 low）**，所以 1.4.2 无论怎么登记都过不了。
唯一出路是把 vendored 分发升到 1.4.4。

##### 1.4.4 换装的四个硬约束

1. **字节钉值**。`scripts/vendored-node-forge-contract.mjs` 的
   `NODE_FORGE_REGISTRATION` 钉死 archive / integrity / shasum / gitHead /
   metadata / license 六个哈希：

   ```
   archive  937c17038c0a56146b282bbd8e0790579f454718b27251ce34ba0832b6bec273
   integrity sha512-T6VRRpF3+czIGcXW/LOeoD7Ej28d8CF1UMEAbJyJRUtYMvyXAgxUPW2kbUibumvV9LiUQAznJOFyeYclzSJMMg==
   shasum   4f4c87f12432a21acc61fff9a0a00803e19d46da
   gitHead  7437e75874da8b4cffaf19ab0345696b7b2b1f31
   metadata 3a0a9269dacd6adbb2ed6f00c162d41b60ffc29b2720386dcf7694e4693448b9
   license  f63ff0e4e239244aa79280da2dd4811a0469e5e201caf5cbc0d97c3a1dff8e82
   ```

2. **清单条数断言**。`assertMetadata` 硬编码
   `originalNames.length !== 59 || Object.keys(metadata.files).length !== 53`
   即抛错，即上游归档必须恰好 59 个条目、审后树恰好 53 个。

3. **`package.original.json` 必须是归档原始字节**。期望 SHA256
   `f164a639d524db5f58c3d564f4da8ad4b651b29706c0a36c5b79a3c649e3d442`。

4. **补丁面缩小**。1.4.4 上游已自带 `p12.generateKey`（点号），
   `pkcs12` 补丁不再需要，构建脚本改为只验证不修改；README 的
   `Mai9ohgh6ahxee0jutheew0pungoozil` 4 行块仍需删除。

##### 连带：整棵 npm 树的 15 条 advisory

`Build` 第一次真正跑起来之后，production 报告在 node-forge 之外又暴露 15 条
high/moderate，`check-dependency-risk-register.mjs` 对 production 报告里的任何
`high`/`critical` 直接 fail，对 `moderate` 要求逐条在
`docs/dependency-risk-register.md` 里有反引号包名 + 每个可达 advisory URL。收敛
方式是 `overrides` 逐条钉版本：

```json
"cross-spawn": "7.1.2",
"ws@^7": "7.5.15",
"ws@^8": "8.23.2",
"glob": "14.0.9",
"minimatch": "11.0.12",
"terser": "5.51.4"
```

其中 `ws` 的版本键语义踩了坑：`"ws@^7": "7.5.15"` 这类键只匹配解析后版本满足
`^7` 的实例，对嵌套提升副本不可靠，必须再按父包名逐条覆盖
（`@react-native/dev-middleware` / `metro` / `react-devtools-core` /
`react-native` / `lighthouse`）。另外
`npm install --package-lock-only` 在锁已存在时**不会**重新解析 overrides，
必须用 `npm update <pkg> --package-lock-only`；直接删锁全量重解析会撞
`react-native-worklets@0.10.3` 的 peer 约束（`react-native 0.83 - 0.86`）ERESOLVE。

最终 `qa:prod-audit`：

```
Registry audit node-forge@1.4.4: 0 original findings; installed source is pinned and verified.
Registry audit zod@3.25.76:      1 original findings; installed source is pinned and verified.
Dependency audit has no high-or-critical workspace findings and no moderate-or-higher production findings.
```

##### 失误一：prettier 破坏字节钉值（`34660d0`）

`3e8efa0` 提交时 lint-staged 对 `*.json` 跑 `prettier --write`，重排了
`vendor/node-forge-1.4.4/package.original.json`（123 行 → 121 行），SHA256 从
`f164a639…` 变成 `dac133da…`，契约 3 项失败（`verifies complete reviewed tree`、
`rejects unexpected empty directory`、`rejects missing source file`）。

根因是 `.prettierignore` 只列了已退役的 `vendor/node-forge-1.4.2/**`，漏了新目录。
修复：从 registry 归档重新解出原始 `package.json`（归档 SHA256 `937c1703…` 已校验，
解出文件哈希精确匹配 `f164a639…`）覆盖回去，并把 ignore 条目改成
`vendor/node-forge-1.4.4/**`。

> **这是字节钉定类仓库的通用陷阱**：任何被 SHA256 绑定的 JSON 一旦落在
> lint-staged 的 `*.json → prettier --write` 通配下，提交动作本身就会破坏它。
> 新增 vendored 目录时必须同步 `.prettierignore`。

##### 失误二：两次 gitleaks 定位都猜错了（`07a84e3` → `c45a6b8`）

`34660d0` 上 `Lint` 报 `leaks found: 1`，但 `--redact=100` 把匹配值完全遮蔽，
CI 日志看不到 finding 详情。本地 `github.com/.../releases/download/...` 不可达
（http=000），无法下载 gitleaks 复现，于是靠熵分析猜：认为命中是
`README.md:1551` 的 `localKeyIdHex: '7b59377ff142d0be4565e9ac3d396c01401cd879'`
（40 位十六进制，熵 3.89）。`07a84e3` 据此登记，**仍然红**。

第二轮改走 `api.github.com` 的 release asset 接口（`Accept:
application/octet-stream`，`GET /repos/gitleaks/gitleaks/releases/assets/378333178`，
http=200、8438883 字节）拿到 8.30.1 二进制，本地 `--redact=0` 精确复现：

```
rule   generic-api-key
file   vendor/node-forge-1.4.4/lib/pkcs12.js
line   1081
secret forge.pbe.generatePkcs12Key
```

即 PKCS#12 密钥派生函数名被高熵启发式误判，不是凭据。1.4.0 时代同一代码位置登记
为 `:1078`，1.4.4 因上游改动行号偏移到 `1081`。`c45a6b8` 用正确指纹替换，本地全历史
扫描 `217 commits / 27.78 MB / no leaks found`。

> **教训**：`--redact=100` 的 CI 门禁在失败时**不提供任何定位信息**，熵分析猜命中
> 命中率极低。正确做法是先拿到同版本二进制本地 `--redact=0` 复现，再登记指纹。
> 网络侧的限制可以绕：`github.com` 的 release 下载不通时，`api.github.com` 的
> asset 接口（`Accept: application/octet-stream`）通常仍可用。

##### 失误三：退役分发漏删（`07a84e3`）

`3e8efa0` 只改了引用没删目录，`vendor/node-forge-1.4.2/` 的 54 个文件仍被 git 跟踪
（`git ls-files vendor/node-forge-1.4.2 | wc -l` → 54）。`git rm -r` 移除。

##### 提交链

| 提交      | 标题                                                                     | 作用                        |
| --------- | ------------------------------------------------------------------------ | --------------------------- |
| `a45de2a` | fix(release): 移除失效的 gloo-timers 0.4.0 SPDX 回退条目                 | `Tauri Shell` 收敛（56 条） |
| `3e8efa0` | chore(deps): 升级 node-forge 至 1.4.4 并收敛 npm 依赖树 advisory         | 15 条 advisory 清零         |
| `34660d0` | fix(release): 恢复 node-forge 原始包清单字节并补全 prettier 忽略规则     | 修 prettier 破坏钉值        |
| `07a84e3` | fix(security): 登记 node-forge 1.4.4 文档示例指纹并移除退役的 1.4.2 分发 | 错误指纹 + 删死代码         |
| `c45a6b8` | fix(security): 修正 node-forge 1.4.4 的 Gitleaks 指纹定位                | 正确指纹，`Lint` 转绿       |

##### 验证

```
node --test scripts/vendored-node-forge-contract.test.mjs       20 pass / 0 fail
node --test 契约+审计+安全 三个文件                              64 pass / 0 fail
node --test scripts/check-git-history-secrets.test.mjs          23 pass / 0 fail
node scripts/check-public-release-readiness.mjs                 EXIT=0（全项 PASS）
npm run qa:release-sbom                                         54 pass / 0 fail
npm run qa:prod-audit                                           EXIT=0
npm run qa:third-party-licenses                                 30 pass / 0 fail
npm run qa:package-lock-portability                             896 packages，EXIT=0
gitleaks 8.30.1 git --redact=100 --log-opts=--all .             217 commits, no leaks found
```

#### 8.2.8 `Security Audit` 的两个新根因与 `E2E Tests` 的 V-01 回归（提交 `c827f2a`）

`c45a6b8` 上的 `Security Audit` 再次失败，`E2E Tests` 也新转红。两者根因互不相关。

##### 根因 A：`decode-uri-component` 新 advisory

`GHSA-qr28-fpjm-wq7f`（CVE-2026-118664，2026-10-29，severity high）：
`decodeUriComponent()` 对含大量**不同** percent-encoded run 的畸形输入呈二次时间。
224 KB 单请求可阻塞 Node 事件循环约 20 秒（CWE-770）。受影响区间 `<= 0.5.0`。

我们 vendored 的正是 `0.5.0` —— 上一轮为修 `GHSA-vcc3-ghjq-m6fr` 而钉的版本。
传导链：

```
decode-uri-component 0.5.0
  -> query-string 7.1.3
  -> expo-router 57.0.9
  -> @expo/cli 57.0.11
```

上游 `0.5.1` 的修复（commit `fad01d65b93bd3f2f0dc32dfd8d57a38b57bc608`，
"Decode percent-encoded runs in a single pass"）把
`customDecodeURIComponent` 从「二次替换表 + `input.replace(new RegExp(key,'g'), ...)`
循环」改为单遍 `input.replace(multiMatcher, run => decode(run))`，BOM 与 `%C2`
的特殊处理内移到 `decode()`。

换装动作（整目录 0.5.0 → 0.5.1，四处钉值同步）：

| 位置                                             | 变化                                                                                           |
| ------------------------------------------------ | ---------------------------------------------------------------------------------------------- |
| `vendor/decode-uri-component-0.5.1/`             | 8 个文件，tarball SHA256 `68747a95…bfb15`                                                      |
| `vendor/decode-uri-component-0.5.0/`             | 整目录删除                                                                                     |
| `scripts/vendored-npm-contract.mjs:23-38`        | version / path / metadataSha256 / archive / integrity / shasum / gitCommit / securityFixCommit |
| `scripts/vendored-decode-uri-component.test.mjs` | 9 处版本与哈希                                                                                 |
| `package.json:249`                               | `file:vendor/decode-uri-component-0.5.1`                                                       |
| `.prettierignore:5`、`.gitattributes:34`         | 目录名                                                                                         |

`JOESSH-PATCH.json` 的 SHA256 从
`2699cfaeb9904e3948d01fb26bb7b0a8b8c3fba5b53ccff0b679d8037b8b4578`
变为 `bd1de55488846c2603210e380c89b3c9847e57447aa26fdcffb697bb5b981d3d`。

CJS 入口 `index.cjs` 仍由 `index.js` 单点替换生成
（`export default function decodeUriComponent(encodedURI) {` →
`module.exports = function decodeUriComponent(encodedURI) {`），其余字节完全一致。

**兼容性实测**（0.5.1 的 CJS 与 ESM 双入口，9 个既有用例全过）：

```
%25              -> %
%                -> %
st%C3%A5le       -> ståle
%st%C3%A5le%     -> %ståle%
%%7Bst%C3%A5le%7D% -> %{ståle}%
%7B%ab%%7C%de%%7D -> {%ab%|%de%}
%FE%FF           -> <U+FFFD><U+FFFD>
%C2              -> <U+FFFD>
+                -> +
```

##### 根因 B：registry 元数据漂移使两个 fixture 结构性过期

在 CI 同版本 npm 10.9.7 下，`audit --omit=dev` 的报告只剩 `@expo/cli` + `zod`
两条 high（`decode-uri-component` / `query-string` / `expo-router` 三条随升级消失）。
而 fixture 仍写着 8 条：

| 已不在报告中的节点                 | 说明                                                                                                 |
| ---------------------------------- | ---------------------------------------------------------------------------------------------------- |
| `deepmerge`                        | `4.3.1` 仍在 `GHSA-gcqx-w48m-w2h4` 区间内，但 npm 10.9.7 在 `--audit-level=high` 下不再输出 low 条目 |
| `@expo/config`                     | low，同上                                                                                            |
| `@expo/local-build-cache-provider` | low，同上                                                                                            |
| `@expo/metro-config`               | low，同上                                                                                            |
| `@expo/prebuild-config`            | low，同上                                                                                            |
| `expo`                             | 聚合节点已消失                                                                                       |

`@expo/cli` 的 `via` / `range` / `effects` 全部变化；`fixAvailable` 从对象
`{name:"expo",version:"51.0.39",isSemVerMajor:true}` 退化为布尔 `true`。

**两个 fixture 形状不同**，不能统一处理 —— 这是本轮的一个实际失误：

| 文件                                                | 形状                                                                 | 消费者                           |
| --------------------------------------------------- | -------------------------------------------------------------------- | -------------------------------- |
| `scripts/zod-expo-audit-20261028.fixture.json`      | 裸 vulnerabilities map                                               | `vendored-npm-audit.mjs:7`       |
| `scripts/vendored-zod-audit.workspace.fixture.json` | 完整 report（`auditReportVersion` / `vulnerabilities` / `metadata`） | `vendored-npm-audit.test.mjs:10` |

第一次重写把两者都写成裸 map，导致 `vendored-npm-audit.test.mjs` 报
`Cannot read properties of undefined (reading '@expo/cli')`。按各自形状重写后恢复。

##### 根因 C：`E2E Tests` 是 V-01 修复引入的回归

```
Error: Expected real Sync seed push to return 202, got 403:
{"code":"device_secret_invalid","message":"push requests require the secret issued for this device id"}
Error: Process from config.webServer was not able to start. Exit code: 1
```

`91f81f8`（V-01）要求：`/v1/devices/register` 对已有 device id 必须校验 secret，
新 id 在响应里**一次性**签发 `device_secret`；此后 `/v1/sync/push`（body 字段）
与 `/v1/sync/pull`（header `x-device-secret`）都必须携带它。

上一轮只同步了 `scripts/smoke-self-hosted-sync.mjs`，漏了三个脚本：

| 脚本                                                    | 位置                                    | 修复                                                         |
| ------------------------------------------------------- | --------------------------------------- | ------------------------------------------------------------ |
| `tests/e2e/scripts/sync-admin-snapshot-real-server.mjs` | `registerDevice` 返回裸 id              | 改为返回 `{deviceId, deviceSecret}`，push 带 `device_secret` |
| `scripts/smoke-sync-backup-restore.mjs`                 | 同上，且 `assertPulledChange` 无 header | 同上，pull 加 `x-device-secret`                              |
| `scripts/smoke-web-admin-sync-release-topology.mjs`     | `seedSyncData` 未取 secret              | push 带 `device_secret`                                      |

三处都补了显式断言：注册响应缺 `device_secret` 时立即抛错，而不是等到 push
才拿到一个含义模糊的 403。

##### 验证

```
node --test 依赖风险登记全量 8 个文件                         184 pass / 0 fail
qa:prod-audit（npm 10.9.7）                                  EXIT=0
  Registry audit node-forge@1.4.4: 0 original findings
  Registry audit zod@3.25.76:      1 original findings
  Dependency audit has no high-or-critical workspace findings
    and no moderate-or-higher production findings.
qa:sync:backup-restore-smoke                                 EXIT=0
qa:sync:self-hosted-smoke                                    EXIT=0
qa:web-admin-sync-topology-smoke                             EXIT=0
qa:e2e:web-real-sync:fresh                                   webServer 正常启动
                                                              （仅本机缺 Chromium）
node --test scripts/check-public-release-readiness.test.mjs   84 pass / 0 fail
```

##### 一个可复用的教训

`Security Audit` 的 fixture 是**对上游 registry 元数据的逐字快照**，不是稳定的
契约。上游改一个 `fixAvailable` 的形状、或 npm 换个 `--audit-level` 的过滤行为，
fixture 就过期。每次 `Security Audit` 转红，第一步应当是用 **CI 同版本的 npm**
重新导出真实报告，与 fixture 做结构 diff —— 而不是先怀疑自己的代码。

本轮本地 `npm 11.17.0` 报 0 findings、CI `npm 10.9.7` 报 5 条 high，正是这个
版本差造成的假阴性。

#### 8.2.9 PR #81 review 的两条未解决评论：P1 复核与 P2 恢复路径（提交 `7640e98`、`c9e0564`）

PR #81 因 `required_conversation_resolution: true` 一直停在 `mergeable_state: blocked`。
两条 review 评论分别落在 `services/sync/src/main.rs:1522` 与 `apps/mobile/services/sync.ts:634`。

> 两条评论均处理后，`mergeable_state` 转 `clean`，PR #81 于 2026-12-11 合并。

##### P1（`services/sync/src/main.rs:1522`）—— 已在 `c827f2a` 覆盖

评论指出 V-01 改变了设备密钥协议，四个 smoke 脚本需要同步。核实结果：

| 脚本                                                    | `device_secret` 相关行 |
| ------------------------------------------------------- | ---------------------- |
| `scripts/smoke-web-admin-sync-release-topology.mjs`     | 3                      |
| `scripts/smoke-sync-backup-restore.mjs`                 | 5                      |
| `tests/e2e/scripts/sync-admin-snapshot-real-server.mjs` | 4                      |
| `scripts/smoke-self-hosted-sync.mjs`                    | 6                      |

四个脚本在 `c827f2a` 中均已补齐（push 走 body 字段 `device_secret`，pull 走
header `x-device-secret`，并在注册响应缺字段时立即抛错）。回复见 comment reply
`4883228842`，thread `PRRT_kwDOTBRX4s7CnfUL` 已 resolve。

##### P2（`apps/mobile/services/sync.ts:634`）—— 真实缺口

评论原文给出两条路：

> Persist a client-generated credential before the first request, or provide a
> recovery path that creates a new device identity when registration succeeded
> remotely but its credential was never received.

**选第二条，因为第一条在移动端不成立。** `apps/mobile/package.json` 的 14 个
dependencies 里没有 `expo-crypto`，也没有 `react-native-get-random-values`；
`node_modules` 中不存在 `expo-crypto`。`createChangeId()`（`sync.ts:1181-1194`）
在 `globalThis.crypto?.randomUUID?.()` 缺失时回退到 `Math.random()`。
用这条路径铸造 256 位设备密钥等于把熵打穿，比现状更糟。

**缺口的具体形态**：首次注册请求到达服务端、服务端已提交 device id 与
`secret_digest`，但响应在回程丢失。此时本机既没有 secret，也不知道服务端已记账。
此后每次重试都以「已有 device id + 无 secret」的形式到达，服务端 `main.rs:1389-1400`
恒定返回 `403 device_secret_invalid` —— 该设备永久不可用。

**修复的三条要点**：

1. **只认错误码，不认裸 403。** `isDeviceClaimedError` 判定
   `error instanceof SyncApiStatusError && error.status === 403 && error.code === "device_secret_invalid"`。
   服务端 `main.rs:2599` 的 sync token 错误同样返回 403，按状态码轮换会在每次
   token 配错时白丢一个完好身份。
2. **`requestJson` 需要把错误体的 `code` 带出来。** 新增 `SyncApiStatusError` 承载
   `status` + `code`，并新增 `readErrorCode()` 从 `response.text()` 解析 ——
   不用 `response.json()`，因为单元测试的 response double 只提供 `text()`，
   且 `text()` 在 native 与 web 上行为一致。
3. **恢复动作 = 轮换 install id + 清掉该 endpoint 的本地注册记录 + 重试一次。**
   旧记录连同变更流与 `secret_digest` 留在服务端，无人能认领；本机只是不再提交它。
   `replaceInstallId()` 与 `forgetStoredRegistration()` 各自吞掉存储异常 ——
   存储不可用时轮换后的 id 至少在当前运行时有效，足够完成注册。

**两条回归用例**（`sync.test.ts`，35 个用例中新增的 2 个）：

| 用例                                                                                   | 断言                                                                                                                  |
| -------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| `rotates the install id when the service already owns it without a recoverable secret` | 首次请求带旧 id 且无 secret → 403 `device_secret_invalid` → 第二次请求带不同 id → 注册成功，存储写入新 id 与新 secret |
| `does not rotate the install id when the sync auth token is rejected`                  | 403 `invalid_sync_token` → 只发 1 次请求，install id 不变，不写注册记录                                               |

##### `7640e98` 引入的 `Lint` 回归（提交 `c9e0564`）

`Lint` 报 `leaks found: 2`。`--redact=100` 不提供任何定位信息，用本地同版本
Gitleaks 8.30.1 以 `--redact=0` 复现：

```
{ "rule": "generic-api-key", "file": "apps/mobile/services/sync.test.ts",
  "line": 319, "commit": "7640e98b", "secret": "<redacted-fake-uuid>" }
{ "rule": "generic-api-key", "file": "apps/mobile/services/sync.test.ts",
  "line": 368, "commit": "7640e98b", "secret": "<redacted-fake-uuid>" }
```

两条都是新写用例里的 `MOBILE_SYNC_INSTALL_ID_STORAGE_KEY, '<32位hex>'` 紧邻形状。
值本身是假 UUID，但 `generic-api-key` 做的是形状与熵判定，不看语义。
既有用例 `:134` / `:235` 用同样写法却不报，因为那些行属于更早的提交
（`9940faf6`），`--log-opts=--all` 只报新增提交。

处理：两处字面量提到局部变量 `claimedInstallId`，切断紧邻关系；同时把 `7640e98`
上 `:319` / `:368` 的两条指纹追加进 `.gitleaksignore`（该提交已在远端历史里，
改工作树无法让历史扫描通过），并同步 `ci.yml` 的 `GITLEAKS_IGNORE_SHA256`：

```
bc3e6c82db1fb49aaa24d91b7bb7b115a13c22d15b8e24aacd7fe224df0056a5   (旧)
c143dfd993aa4e0929ec70a2bad100d64cf3dfb1e44e63afc524c2533b6ae0bf   (新)
```

##### 验证

```
gitleaks 8.30.1 git --redact=0 --log-opts=--all .              219 commits, no leaks found
gitleaks 8.30.1 dir --redact=0 .                               仅剩两条已登记指纹（:134 / :235）
npx vitest run services/sync.test.ts                           35 passed (35)
npx vitest run                                                 126 files / 1645 tests passed
npx tsc -p apps/mobile/tsconfig.json --noEmit                  EXIT=0
npx eslint apps/mobile/services/sync.ts sync.test.ts           EXIT=0
npx prettier --check .github/workflows/ci.yml                  通过
git diff --cached（PAT 前缀匹配）                                0
```

##### `c9e0564` 引入的 `Lint` 二次回归（提交 `b56cf13`）

`c9e0564` 把 `.gitleaksignore` 从 21 条扩到 23 条，并同步了 `ci.yml` 的
`GITLEAKS_IGNORE_SHA256`，但同一个摘要还被硬编码在另外三个位置，漏改：

| 位置                                             | 内容                                                   | 漏改后果                                                     |
| ------------------------------------------------ | ------------------------------------------------------ | ------------------------------------------------------------ |
| `scripts/check-git-history-secrets.mjs:13-14`    | `EXPECTED_GITLEAKS_IGNORE_SHA256`                      | 前置全历史扫描自检失败                                       |
| `scripts/check-git-history-secrets.mjs:173-195`  | `expectedFingerprints` 数组（21 条）+ 错误消息里的计数 | 指纹列表不匹配，直接 `exit 1`                                |
| `scripts/check-public-release-readiness.mjs:598` | `requiredSnippets` 里逐字校验 CI 的旧摘要              | 发布就绪门禁报 `CI public release gate runs '<旧摘要>'` 失败 |

`Lint` 上报的正是后两个：

```
not ok 1 - accepts release readiness when runtime telemetry control evidence is present
not ok 3 - accepts the next Public Beta candidate version without rewriting old tags
# pass 82
# fail 2
```

修复：三处摘要同步为 `c143dfd9…`，指纹数组补两条 `7640e98b` 条目，
错误消息计数 21 → 23，`check-git-history-secrets.test.mjs` 的 mutation 测试
与正则断言一并更新。

##### 复用教训

`--redact=100` 的门禁失败必须用**同版本二进制 + `--redact=0`** 本地复现，
任何基于「哪一行最可疑」的猜测都是浪费轮次。这一点在 `07a84e3` 那一轮已经
踩过一次（当时误猜成 `README.md:1551`，真实命中在
`vendor/node-forge-1.4.4/lib/pkcs12.js:1081`）。

第二条：**同一个字节钉值往往被硬编码在多处。** `.gitleaksignore` 的 SHA256 在
`ci.yml` 之外还出现在 `check-git-history-secrets.mjs` 的常量与指纹数组、
`check-git-history-secrets.test.mjs` 的 mutation 用例、以及
`check-public-release-readiness.mjs` 的 `requiredSnippets` 里。改钉值时应当
`grep -rn "<旧摘要>" --include=*.mjs --include=*.yml` 全仓扫一遍，而不是只改
CI 那一处。本轮 `c9e0564` 与 `b56cf13` 连吃两次这个亏。

---

#### 8.2.10 rebase 合并重写 SHA 导致 Gitleaks 指纹失效（提交 `f12e344` → `d2767b3`）

这一节记录本轮**由我自己的判断失误造成**的一次生产事故，以及它的完整诊断链条。

##### 我的错误判断

PR #81 的 14 个 check 全绿后，我用如下命令判断 rebase 合并会是 fast-forward：

```
$ git merge-base origin/main HEAD
b56cf13...   # 等于当时的 origin/main
```

据此我断言「merge-base 就是 origin/main，rebase 会直接 fast-forward，14 个 SHA 保持不变」，
于是选了 `merge_method: rebase`。**这个断言是错的。**

GitHub 的 rebase 合并**总是重建提交**，即使可以 fast-forward。合并返回
`merged: true`、`sha: b56cf13`，但 main 上 14 个提交的 SHA 全部被重写：

| 旧 SHA    | 新 SHA    | 提交                                                      |
| --------- | --------- | --------------------------------------------------------- |
| `534ce08` | `91f81f8` | fix(sync): 绑定设备归属并限制指标标签基数                 |
| `1aa50c9` | `73594ce` | chore(deps): 升级 russh 与 russh-sftp                     |
| `ba3f1a8` | `e9dcc8e` | fix(security): 登记归档快照的 9 条测试语料误报            |
| `5f6557e` | `1a812f7` | fix(release): 登记 gloo-timers 0.4.1 的 SPDX 回退文本     |
| `269ec00` | `4e37d95` | fix(release): 补齐 russh 0.66 系列的 SPDX 回退条目        |
| `84fce8b` | `a45de2a` | fix(release): 移除失效的 gloo-timers 0.4.0 回退条目       |
| `c5d5f23` | `3e8efa0` | chore(deps): 升级 node-forge 至 1.4.4                     |
| `9b52c3e` | `34660d0` | fix(release): 恢复 node-forge 原始包清单字节              |
| `0ef78b7` | `07a84e3` | fix(security): 登记 node-forge 1.4.4 文档示例指纹         |
| `6492f6c` | `c45a6b8` | fix(security): 修正 node-forge 1.4.4 的 Gitleaks 指纹定位 |
| `8faec6a` | `c827f2a` | fix(security): 升级 decode-uri-component 至 0.5.1         |
| `db4543d` | `7640e98` | fix(mobile): 首次注册响应丢失后可轮换设备身份             |
| `af500bb` | `c9e0564` | fix(lint): 变量化测试内的设备 ID 字面量                   |
| `117d3db` | `b56cf13` | fix(release): 同步 .gitleaksignore 钉值到三个校验点       |

**内容一字未变** —— 逐提交核对 tree 哈希，14/14 完全相同：

```
534ce08 → 91f81f8  tree 67ac20f6eb/67ac20f6eb  SAME
1aa50c9 → 73594ce  tree 6585695530/6585695530  SAME
ba3f1a8 → e9dcc8e  tree f8b5e6f434/f8b5e6f434  SAME
5f6557e → 1a812f7  tree 45fc6c7d42/45fc6c7d42  SAME
269ec00 → 4e37d95  tree f2b671bcb4/f2b671bcb4  SAME
84fce8b → a45de2a  tree 1b3bc6b364/1b3bc6b364  SAME
c5d5f23 → 3e8efa0  tree a420de1fd0/a420de1fd0  SAME
9b52c3e → 34660d0  tree 3c98038e5f/3c98038e5f  SAME
0ef78b7 → 07a84e3  tree 73ad2080c5/73ad2080c5  SAME
6492f6c → c45a6b8  tree 660287aff6/660287aff6  SAME
8faec6a → c827f2a  tree 1c304fb4d3/1c304fb4d3  SAME
db4543d → 7640e98  tree 8f6a4d95d4/8f6a4d95d4  SAME
af500bb → c9e0564  tree 63341a1056/63341a1056  SAME
117d3db → b56cf13  tree c1cc908130/c1cc908130  SAME
```

##### 后果：main 上 `Lint` 翻红

`.gitleaksignore` 的指纹格式是 `commitsha:path:rule:line`，**以「引入该行的提交 SHA」为键**。
rebase 重写 SHA 后，三条指向被重写提交的指纹立即失配：

| 指纹（旧）  | 实际（rebase 后） | 文件:行                                      | 规则            |
| ----------- | ----------------- | -------------------------------------------- | --------------- |
| `db4543db…` | `7640e98…`        | `apps/mobile/services/sync.test.ts:319`      | generic-api-key |
| `db4543db…` | `7640e98…`        | `apps/mobile/services/sync.test.ts:368`      | generic-api-key |
| `c5d5f239…` | `3e8efa0…`        | `vendor/node-forge-1.4.4/lib/pkcs12.js:1081` | generic-api-key |

main 上 `Lint` 报 `leaks found: 3`。

##### 诊断过程中的两次方向错误

**错误一：误判为「陈旧远端 ref」。** 本地 `--log-opts=--all` 报 3 条，而这些 commit
当时只出现在已合并的 PR 分支 ref 上，我据此断定删掉陈旧 ref 即可。删除远端分支
（`DELETE /git/refs/heads/...` → 204）后重扫，**仍然报 3 条**，只是 commit 数从 234
降到 220 —— 命中来自 main 上的新 SHA，不是旧提交。

```
删分支前：234 commits scanned, leaks found: 3
删分支后：220 commits scanned, leaks found: 3   ← 命中没变，说明根因不在这里
```

**错误二：中途误改又回退。** 在错误判断下改过一次 `.gitleaksignore`，
`git checkout -- .gitleaksignore` 回退（SHA256 仍是 `c143dfd9…`），
看清报告后重做正确修改。这一来一回白费两轮。

**正确路径**：读扫描报告本身，看命中的 commit SHA 是什么。报告直接给出
`7640e98` / `3e8efa0` —— 都是 main 上的新 SHA。

##### 修复

1. `.gitleaksignore` 第 22-24 行三条指纹换成 rebase 后的 SHA
2. 文件 SHA256 由 `c143dfd993aa4e0929ec70a2bad100d64cf3dfb1e44e63afc524c2533b6ae0bf`
   变为 `671299d5470e5dbf54f0306e35b593882092459445da848c501a3504c2f0607a`
3. 同一个摘要硬编码在**四处**，全部同步（这是 `af500bb` 已经踩过一次的坑）：

| 位置                                             | 内容                                   |
| ------------------------------------------------ | -------------------------------------- |
| `.github/workflows/ci.yml:71`                    | `GITLEAKS_IGNORE_SHA256`               |
| `scripts/check-git-history-secrets.mjs:13-14`    | `EXPECTED_GITLEAKS_IGNORE_SHA256` 常量 |
| `scripts/check-git-history-secrets.mjs:194-196`  | `expectedFingerprints` 数组三条        |
| `scripts/check-git-history-secrets.test.mjs:270` | mutation 用例                          |
| `scripts/check-public-release-readiness.mjs:598` | `requiredSnippets`                     |

##### 验证

```
gitleaks 8.30.1 git --redact=0 --log-opts=--all    220 commits, no leaks found
node scripts/check-git-history-secrets.mjs         PASS  EXIT=0
node --test scripts/check-git-history-secrets.test.mjs         23 pass / 0 fail
node --test scripts/check-public-release-readiness.test.mjs    84 pass / 0 fail
node scripts/check-public-release-readiness.mjs    EXIT=0
npx eslint <三个脚本>                               EXIT=0
npx prettier --check .github/workflows/ci.yml      All matched files use Prettier code style!
git diff --cached | grep -c "<PAT 前缀>"           0
```

PR #82 的 14/14 CI 全绿后以 **squash** 方式合并（`sha d2767b3`）——
squash 只把 `f12e344` 这一个提交压成一个新 SHA，main 上既有的 `3e8efa0` /
`7640e98` 不动，因此 `.gitleaksignore` 的指纹全部继续有效。
**这是本轮唯一正确的合并方式选择**：单提交 PR 用 squash，绝不再用 rebase。

合并后 main 实测：

```
gitleaks 8.30.1 git --redact=0 --log-opts=--all    222 commits, 27.80 MB, no leaks found
node scripts/check-git-history-secrets.mjs         PASS  EXIT=0
```

main 上 `d2767b3` 的 CI：14/14 全部 success，`FAILING: none`。

##### 教训

1. **`.gitleaksignore` 的指纹以 SHA 为键，任何 rebase / amend 都会让它们全部失配。**
   `--log-opts=--all` 会让扫描覆盖所有可达历史，所以重写发生在哪里，
   指纹就在哪里断。
2. **GitHub 的 rebase 合并总是重建提交。** `merge-base == origin/main` 只说明可以
   fast-forward，**不说明 GitHub 会 fast-forward**。想保住 SHA 只能用
   `merge_method: merge`（但 `required_linear_history: true` 会拒绝）或 squash。
3. **单提交 PR 用 squash，不引入任何 SHA 风险。** 这是本轮最直接的结论。
4. **门禁失败先读报告，不要先猜。** 两次方向错误都是「根据现象推测根因」造成的，
   而报告里直接写着命中的 commit SHA。
5. **同一个字节钉值往往硬编码在多处。** 改钉值必须全仓 grep 旧摘要，
   而不是只改 CI 那一处。
