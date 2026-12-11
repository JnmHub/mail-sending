# 架构

> 状态：**已定稿（v0.1 骨架已落地）**，选型见 [ADR-0001](decisions/0001-rust-gui-stack.md)。
> 本文件定「模块边界与数据流」；规范原文见 [spec/](spec/)，实现细节以代码为准。

## 1. 总体形态

本地单机工具：一个 Rust 进程（Tauri 宿主 + axum API）+ 一个 React/WebView 前端 + 一个 SQLite 文件。

```
┌────────────────────────────────────────────────────────────┐
│ 前端：React 19 + Vite + Tailwind v4 + shadcn/ui             │
│  发件账号 · 收件人 · 模板 · 群发向导 · 发送日志              │
└───────────────┬────────────────────────────────────────────┘
                │ 本地 HTTP（REST，规范 §18）；Vite 开发期走 /api 代理
┌───────────────▼────────────────────────────────────────────┐
│ Rust 核心（axum 127.0.0.1:17321）                           │
│  config · db · credentials · oauth · smtp · pool · api      │
└───────────────┬────────────────────────────────────────────┘
                │ rusqlite（WAL，单写多读）
      %APPDATA%\mail-sending\mailer.db
```

- **通道**：本地 HTTP（不是 Tauri IPC），保留规范 §18 的 REST 契约，前端可脱离 Tauri 在浏览器调试，后端可 `MAILER_NO_WINDOW=1` 无头跑。
- **Tauri 的职责**：窗口、托盘、打包、进程生命周期；不承载业务逻辑。
- **CORS**：只放行 `http://tauri.localhost`、`tauri://localhost`、`http://localhost:1420`、`http://127.0.0.1:1420`。
- **界面约束**：所有控件使用 shadcn/ui 组件，不用原生控件、`alert/confirm/prompt`，不手写组件库。

## 2. 模块划分（对应规范 §8）

| 规范组件 | 模块 | 状态 | 落地要点 |
|---|---|---|---|
| 配置/路径 | `config.rs` | ✅ | 数据目录、端口、凭据解析顺序 |
| 凭据解析 | `credentials.rs` | ✅ | 4 字段校验、逐行报告 |
| 持久化 | `db.rs` + `migrations/` | ✅ | schema v11、WAL、`CHECK`、跨日重置 |
| 外部客户 | `sub2api.rs` | ✅ | 管理员 API Key、分页拉取、活跃评分、时间筛选 |
| 优惠券 | `coupons.rs` | ✅ | 规则匹配、自动文案、发信前创建兑换码 |
| 换票 + 缓存 | `oauth.rs` + `tokens.rs` | ✅ | `consumers` 端点、5 分钟提前量缓存 |
| SMTP 投递 | `smtp.rs` | ✅ | lettre + STARTTLS + 显式 XOAUTH2 + 单收件人 + 附件 MIME |
| 收件人 | `recipients.rs` + `excel.rs` | ✅ | 文本/CSV/Excel 导入、分组、全局去重、退订 |
| 模板 | `templates.rs` | ✅ | 变量白名单、渲染、HTML→纯文本降级 |
| 队列生成 | `campaigns.rs` | ✅ | 容量预估、按收件人摊平成单地址 job |
| 调度 | `scheduler.rs` | ✅ | 多 worker、账号租约、job 原子领取、配额/冷却/间隔、暂停/终止 |
| API | `api.rs` | ✅ | 账号/收件人/模板/群发/SSE |
| GUI | `ui/`（React + shadcn） | ✅ | 七个页面全部可用 |
| Verifier | `imap_check.rs` + `verifier.rs` | ✅ | 自动/手动 Sent 核对 + 中英文退信扫描 |

### 2.1 状态与持久化

- **进程内缓存**：access_token 按 `(sender_id, scope)` 缓存（SMTP / IMAP 分开），提前 5 分钟刷新；发送与核对各用各的 scope。
- **落盘唯一事实**：`senders`、`recipients`、`templates`、`campaigns`、`jobs`、`events`、`external_customers`、`coupon_rules`；`app_meta` 只存跨日重置日期与 sub2api 连接配置。
- **refresh_token 回写**：发送前后任何一次换票，只要返回新值就立即更新 `senders.refresh_token`，并与内存缓存同步（R10）。
- **单写者**：SQLite 只开一个写连接 / 一个写任务，避免 `database is locked`；读连接可并发（WAL）。
- **当前实现**：每个请求短连接，`busy_timeout=5s`；后续接入队列时改为单写线程 + 通道。
- **状态维护**：启动和每次 `GET /senders` 时执行 `maintenance()`：跨日清零 `sent_today`、`warming` 满 7 天升 `ready`（配额 8）、`throttled` 满 24h 回 `ready`。

### 2.2 数据与凭据路径

| 项 | 默认值 | 覆盖方式 |
|---|---|---|
| 数据目录 | `%APPDATA%\mail-sending` | `MAILER_DATA_DIR` |
| 数据库 | `<数据目录>\mailer.db` | 随数据目录 |
| 凭据文件 | 依次找 `MAILER_CREDENTIALS` → `<数据目录>\outlook-mailboxes.txt` → `./run/outlook-mailboxes.txt` → 仓库 `run/` | `MAILER_CREDENTIALS` |
| API 端口 | `127.0.0.1:17321` | `MAILER_PORT`（前端需同步 `VITE_API_BASE`） |

规范写的是 `data/mailer.db`；桌面端改用系统数据目录，避免安装到 Program Files 后无写权限。开发期可用 `MAILER_DATA_DIR=./data` 还原规范路径。

凭据文件已在 `run/outlook-mailboxes.txt`（50 行，gitignore），源文件仍保留在
`workbuddy-proto-20261113/run/outlook-mailboxes.txt`，不要提交任何一份。

### 2.3 账号池现状（2026-12-05 实测）

- 导入 50 个 `@hotmail.com`，同一 `clientId`。
- 换票探活 **49/50 成功**；`sender001@hotmail.com`（id=1）返回
  `AADSTS70000: User account is found to be in service abuse mode`，按 R8 自动标记 `dead`。
- 成功换票的账号会把微软轮换后的 `refresh_token` 立即写回数据库（R10）。
- 重新导入同一份文件时全部 `skipped`，不会用旧 token 覆盖新 token。
- **SMTP 实测**：`sender002@hotmail.com`（id=2）向自己发 2 封，均返回 250 并拿到
  `Message-ID`；账号状态 `cold → warming`，`sent_today = 2`。第二封用 UTF-8 JSON 传入
  「邮件助理」+ 中文主题，验证 RFC 2047 编码链路。
- **群发闭环实测**：导入 1 个收件人、建 1 个纯文本模板、建 1 个单账号任务；start 后 worker
  生成 1 个 job 并投递成功，任务 `done`，账号 `sent_today = 3`。
- **轮转实测**：3 个收件人（账号 3/4/5 自己）+ 3 个发件账号（同 3/4/5），`per_sender_cap=1`，
  3 封全部 `sent`、任务 `done`，三个账号各 `sent_today=1`、状态 `warming`，确认 round-robin 不重复用号。
- **10 封长跑**：10 个账号各发 1 封给自己，10/10 `sent`、0 failed，任务 `done`，所有账号 `warming`。
- **554 演练**：账号 2 当天第 5 封真实返回 `554 5.2.0 STOREDRV.Submission.Exception:OutboundSpamException`，
  代码置 `throttled`、`last_throttled_at`，冷却约 24h；再次发信在预检阶段直接返回 `throttled`，未触碰 SMTP。
- 注意：lettre 默认只启用 `PLAIN/LOGIN`，必须在 `smtp.rs` 显式 `authentication([Xoauth2])`，
  否则会报「No compatible authentication mechanism」。

### 2.4 已实现端点（v0.2）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/mailer/health` | 版本、账号数、数据/凭据路径、端口 |
| `GET` | `/api/mailer/senders` | 账号列表（token 只返回 bool） |
| `POST` | `/api/mailer/senders/import` | `{path?, text?, replace?}`，默认不覆盖 token |
| `POST` | `/api/mailer/senders/bulk` | 批量 `verify / enable / disable / quota` |
| `PATCH` | `/api/mailer/senders/{id}` | `{display_name?, day_quota?, enabled?}` |
| `POST` | `/api/mailer/senders/{id}/verify` | 真实换票探活，轮换 token 立即落盘 |
| `POST` | `/api/mailer/senders/{id}/test-send` | **规范外调试端点**：单封真实发信，计入配额与状态 |
| `POST` | `/api/mailer/senders/{id}/scan-bounces` | IMAP 扫 INBOX 退信，命中地址置 `bounced` |
| `GET` | `/api/mailer/recipients` | `?group_id=&state=&q=&page=&page_size=`，含状态计数 |
| `POST` | `/api/mailer/recipients/import` | `{text?, path?, tags?, group_id?}`；支持 .xlsx/.xls/.csv/.txt |
| `POST` | `/api/mailer/recipients/bulk` | 批量 `delete / unsubscribe / add_group / remove_group` |
| `GET/POST` | `/api/mailer/groups` | 分组列表 / 新建 |
| `PATCH/DELETE` | `/api/mailer/groups/{id}` | 重命名 / 删除（被任务引用时拒绝） |
| `POST` | `/api/mailer/groups/{id}/duplicate` | 复制分组（继承成员） |
| `POST` | `/api/mailer/recipients/import-to-unsubscribe` | 加入退订黑名单 |
| `DELETE` | `/api/mailer/recipients/{id}` | 已进入队列时拒绝 |
| `GET/POST` | `/api/mailer/templates` | 列表 / 新建（变量白名单校验） |
| `POST` | `/api/mailer/templates/bulk` | 批量 `duplicate / delete` |
| `PATCH/DELETE` | `/api/mailer/templates/{id}` | 修改 / 删除（被任务引用时拒绝） |
| `POST` | `/api/mailer/templates/{id}/duplicate` | 名称递增复制 |
| `POST` | `/api/mailer/templates/{id}/preview` | 渲染首个或指定收件人的效果 |
| `GET/POST` | `/api/mailer/campaigns` | 列表 / 创建草稿（返回容量预估） |
| `POST` | `/api/mailer/campaigns/bulk` | 批量 `start/resume / pause / abort` |
| `POST` | `/api/mailer/campaigns/estimate` | 容量与预计天数 |
| `POST` | `/api/mailer/campaigns/{id}/start` | draft 生成队列；paused 继续 |
| `POST` | `/api/mailer/campaigns/{id}/pause` | 暂停取新 job，不打断已发出的 |
| `POST` | `/api/mailer/campaigns/{id}/resume` | 继续 |
| `POST` | `/api/mailer/campaigns/{id}/abort` | 终止，剩余 queued → aborted |
| `GET` | `/api/mailer/campaigns/{id}/jobs` | 逐封日志（`?limit=`） |
| `GET` | `/api/mailer/campaigns/{id}/stats` | 统计快照 |
| `GET` | `/api/mailer/campaigns/{id}/stats/stream` | **SSE**，每秒推送 `stats` 事件 |
| `POST` | `/api/mailer/campaigns/{id}/check-sent` | IMAP 核对最近 10 封未核对的 sent job |
| `GET/PUT` | `/api/mailer/integrations/sub2api` | 读取/保存 Base URL + 管理员 API Key（Key 不回传） |
| `POST` | `/api/mailer/integrations/sub2api/test` | 拉 1 页验证连接，返回用户总数 |
| `POST` | `/api/mailer/integrations/sub2api/sync` | 全量分页拉取并覆盖缓存 |
| `GET` | `/api/mailer/integrations/sub2api/customers` | 时间/评分/状态筛选 + 排序 + 分页 |
| `POST` | `/api/mailer/integrations/sub2api/import` | 勾选或全部筛选结果导入收件人分组 |
| `GET/POST` | `/api/mailer/coupons/rules` | 优惠券规则列表 / 新建 |
| `PATCH/DELETE` | `/api/mailer/coupons/rules/{id}` | 修改 / 删除规则 |
| `GET` | `/api/mailer/campaigns/{id}/jobs/{job_id}` | 单封邮件详情（含 body 与券信息） |
| `PATCH` | `/api/mailer/campaigns/{id}/jobs/{job_id}` | 修改排队中邮件的主题/正文 |
| `POST` | `/api/mailer/attachments/upload` | 上传附件/正文图片（base64，≤10 MB，inline 返回 CID） |
| `GET/PUT` | `/api/mailer/settings/scheduler` | 读取/设置发送并发（1–20） |

`test-send` 请求体：`{to, subject, text, html?, display_name?}`。`text` 始终必填；`html` 存在时
邮件为 `multipart/alternative`（§16.1）。返回 `{ok, message_id, warnings}`，业务失败也返回 200。

### 2.5 与规范参考实现的差异

- **队列一次生成全部收件人**：规范 §17.2 只生成「今天容量」内的 job，第二天再补；本实现一次性生成
  全部单收件人 job，`queued` 跨天保留，调度时按当天配额挑选。好处是暂停/重启/跨天逻辑简单，
  不变量不变（仍是一封一个收件人）。
- **去重窗口固定 30 天**：`dedupe_days` 尚未做成任务参数（Q7）；任务可勾选 `ignore_dedupe`
  显式允许重发最近发过的收件人（退订/退信仍排除）。
- **HTML 降级由 `html_to_text` 自动生成**：Q6 选择「自动转换」，模板只存一份 HTML。
- **多 worker + 账号租约**：默认 4 个 worker（可调 1–20），同一发件账号用进程内租约保证同时只有一个在途请求；job 用 `BEGIN IMMEDIATE` 事务原子领取（Q11）。

### 2.6 IMAP 核对（v0.3）

- 连接 `outlook.office365.com:993`，XOAUTH2，token 用 `IMAP.AccessAsUser.All` scope（与 SMTP 分开缓存）。
- 文件夹依次尝试 `Sent`、`"Sent Items"`；按 `TO "<addr>" SINCE <day-1> BEFORE <day+2>` 搜索。
- **实测微软会重写 Sent 副本的 `Message-ID`**（变成 `DS0PP...@prod.outlook.com`），所以不能用发信时的
  Message-ID 核对；改为比对 `To` + RFC 2047 解码后的 `Subject`（中文主题不能直接 SUBJECT 搜索，§4.1）。
- **自动核对**：`verifier.rs` 启动 20 秒后开始，每 60 秒挑最多 5 封「sent 且未核对」的 job；
  未找到时 5 分钟后重试，最多 3 次。`MAILER_IMAP_AUTO=0` 可关闭。
- 退信扫描：取 INBOX 最近 7 天的主题（一次 FETCH 批量取头），本地解码后匹配
  `Undeliverable` / `Delivery Status Notification` / `退信` / `投递失败` / `未送达` 等中英文标记；
  从 DSN 正文提取地址，只把已存在的 `sent/failed` 收件人置为 `bounced`。
- 已知限制：退信扫描只取最近 150 封；自动核对最多 3 次，仍可能因服务器延迟漏判，可手动重试。

### 2.7 桌面生命周期与打包

- **无边框窗口**：`decorations: false`；前端 `TitleBar` 自己实现拖拽区、最小化、最大化/还原、关闭，
  全部控件为 shadcn Button + lucide 图标。
- **权限最小化**：`capabilities/default.json` 只额外放行 `minimize`、`toggle-maximize`、`close`、
  `start-dragging`，其余窗口能力走 `core:window:default`。
- **关闭窗口 = 最小化到托盘**：`on_window_event` 拦截 `CloseRequested`，`prevent_close` + `hide`；
  worker 与 API 继续运行（Q12）。
- **托盘菜单**：左键单击显示窗口；右键菜单「显示窗口 / 退出」。只有「退出」会结束进程。
- **打包**：`bundle.active=true`，Windows 目标 NSIS；图标在 `src-tauri/icons/`。
  命令 `npm run desktop:build`，产物在 `src-tauri/target/release/bundle/nsis/`。

### 2.8 收件人分组与 Excel 导入（v0.4）

- `recipient_groups` + `recipient_group_members` 多对多：同一邮箱可在多个分组；删除分组只删关系。
- 新建/重命名/删除/复制分组；复制会继承全部成员，名称自动 `副本 / 副本 2`。
- Excel 导入：任意 sheet 前 30 行找「邮箱 / email / 邮件地址」表头，可选「姓名 / name / 用户名」列；
  找不到表头时选前 50 行里有效邮箱最多的列。实测 `主站用户7天活跃统计_*.xlsx` 读取 Sheet2 的 1177 个邮箱。
- 导入目标必须是分组；老数据迁移时自动建立「默认分组」并放入已有收件人。
- 群发任务新增 `group_id`，建队列时只取该分组的 `pending/failed` 且 30 天内未发送的收件人；
  勾选「忽略 30 天去重」时额外包含 `sent` 收件人。

### 2.9 sub2api 外部客户（v0.4）

- **上游**：`GET <base_url>/api/v1/admin/users?page=&page_size=100`，请求头 `x-api-key: <admin-api-key>`；
  响应 `{code, message, data:{items, total, page, page_size, pages}}`。时间字段为 RFC 3339，落库转 Unix 秒。
- **配置**：`app_meta` 存 `sub2api_base_url`、`sub2api_admin_key`、`sub2api_last_sync`；接口只回 `key_set`，不回明文。
- **缓存**：`external_customers` 按 `(source, external_id)` upsert；同步完成后删除本次未出现的记录。
  单页 100、最多 200 页（2 万用户），超过标记 `truncated`。
- **评分**：最后活跃 45 + 最后使用 30 + 注册时长 10 + 余额 5 + 充值 5 + 实时并发 5；
  `status != active` 记 0 分。分层阈值见 spec §18.6。
- **导入**：只把邮箱/用户名写入 `recipients` 并加入目标分组；不修改缓存，也不直接生成 job。
  是否群发仍由用户在选择分组后显式创建任务决定。
- **实测**：本机 mock sub2api（120 用户、分页、401 鉴权）完成 连接→同步→筛选→入组 全链路；
  60 分以上 13 人；勾选 2 人导入「默认分组」返回 `added=2, group_added=2`。

### 2.10 优惠券规则与发信前创建（v0.5）

- **规则**：`coupon_rules` 按 `priority DESC, id ASC` 排序，第一条全条件命中即停止。
  条件包括评分、余额、累计充值、距最后活跃天数、注册天数、是否仅正常账号；`0` 表示不限制。
- **入队快照**：`campaigns.coupon_enabled` 为真时，对每个收件人按邮箱查 `external_customers`，
  命中规则就把规则 id / 类型 / 面额 / 订阅天数 / 兑换码有效天数写进 job，并渲染
  `{{auto_message}}`、`{{score}}`、`{{balance}}` 等客户变量。
- **延迟变量**：`{{coupon_code}}` 与 `{{coupon_expires}}` 不在入队时替换，等发信前拿到兑换码再替换；
  这样长任务排到后半段时券不会已过期。未命中规则的 job 会清空这两个占位符。
- **发信顺序**：挑 job → 挑可用账号 → `ensure_coupon` → 换 SMTP token → 投递。
  券创建失败时在 `set_job_sending` 之前返回：`job_coupon_retry` 退避重试（最多 3 次），
  仍失败则 job `failed`，绝不发送无券邮件（R15）。
- **幂等**：`Idempotency-Key: mailer-job-<job.id>`；成功后 `coupon_code` 落盘，重试直接复用（R16）。
- **正文持久化**：替换后的 `subject/body` 会写回 job，便于进度弹窗查看和审计。
- **手动编辑**：`PATCH /campaigns/{id}/jobs/{job_id}` 只允许 `queued`，改完下一封发送时生效。
- **实测**：mock sub2api 生成兑换码 1 次；job 正文 `{{coupon_code}}` 被替换为 `MOCK-…`；
  token 失败重试时 mock 生成数仍为 1，确认 `Idempotency-Key` 生效。

### 2.11 多 worker 并发发送（v0.6）

- **并发模型**：启动 20 个常驻 worker，但只有前 N 个活跃；N 从 `app_meta.scheduler_concurrency`
  读取，默认 4、范围 1–20，修改后 5 秒内生效，无需重启。
- **job 原子领取**：`claim_next_job` 用 `BEGIN IMMEDIATE` 事务查询并 `UPDATE status='sending'`，
  多个 worker 不会领到同一封。
- **账号租约**：`AppState.sender_busy` 记录正在发送的 sender id；`choose_sender` 在同一把锁内
  检查配额/冷却/间隔并占位，返回 RAII 租约，发送结束自动释放。同一账号同一时刻最多一个在途请求。
- **配额不变**：并发只让不同账号同时发；单账号仍受 `day_quota`、`per_sender_cap`、
  `gap_seconds`、554 冷却约束（R4–R7）。
- **批次间隔**：每封成功后读取 campaign 最新 `sent`；达到 `batch_size` 的倍数时该 worker
  等待 `batch_interval`。新建任务 UI 可直接调整批量大小/间隔，0 表示关闭批次暂停。
- **重发**：`campaigns.ignore_dedupe=1` 时，`eligible_recipients` 额外包含 `state='sent'`
  的收件人并跳过 30 天 `last_sent_at` 条件；退订/退信仍排除。UI 在新建任务中提供显式勾选和警告。
- **实测**：`GET/PUT /settings/scheduler` 返回 4 → 8，日志出现「发送并发调整为 8」；
  单测覆盖 job 只被领取一次、同一 sender 租约互斥；`cargo test` 43 passed。

### 2.12 群发附件（v0.7）

- **上传**：`POST /attachments/upload` 接收 `{filename, data(base64), inline?}`，保存到
  `<数据目录>/attachments/<uuid>/<原文件名>`；返回路径、MIME、大小；`inline=true` 返回 CID。
- **限制**：单文件 10 MB、总计 15 MB、最多各 5 个；禁止 exe/bat/js/ps1/msi/dll/svg/html 等扩展名。
- **任务绑定**：创建任务时传上传返回的路径，后端校验路径必须在上传目录内，写入
  `campaign_attachments`；`inline_images` 额外存 `cid`，任务列表/详情返回文件名、MIME、大小、CID。
- **发送**：scheduler 读取附件字节；普通附件走 `multipart/mixed` + `Content-Disposition: attachment`；
  正文图片走 `multipart/related` + `Content-ID: <cid>` + `Content-Disposition: inline`；
  同时有附件时外层再包一层 `multipart/mixed`。
- **失败**：附件/图片缺失或读取失败 → 该 job `failed`，不会发送缺附件邮件。
- **实测**：上传 208 B PNG 作为正文图 → 创建任务返回 `cid=poster-…`；文字模板使用正文图被 400 拒绝；
  `.exe`/目录外路径被拒；`cargo test` 45 passed（含附件/内嵌图片 MIME 单测）。

## 3. 关键流程

### 3.1 发一封信

1. 调度器取 `queued` 且 `scheduled_at <= now` 的 job。
2. 校验账号：状态、日配额、本次任务配额、冷却、最小间隔（R4–R7）。
3. 若 job 命中优惠券规则：创建或复用兑换码；失败则退避重试，**不进入发信**。
4. 取 token（命中缓存或换票；新 refresh_token 落盘）。
5. 用兑换码替换 `{{coupon_code}}/{{coupon_expires}}`，组信：`From = 显示名 <账号主地址>`、`To = 单地址`、`Date`、`Message-ID`、无 CC/BCC（R1–R3，§6.1）。
6. SMTP STARTTLS → EHLO ×2 → `AUTH XOAUTH2` → 235 后投递。
7. 按结果落库：`sent` / `throttled`（账号冷却 24h）/ `failed`（550）/ 重试（transient，指数退避，最多 3 次）。
8. 写 `events`；更新 `campaigns.sent/failed`；更新 `recipients`。

> v0.3 已把第 1–8 步接到 `scheduler.rs`：多 worker 挑 job、按配额选号、暂停/终止与 SSE 统计；
> v0.5 在换票前插入 `ensure_coupon`；v0.6 增加可调并发与账号租约。

### 3.2 断点续跑

- 重启后把所有 `sending` 的 job 退回 `queued`（§17.4），但要注意：**结果未知的 job 可能已发出**，是否自动重发需产品决策（见 open-questions Q5）。
- `sent` 的收件人不再进入新队列。

## 4. 技术选型

| 需求 | 选型 | 状态 | 备注 |
|---|---|---|---|
| GUI 外壳 | Tauri v2 | ✅ | WebView2 158.x 已安装 |
| 前端框架 | React 19 + TypeScript 7 | ✅ | Vite 8 |
| 组件/样式 | shadcn/ui（radix-nova）+ Tailwind CSS v4 | ✅ | 丑控件一律用 shadcn |
| 异步运行时 | tokio | ✅ | 多线程 runtime |
| HTTP（换票） | reqwest（rustls） | ✅ | 30s 超时 |
| SQLite | rusqlite（bundled） | ✅ | WAL + busy_timeout |
| 本地 API | axum 0.8 + tower-http(cors) | ✅ | 127.0.0.1:17321 |
| 序列化 | serde / serde_json | ✅ | |
| 日志 | tracing + tracing-subscriber | ✅ | `RUST_LOG` 控制 |
| SMTP | lettre | ⬜ | 待验证 XOAUTH2 + 587 STARTTLS |
| IMAP | imap（同步） | ⬜ | 仅核对用 |
| 时间 | chrono / time | ⬜ | 日配额按本地时区重置 |
| 凭据保护 | keyring（系统凭据库） | ⬜ | 当前按规范明文存 SQLite，见 Q4 |
| HTML→纯文本 | html2text | ⬜ | §16.1 要求 HTML 必带 text 降级 |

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

## 7. sub2api 运维/利润模块（v0.4）

### 7.1 模块划分

- `src-tauri/src/ops.rs`：采样、钱包归并、日成本/利润聚合、倍率变化记录。
- `src-tauri/migrations/012_ops_profit.sql`：`ops_wallets`、`ops_accounts`、`ops_wallet_snapshots`、`ops_balance_events`、`ops_daily_wallets`、`ops_daily_accounts`、`ops_manual_costs`、`ops_multiplier_events`。
- `src-tauri/src/api.rs`：`/api/mailer/ops/*` 路由与 handler。
- `ui/src/pages/ops-page.tsx`：利润页与钱包管理弹窗。

### 7.2 采样流程

1. 读取 `sub2api_base_url` / `sub2api_admin_key`（管理员 Key `x-api-key`）。
2. 分页拉 `/api/v1/admin/accounts`（站点、平台、倍率）与 `/api/v1/admin/accounts/upstream-billing-rates`（余额快照、探针时间）。
3. **主动刷新**：对余额快照过期（默认 15 分钟，可配置，0 关闭）且状态不是 `unsupported` 的活跃账号，调用 `POST /api/v1/admin/accounts/upstream-billing-probe/batch`（每批 ≤20）强制探针，再重新拉取 rates。sub2api 自己的探针可能几小时才轮一次，只读缓存会长期拿不到新余额。
4. **自动归并**：同站点、余额几乎相同（≤0.05%，且不全为 0）的钱包视为同一上游钱包，自动合并；手动拆分过的钱包写入 `ops_wallet_locks`，不再被自动合并。
5. 每个钱包取本次采样中**观察时间最新**的余额，和上次快照比较：
   - 余额下降 → 当日成本 +Δ；
   - 余额上升 → 当日充值 +Δ；
   - 观察时间不新于上次快照 → 丢弃。
6. `POST /api/v1/admin/accounts/today-stats/batch` 拉每个账号今日 `user_cost`，写入 `ops_daily_accounts`。
7. 倍率变化写入 `ops_multiplier_events`。

### 7.3 日成本级别

| `ops_daily_wallets.known` | 含义 | 报表来源 |
|---|---|---|
| 0 | 当天没有可用基线 | 未知 |
| 1 | 当天有基线但不是 0 点前采样 | `balance_partial` |
| 2 | 当天 0 点前已有快照 | `balance` |

### 7.4 利润聚合

- 钱包日成本扣除该钱包成员的手动成本后，按成员当天用户扣费占比分摊；无扣费时均摊。
- 手动成本优先于系统成本。
- 未知成本行不计入合计，单独汇总 `unknown_user_charge`。
- 共享钱包只计一次成本，避免多账号重复扣减。

### 7.5 限制

- 管理员 API 脱敏 `api_key`，无法精确判断共享钱包；只能 host + 余额指纹启发式 + 手动修正。
- 应用停机期间没有快照；停机跨天时，恢复后的第一次差额会落在恢复当天。
- `today-stats` 只提供今日数据，历史用户扣费只能在采样时点落库。
- 上游接口确实返回 404 / `unsupported` 的账号无法自动取余额（界面余额列显示「不支持」），只能手动补录。

### 7.6 主动探针与自动归并（v0.3.3）

- 默认每 15 分钟对过期账号强制探针一次；可通过 `force_probe_minutes` 调整，0 关闭。
- 强制探针会把上游真实余额写回 sub2api 快照，因此「余额指纹」不再受陈旧缓存影响。
- 同站点余额相同的钱包自动合并，避免多个钱包重复扣成本；手动拆分通过 `ops_wallet_locks` 锁定。
- 实测：aresaicode 三个账号、riyuexy 五个账号在强制探针后余额完全一致，自动合并为单个钱包。
