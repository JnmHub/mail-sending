# 架构草稿

> 状态：**草稿，未定稿**。依赖 [ADR-0001](decisions/0001-rust-gui-stack.md) 的选型结论。
> 本文件只定「模块边界与数据流」，不锁实现细节；规范原文见 [spec/](spec/)。

## 1. 总体形态

本地单机工具：一个 Rust 进程 + 一个 WebView 前端 + 一个 SQLite 文件。

```
┌──────────────────────────────────────────────────────────┐
│ 前端（HTML/CSS/JS，运行在 WebView2 / 浏览器）              │
│  发件账号 · 收件人 · 模板 · 群发向导 · 发送日志            │
└───────────────┬──────────────────────────────────────────┘
                │ 方案 A：本地 HTTP（REST + SSE，规范 §18）
                │ 方案 B：Tauri IPC + 事件
┌───────────────▼──────────────────────────────────────────┐
│ Rust 核心                                                 │
│  调度 / 账号池 / 换票 / SMTP / IMAP / 模板渲染 / 校验      │
└───────────────┬──────────────────────────────────────────┘
                │ rusqlite（WAL，单写多读）
         data/mailer.db
```

**待决**：方案 A 还是 B，见 [open-questions.md](open-questions.md) Q3。
倾向 A：规范 §18 已经是 REST + SSE 契约，前端可脱离 GUI 在浏览器里调试，后端也可无头跑测试。Tauri 只作为外壳（窗口、托盘、打包）。

## 2. 模块划分（对应规范 §8）

| 规范组件 | 建议模块 | 职责 | 落地要点 |
|---|---|---|---|
| Producer | `core::campaign` | 创建任务、渲染模板、生成 jobs | 入队时渲染快照（§16.2） |
| Queue | `store::jobs` + SQLite | 持久化队列 | `CHECK (to_email NOT LIKE '%,%')`（§14.5） |
| Scheduler | `core::scheduler` | 选 job、选账号、退避、暂停/终止 | 单 worker 循环，够用且不易并发写坏 |
| AccountPool | `core::pool` | 配额、冷却、状态机、token 缓存 | 提前 300s 刷新；`sent_today` 跨日归零 |
| Sender | `core::smtp` | STARTTLS + XOAUTH2 + 单收件人投递 | 区分 554 / 550 / 535（§3.3） |
| Verifier | `core::imap` | 查 `Sent`、识别退信 | v1 可为可选模块 |
| API | `api` | §18 的路由与校验 | 统一错误码与 JSON |
| GUI | `ui/` + 外壳 | §19 的页面 | iframe sandbox 预览（§16.4） |

### 2.1 状态与持久化

- **进程内缓存**：access_token（email+scope → token, expires_at）、当前任务 stop 标志。
- **落盘唯一事实**：`senders`、`recipients`、`templates`、`campaigns`、`jobs`、`events`。
- **refresh_token 回写**：发送前后任何一次换票，只要返回新值就立即更新 `senders.refresh_token`，并与内存缓存同步（R10）。
- **单写者**：SQLite 只开一个写连接 / 一个写任务，避免 `database is locked`；读连接可并发（WAL）。

## 3. 关键流程

### 3.1 发一封信

1. 调度器取 `queued` 且 `scheduled_at <= now` 的 job。
2. 校验账号：状态、日配额、本次任务配额、冷却、最小间隔（R4–R7）。
3. 取 token（命中缓存或换票；新 refresh_token 落盘）。
4. 组信：`From = 显示名 <账号主地址>`、`To = 单地址`、`Date`、`Message-ID`、无 CC/BCC（R1–R3，§6.1）。
5. SMTP STARTTLS → EHLO ×2 → `AUTH XOAUTH2` → 235 后投递。
6. 按结果落库：`sent` / `throttled`（账号冷却 24h）/ `failed`（550）/ 重试（transient，指数退避，最多 3 次）。
7. 写 `events`；更新 `campaigns.sent/failed`；更新 `recipients`。

### 3.2 断点续跑

- 重启后把所有 `sending` 的 job 退回 `queued`（§17.4），但要注意：**结果未知的 job 可能已发出**，是否自动重发需产品决策（见 open-questions Q6）。
- `sent` 的收件人不再进入新队列。

## 4. 技术选型候选（未定）

| 需求 | 首选 | 备选 | 备注 |
|---|---|---|---|
| GUI 外壳 | Tauri v2 | Dioxus Desktop / wry | 见 ADR-0001 |
| 异步运行时 | tokio | async-std | Tauri 本身依赖 tokio 生态 |
| HTTP（换票） | reqwest | ureq | 需 TLS；Windows 可走系统证书 |
| SMTP | lettre | 手写 SMTP 状态机 | 待验证 XOAUTH2 + 587 STARTTLS |
| IMAP | imap（同步） | async-imap | 仅核对用，可放独立线程 |
| SQLite | rusqlite（bundled） | sqlx | bundled 免装 SQLite |
| 本地 API | axum | actix-web / tiny_http | axum 的 SSE 支持好 |
| 序列化 | serde / serde_json | — | |
| 时间 | chrono | time | 日配额按本地时区重置 |
| 日志 | tracing + tracing-subscriber | log | 同时写 `events` 表 |
| 凭据保护 | keyring（系统凭据库） | 明文 SQLite（规范默认） | 见 Q5 |
| HTML→纯文本 | html2text | 手写简易转换 | §16.1 要求 HTML 必带 text 降级 |

> 表中「首选」未经编译验证，标注为候选，不要当成已定结论。

## 5. 参考实现的注意事项

规范 §9 / §17 的 Python 代码是**算法参考**，移植时注意：

1. §17.3 `campaign_['sent']` 是笔误（变量名多了下划线），应以数据库当前值 +1。
2. §17.3 `send_count: sender['total_sent'] + 1` 疑似把「账号累计发送」写进了「收件人发送次数」，移植时按收件人自身 `send_count + 1` 实现，并在实测后回填规范。
3. §17.2 的 `used` 在循环内对 `jobs` 求和是 O(n²)，账号多时应维护每账号计数。
4. §17.2 用「当天剩余配额」一次性生成全部 job，跨天逻辑需调度器续跑（或按天分批），否则第二天不会自动继续。
5. §9.2 的 `smtp.quit()` 在异常路径不会执行，靠 `finally: smtp.close()` 兜底；Rust 侧用 RAII / 显式 QUIT。
6. §9.3 `pick()` 返回第一个可用账号，不做负载均衡；长时间运行会偏向列表前面的账号（影响预热分布）。

以上 1–2 属于原文疑似笔误，**不改原文**，在此记录；确认后写入规范修订记录。

## 6. 待定事项

- 进程模型：单进程常驻 vs 每次打开 GUI 才跑队列。关闭窗口后是否继续发信（托盘）？
- 多任务并发：同一时刻允许多少个 campaign 在跑？
- 日志保留：`events` 表是否需要轮转/归档？
- 打包：安装包、自动更新、代码签名是否在 v1 范围？
