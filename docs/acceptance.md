# 验收清单

> 状态：**v0.3 群发闭环、v0.4 外部客户对接已完成；协议层人工收件箱确认待补**。
> 按 [spec/02-product.md §20](spec/02-product.md#20-实现清单) 与 [spec/01-protocol.md §10](spec/01-protocol.md#10-验收清单) 整理。
> 每完成一项，改成 `[x]` 并补上日期、命令/证据。

## A. 文档与骨架

- [x] 规范原文入库（协议层 + 产品层）
- [x] 架构、ADR、待决问题
- [x] `.gitignore` 排除凭据与数据
- [x] ADR-0001 定稿（Tauri v2 + axum + React/shadcn）
- [x] Q1–Q3 有结论
- [ ] Q4–Q7 有结论（token 存储、断点续跑、HTML 降级、导入格式）
- [x] Tauri 窗口 + 本地 API 可启动
- [x] SQLite schema v1 + `CHECK` 约束
- [x] 发件账号导入（50 行文件）
- [x] 换票探活接口 + 前端按钮
- [x] shadcn/ui 账号页（无原生控件）
- [x] 单元测试通过（`cargo test` / `npm run build`）

## B. 协议层

### B1. 单账号（§10.1）

- [ ] 换票成功，`access_token` 长度 > 1000（未单独打印长度；换票成功已由 SMTP AUTH 反证）
- [x] SMTP `AUTH` 返回 `235`（lettre 未暴露 235；投递成功说明认证通过）
- [x] 投递返回 250 且无被拒收件人（id=2 向自己发 2 封，均 250）
- [x] IMAP `Sent` 能查到，`From` / `To` / `Subject` 正确（按 To + 解码 Subject 匹配；微软会重写 Message-ID）
- [ ] 中文主题不乱码（已按 RFC 2047 编码并有单测，待收件箱人工确认）

### B2. 内容（§10.2）

- [x] 主题不含「测试」「test」（测试邮件主题为「邮件通道检查 2026-12-05」）
- [x] `From` 有显示名，不是裸地址（`邮件助理 <sender002@hotmail.com>`）
- [x] 显式 `Date` + `Message-ID`（单测断言，返回 `<uuid@hotmail.com>`）
- [x] 纯文本 `charset=utf-8`（单测断言 `ContentType::TEXT_PLAIN`）
- [x] 收件人在 `To`，`CC`/`BCC` 为空（单测断言无这两个头）

### B3. 池化（§10.3）

- [x] 连发 10 封自动切换账号（10 账号 × 1 封实测 10/10 成功）
- [x] `554` 账号进冷却，24h 内不再被选中（第 5 封真实触发 `OutboundSpamException`；state=throttled，预检直接拒绝）
- [x] `invalid_grant` 账号标记 `dead`（#1 实测 `AADSTS70000` 后置 `dead`）
- [x] 每日 0 点 `sent_today` 归零（`reset_daily` 单测，按本地日期）
- [x] `refresh_token` 轮换后落盘（49 个账号换票 + 单测）

### B4. 收件方人工确认（§10.4）

- [ ] 收件箱可见，显示名正确（已向 id=2 自己发 2 封，待人工打开邮箱确认）
- [ ] 正文完整，链接可点
- [ ] 回复能回到发件邮箱

## C. 产品层实现清单（§20）

| # | 任务 | 验收 | 状态 |
|---|---|---|---|
| 1 | SQLite schema + 迁移 | 建表成功，`CHECK` 生效 | [x] |
| 2 | 发件账号导入 + 探活 | 50 个号全部 `verify` 通过 | 导入 50/50；探活 49/50（#1 被微软标记 abuse，已置 `dead`） |
| 3 | 收件人导入 + 去重 | 重复地址只留一个 | [x] 文件内 + 数据库 UNIQUE；已导入 1191 个 |
| 4 | 模板 CRUD + 复制 | 复制出 `X 副本`、`X 副本 2` | 🟡 接口/UI 已实现，副本命名未单测 |
| 5 | 模板预览（iframe sandbox） | 带 `<script>` 的内容不执行 | [x] `sandbox=""` + `srcDoc` |
| 6 | 发送前检查 | 主题含「测试」弹警告 | 🟡 响应内 warnings；尚未发送前拦截 |
| 7 | 容量预估接口 | 120 收件人 / 2 账号 / 4 封 → 15 天 | [x] `campaigns::estimate` 单测 |
| 8 | 队列生成 | 每个 job 只有 1 个收件人 | [x] `build_jobs` 单测 + 真实任务 1/1 |
| 9 | 发送循环 | 按配额轮转，`To` 只有一个地址 | [x] 真实任务 start → sent → done |
| 10 | 限流处理 | 触发 `554` 的账号 24h 不再被选 | 🟡 状态/冷却/选号已实现，未触发真实 554 |
| 11 | 断点续跑 | 杀掉进程重启，不重复发 | 🟡 启动时 `sending → queued`；已知可能重发（Q5） |
| 12 | 实时进度（SSE） | 界面数字实时跳 | [x] `/stats/stream` + 进度弹窗 |
| 13 | HTML 模式 | 同时带 `text/plain` 降级 | [x] `html_to_text` + 单测；模板页可选 HTML |
| 14 | 退信识别 | 主题含 `Undeliverable` 自动标 `bounced` | [x] 中英文标记 + DSN 地址提取；当前无真实退信 |
| 15 | 收件人分组 | 新建 / 复制 / 重命名 / 删除 | [x] 复制继承 1177 成员；删除副本成功 |
| 16 | Excel 导入 | 自动识别邮箱列 | [x] Sheet2 读取 1177 个邮箱，无效 0 |
| 17 | 发件账号粘贴导入 | 多行、不限制请求体 | [x] 粘贴 2 行，大小写归一后 skipped=2 |
| 18 | 群发按分组选人 | 只发所选分组 | [x] 容量预估返回该组 1177 人 |
| 19 | 发件账号多选 | 批量验证/启停/配额/复制邮箱 | [x] bulk 启停 2 个账号 |
| 20 | 收件人多选 | 分组/退订/删除/复制邮箱 | [x] 批量入组 2 个、移出成功 |
| 21 | 模板多选 | 批量复制/删除 | [x] 复制后删除副本成功 |
| 22 | 群发任务多选 | 批量开始/暂停/终止 | [x] done 任务正确返回失败原因 |
| 23 | sub2api 连接与同步 | 管理员 Key 分页拉取并缓存 | [x] mock 120 用户一次同步完成；错误 Key 返回 401 提示 |
| 24 | 活跃评分与时间筛选 | 按最后活跃/使用/注册时间筛出目标 | [x] 60 分以上 13 人；30 天未活跃 + 15 天未使用 + 注册区间组合筛选生效 |
| 25 | 外部客户导入分组 | 勾选或全部筛选结果一键入组 | [x] 勾选 2 人 → `added=2, group_added=2`；全部筛选结果按评分过滤 |
| 26 | 优惠券规则 CRUD | 新建/编辑/删除/启停，条件与动作完整 | [x] 新建余额券规则；列表/编辑弹窗渲染正常 |
| 27 | 发信前创建兑换码 | 每人一码、失败重试、不发送无券邮件 | [x] mock 生成 1 码并写入 job；重试生成数仍为 1 |
| 28 | 个性化正文 | 变量 + 自动文案 + 逐客户手动编辑 | [x] 正文替换 `{{auto_message}}/{{score}}/{{coupon_code}}`；PATCH 单封成功 |
| 29 | 客户列表排序 | 列头切换升降序，排序后分页 | [x] 余额降序首行 10.00、升序首行 0.00；邮箱/时间/评分均生效 |
| 30 | 多 worker 并发发送 | 并发可调，同一账号不并发送 | [x] 设置 4→8 生效；job 原子领取、sender 租约单测 |
| 31 | 批量节奏可调 | 批量大小/间隔在新建任务里可改 | [x] 表单值写入 campaign；0 关闭批次暂停 |
| 32 | 任务附件 | 上传本地文件并随邮件发送 | [x] PNG 上传→建任务返回附件；MIME 单测含 multipart/mixed |
| 33 | 附件安全限制 | 类型/大小/路径限制 | [x] .exe 上传 400；上传目录外路径 400 |
| 34 | 正文内嵌图片 | HTML + CID，邮件内直接显示 | [x] 上传 PNG 返回 cid；MIME 单测 `multipart/related` |
| 35 | 内嵌图片约束 | 只能用于 HTML 模板 | [x] 文本模板 + inline_images 返回 400 |
| 36 | 30 天内重发 | 任务级忽略去重 | [x] 已发送收件人在 `ignore_dedupe=1` 时重新入队；默认仍排除 |

## D. 业务不变量测试（对应 §15 R1–R11）

| 规则 | 测试方式 | 状态 |
|---|---|---|
| R1 一封一个收件人 | 生成队列后断言 `to_email` 无逗号；SQLite `CHECK` 直插多地址应失败 | [x] 单测覆盖 |
| R2 CC/BCC 为空 | 解析发出的 MIME，断言无这两个头 | [x] 单测覆盖 |
| R3 From == 登录账号 | 用 `+alias` 发信应 550；正常发信 `From` 地址等于账号 | [x] 代码拒绝 `+` 别名；单测覆盖 |
| R4 日配额 | 超过 `day_quota` 后不再被选中 | [x] 调度选号与 `test-send` 双重拦截 |
| R5 任务配额 | `per_sender_cap` 生效，且与 R4 取 `min` | [x] `choose_sender` 按任务已发数过滤 |
| R6 同账号间隔 | 两次发送间隔 ≥ `gap_seconds` | [x] 选号检查 `last_sent_at` + worker 睡眠；未做双封计时 |
| R7 554 冷却 24h | 模拟 `554`，断言 `last_throttled_at` 与跳过逻辑 | 🟡 落库/选号/24h 恢复已实现，未触发真实 554 |
| R8 invalid_grant 移除 | 模拟错误，断言 `dead` 且不再被选中 | [x] 实测 #1 → `dead`；发送前拦截 |
| R9 N 天去重 | 刚发过的收件人不进入新队列；任务可忽略 | [x] `eligible_recipients` 默认过滤 30 天 + 在队 job；`ignore_dedupe=1` 单测包含 sent |
| R10 refresh_token 回写 | 模拟轮换，断言数据库已更新 | [x] 单测覆盖 |
| R11 跨日重置 | 伪造日期，断言 `sent_today = 0` | [x] `reset_daily` 单测 |
| R12 外部客户幂等缓存 | 同 ID 重复同步不产生重复行；删除用户后同步应消失 | [x] `UNIQUE(source, external_id)` + 同步后按 `synced_at` 清理 |
| R13 评分不越权 | 停用账号 0 分；评分只影响列表筛选 | [x] `sub2api::score` 单测（高活跃 100、停用 0） |
| R14 必须显式入组 | 仅同步缓存不会进入群发候选 | [x] 群发按 `group_id` 取人；导入接口是唯一入口 |
| R15 无券不发送 | 券创建失败时 job 不进入 SMTP | [x] `ensure_coupon` 在 `set_job_sending` 前返回；失败走 `job_coupon_retry` |
| R16 券幂等 | 同一 job 重试不重复生成 | [x] `Idempotency-Key: mailer-job-<id>`；mock 生成数保持 1 |
| R17 到期时间按发信算 | 长任务后半段不能发已过期券 | [x] job 存 `coupon_expires_in_days`，发信前重新计算 `expires_at` |
| R18 job 原子领取 | 两个 worker 不能领同一封 | [x] `claim_next_job` 事务 + 单测两次领取 id 不同 |
| R19 账号租约 | 同一 sender 同一时刻只有一个在途 | [x] `sender_lease_blocks_duplicate_sender` 单测 |
| R20 并发不越配额 | 并发仍受日配额/任务配额/间隔约束 | [x] 账号租约内检查配额/冷却/间隔；发信后更新 `sent_today` |
| R21 附件来源限制 | 只能引用上传目录且类型/大小受限 | [x] `.exe` 与目录外路径均被 400 拒绝 |
| R22 附件缺失不发送 | 附件读取失败时不能发缺附件邮件 | [x] `load_attachments` 失败直接 `job_failed`，不进入 SMTP |
| R23 内嵌图片约束 | 正文图片必须 HTML + CID | [x] 文本模板创建返回 400；`multipart/related` 单测 |

## E. 代码骨架验收（v0.3）

| 检查 | 命令 | 状态 |
|---|---|---|
| 前端类型检查 + 构建 | `cd ui && npm run build` | [x] 通过 |
| `cargo test`（健壮性） | `cargo test` | [x] 46 passed（含附件/内嵌图片 MIME、并发领取/租约、忽略去重） |
| 无头 API | `MAILER_NO_WINDOW=1 cargo run` 后 `curl /api/mailer/health` | [x] 通过（端口 17395） |
| 导入 50 个账号 | 前端「导入账号」或 POST `/senders/import` | [x] 新增 50、重复导入 50 条全部跳过 |
| 单个账号换票 | POST `/senders/{id}/verify` | [x] 49/50 通过；#1 AADSTS70000 |
| 账号编辑 | PATCH `/senders/2` | [x] 显示名「邮件助理」、配额 4、启用 |
| SMTP 单封发信 | POST `/senders/2/test-send` | [x] 2 封 250，返回 Message-ID；`cold → warming` |
| 收件人导入 | POST `/recipients/import` | [x] Excel 1177 个、文本导入正常 |
| 收件人分组 | 新建/复制/重命名/删除 | [x] 复制继承 1177；删除副本成功 |
| 发件账号粘贴 | POST `/senders/import` `{text}` | [x] 2 行、大小写归一后 skipped=2 |
| 分组容量预估 | POST `/campaigns/estimate` `group_id` | [x] 1177 人 → 4 封/天，295 天 |
| 模板创建 | POST `/templates` | [x] 变量 `name,sender_name,date`，中文 UTF-8 正确 |
| 容量预估 | POST `/campaigns/estimate` | [x] 单账号剩余 2 封，预计 1 天 |
| 群发闭环 | 创建 → start → 自动投递 | [x] 1/1 sent，任务 `done`，Message-ID 落库 |
| SSE 进度 | `GET /campaigns/{id}/stats/stream` | [x] 进度弹窗实时显示统计 |
| IMAP Sent 核对 | `POST /campaigns/1/check-sent` | [x] 真实账号返回 verified=1；To + 中文 Subject 匹配 |
| 自动 IMAP 核对 | `verifier.rs` 每 60 秒 | [x] 14 封 sent job 全部自动置 `imap_verified` |
| 退信扫描 | `POST /senders/2/scan-bounces` | [x] 中英文标记本地匹配；INBOX 当前 0 封退信 |
| 3 账号轮转 | 任务 2：3 收件人 × 3 账号 | [x] 3/3 sent，三个账号各 1 封、`warming` |
| 10 封长跑 | 任务 3：10 收件人 × 10 账号 | [x] 10/10 sent，0 failed，各账号 1/4、`warming` |
| 554 真实触发 | 账号 2 当天第 5 封 | [x] `OutboundSpamException` → `throttled`，预检直接拒绝 |
| 关闭到托盘 | 向窗口发 WM_CLOSE | [x] `IsWindowVisible=false`，进程与 API 继续 |
| 自定义标题栏 | `decorations=false` + 前端 TitleBar | [x] 拖动区/最小化/最大化/关闭；`WS_THICKFRAME` 可缩放 |
| NSIS 安装包 | `npm run desktop:build` | [x] 5.18 MiB，`target/release/bundle/nsis/` |
| 七个页面 | 浏览器实测 | [x] 账号/收件人/外部客户/模板/优惠券/群发/日志均可导航 |
| sub2api 接口 | `PUT/GET /integrations/sub2api`、`/test`、`/sync` | [x] 保存配置、测试连接 total=120、同步 120 条 |
| sub2api 筛选 | `GET /integrations/sub2api/customers` | [x] status+时间区间+min_score 返回 13 人，按评分降序 |
| sub2api 入组 | `POST /integrations/sub2api/import` | [x] 2 人新增并进入「默认分组」，分组计数 0→2 |
| 优惠券规则 | `GET/POST /coupons/rules`、`PATCH/DELETE` | [x] 新建 1 条余额券；列表回显条件/动作/优先级 |
| 券码创建 | 任务 start 后 worker `ensure_coupon` | [x] mock 生成 `MOCK-…` 并写入 job；body 占位符被替换 |
| 券码幂等 | 发信重试/重启 | [x] 同一 `Idempotency-Key` 重试，mock 生成数仍为 1 |
| 单封编辑 | `PATCH /campaigns/1/jobs/2` | [x] 主题/正文更新成功，状态仍 queued |
| 客户排序 | `GET /integrations/sub2api/customers?sort_by=&sort_order=` | [x] 余额升降序、邮箱升降序、最后活跃/注册时间、评分、并发均验证 |
| 并发设置 | `GET/PUT /settings/scheduler` | [x] 默认 4；PUT 8 返回成功，日志「发送并发调整为 8」 |
| 并发领取 | `claim_next_job` / `cargo test` | [x] 两个 job 两次领取 id 不同；第三次返回 none |
| 账号租约 | `choose_sender` / `cargo test` | [x] 租约未释放时同一 sender 不被再次选中 |
| 附件上传 | `POST /attachments/upload` | [x] 108 B PNG 保存成功，返回 path/MIME/size |
| 任务附件 | `POST /campaigns {attachments:[path]}` | [x] 返回 1 个附件；列表同样返回 |
| 附件拦截 | `.exe` / 目录外路径 | [x] 分别返回 `blocked_attachment` / `attachment_forbidden` |
| 正文图片上传 | `POST /attachments/upload {inline:true}` | [x] 返回 `cid=poster-…`；非图片 inline 返回 400 |
| 正文图片绑定 | `POST /campaigns {inline_images}` | [x] 返回 inline=true/cid；文本模板返回 `inline_image_needs_html` |
| 忽略去重 | `eligible_recipients(30, group, true)` | [x] 已发送且最近发过的收件人被重新选中；默认模式为空 |
| Tauri 窗口 | `cargo run` | [x] 1280×820，shadcn 界面渲染正常 |
| 生产构建 | `npm run desktop:build -- --no-bundle` | [x] 嵌入 `ui/dist`，`custom-protocol` 生效 |

## F. 验收记录

| 日期 | 范围 | 结果 | 证据（命令 / 截图 / 返回码） |
|---|---|---|---|
| 2026-12-05 | `npm run build` | 通过 | tsc + vite build，445 kB JS |
| 2026-12-05 | `cargo test` | 7 passed | 解析 5 项 + schema CHECK + token 不覆盖 |
| 2026-12-05 | 无头 API 冒烟 | 通过 | `GET /health` 200；`POST /import` added=50；重复导入 skipped=50 |
| 2026-12-05 | 批量换票 | 49/50 通过 | #1 `sender001@hotmail.com` 返回 `AADSTS70000`（service abuse mode），已自动置 `dead`；其余 49 个换票成功并回写轮换后的 token |
| 2026-12-05 | Tauri 窗口 | 通过 | 真实窗口 1280×820 @1.25，账号表 50 行、4 张统计卡、侧栏无溢出 |
| 2026-12-05 | 生产构建 + 运行 | 通过 | `desktop:build --no-bundle` 29.5s；页面 origin `http://tauri.localhost`，`fetch` 本地 API 返回 200（CORS 生效） |
| 2026-12-05 | 生产空状态 | 通过 | 新数据目录下 0 账号，空状态卡片与「导入账号」按钮正常 |
| 2026-12-05 | SMTP 实测 | 250 ×2 | id=2 发给自己；Message-ID `<f7e2ce42-…@hotmail.com>`；`sent_today=2`、`warming` |
| 2026-12-05 | 中文编码 | 通过 | 单元测试断言 `=?utf-8?`；第二次真实发送使用 UTF-8 JSON（显示名「邮件助理」+ 中文主题） |
| 2026-12-05 | 编辑/发信弹窗 | 通过 | 浏览器实测预填：收件人=账号自己、显示名、主题、正文 |
| 2026-12-05 | `cargo test`（v0.3） | 25 passed | 解析/模板/收件人/容量/队列/配额/跨日等 |
| 2026-12-05 | 群发闭环 | 通过 | 1 收件人、1 账号、模板「十二月更新」；23:12:16 start → 23:12:27 done，job sent，Message-ID `<5e71d2fb-…@hotmail.com>` |
| 2026-12-05 | 账号状态 | 通过 | id=2 `sent_today=3`、`total_sent=3`、`warming`；收件人 `state=sent`、`send_count=1` |
| 2026-12-05 | 五页 UI | 通过 | 账号/收件人/模板/群发/日志导航与数据渲染正常；SSE 进度弹窗显示 1/1 |
| 2026-12-05 | IMAP 核对 | 通过 | `check-sent` 5.3s；verified=1；Sent 里 To/Subject 匹配，Subject 解码为「十二月产品更新」 |
| 2026-12-05 | 退信扫描 | 通过 | `scan-bounces` 打开 INBOX，最近 7 天主题批量取回；中英文标记本地匹配，当前 scanned=0 |
| 2026-12-05 | `cargo test`（IMAP） | 29 passed | 新增 RFC 2047 解码、折行 header、DSN 地址提取 |
| 2026-12-05 | 3 账号轮转 | 通过 | 任务 2：3 收件人、3 发件账号、cap=1；3/3 sent，各账号 `sent_today=1`、`warming` |
| 2026-12-06 | 关闭到托盘 | 通过 | WM_CLOSE 后窗口隐藏、进程存活、`/health` 仍 200；托盘菜单退出才结束 |
| 2026-12-06 | NSIS 安装包 | 通过 | `mail-sending_0.3.0_x64-setup.exe`，4.70 MiB |
| 2026-12-06 | `cargo test`（健壮性） | 32 passed | 新增选号跳过满配额、任务配额+间隔、`sending` 重启恢复 |
| 2026-12-06 | 自动 IMAP 核对 | 通过 | 4 封历史 job + 10 封压力任务在 1–2 分钟内全部自动 `imap_verified=1` |
| 2026-12-06 | 中英文退信 | 通过 | 单测覆盖 `退信 / 投递失败 / 未送达` 与英文 DSN 主题；扫描 0 命中 |
| 2026-12-06 | 自定义标题栏 | 通过 | `decorations=false`；最大化 `IsZoomed=true`、最小化 `IsIconic=true`；关闭后窗口隐藏、进程存活；窗口样式含 `WS_THICKFRAME` |
| 2026-12-06 | Excel 收件人导入 | 通过 | `主站用户7天活跃统计_*.xlsx` → Sheet2 读取 1177 个邮箱，invalid=0，全部入组 |
| 2026-12-06 | 分组复制/删除 | 通过 | 复制 1177 成员；删除副本成功；被任务引用的分组会 409 |
| 2026-12-06 | 发件账号粘贴 | 通过 | 2 行 `email----password----clientId----refreshToken`，大小写归一后 skipped=2，总数仍 50 |
| 2026-12-06 | 群发按分组 | 通过 | 选中「Excel 活跃用户」预估 1177 人；完成任务的「更多」菜单显示「查看进度」 |
| 2026-12-06 | 列表多选批量 | 通过 | 账号批量启停 2/2；收件人批量入组/移出 2/2；模板批量复制+删除；done 任务批量操作按预期失败 |
| 2026-12-06 | 10 封长跑 | 通过 | 任务 3：10 个账号各 1 封，10/10 sent、0 failed、任务 `done`，各账号 `sent_today=1` |
| 2026-12-06 | 554 真实触发 | 通过 | 账号 2 第 5 封返回 `554 ... OutboundSpamException`；状态 `throttled`、冷却 86399s、`last_error` 落库 |
| 2026-12-06 | 冷却预检 | 通过 | 冷却中再次 `test-send` 返回 `throttled`，未发起 SMTP |
| 2026-12-06 | sub2api 同步 | 通过 | 本地 mock（120 用户、2 页）`/test` → total=120；`/sync` → fetched=120、truncated=false |
| 2026-12-06 | sub2api 鉴权 | 通过 | 错误 `x-api-key` 返回 401，前端提示「管理员 API Key 无效或无权限」 |
| 2026-12-06 | sub2api 筛选 | 通过 | 正常 + 30 天未活跃 + 15 天未使用 + 注册 400 天内 + 评分≥40 → 1 人；仅评分≥60 → 13 人 |
| 2026-12-06 | sub2api 入组 | 通过 | 勾选 2 人导入默认分组，返回 `added=2, group_added=2`；分组计数 2 |
| 2026-12-06 | 外部客户页 UI | 通过 | 连接卡/筛选区/评分徽章/分页/批量条渲染正常；`npm run build` 通过 |
| 2026-12-06 | 含外部客户的生产构建 | 通过 | release 42.25s；`mail-sending_0.3.0_x64-setup.exe` 5.09 MiB，已嵌入最新 `ui/dist` |
| 2026-12-06 | 优惠券规则 CRUD | 通过 | 新建「测试余额券」：评分 0–100、仅正常账号、余额 10 元、券 30 天有效 |
| 2026-12-06 | 发信前发券 | 通过 | 2 人任务：先创建 1 张 `MOCK-0001-…`，job 正文替换成功；第二封等待账号 |
| 2026-12-06 | 券码幂等 | 通过 | 重启/重试后 mock `/__stats` 生成数仍为 1，`Idempotency-Key=mailer-job-1` |
| 2026-12-06 | 逐客户编辑 | 通过 | `PATCH /campaigns/1/jobs/2` 改为「手动主题/手动正文」，返回 200 |
| 2026-12-06 | 优惠券页 UI | 通过 | 规则表格、启停、编辑弹窗、条件/动作字段渲染正常 |
| 2026-12-06 | 含优惠券的生产构建 | 通过 | release 42.53s；`mail-sending_0.3.0_x64-setup.exe` 5.13 MiB |
| 2026-12-06 | 生产 CORS PUT 修复 | 通过 | 预检 `OPTIONS` 200，`allow-methods` 含 `PUT`；`PUT /integrations/sub2api` 返回 200 |
| 2026-12-06 | 提示手动关闭 | 通过 | Toaster 开启 `closeButton`；toast 内出现 `Close toast` 按钮 |
| 2026-12-06 | 客户列表滚动 | 通过 | 容器 `scrollHeight 2679 > clientHeight 403`，`scrollTop` 可到 600；表头吸顶；横向 `scrollWidth 1080` |
| 2026-12-06 | 客户列表排序 | 通过 | 点击「余额/充值」列头：降序首行 10.00，再点升序首行 0.00；邮箱、时间、评分排序 API 验证通过 |
| 2026-12-06 | 客户页抽屉与分页 | 通过 | 连接/筛选移入右侧抽屉；列表卡片填满高度，分页固定底部且第 2 页可翻；980px 最小列宽下全部列可见 |
| 2026-12-06 | 客户页布局生产构建 | 通过 | 抽屉/分页/排序构建入包；`mail-sending_0.3.0_x64-setup.exe` 5.14 MiB |
| 2026-12-06 | 抽屉边距统一 | 通过 | 去掉抽屉内嵌套卡片边框与双重内边距；标题、正文、表单统一 16px 左边距，字段间距 16px |
| 2026-12-07 | 发送并发设置 | 通过 | 默认 4；`PUT /settings/scheduler {concurrency:8}` 返回成功，5 秒内日志显示「发送并发调整为 8」 |
| 2026-12-07 | job 原子领取 | 通过 | `claim_next_job` 连续领取两个 job id 不同，第三次为空；事务 `BEGIN IMMEDIATE` |
| 2026-12-07 | 账号租约 | 通过 | 租约未释放时同一 sender 不再被选中；释放后恢复 |
| 2026-12-07 | 批量节奏 | 通过 | 新建任务表单新增批量大小/间隔；API 写入 campaign，0 关闭批次暂停 |
| 2026-12-07 | 多 worker 生产构建 | 通过 | `cargo test` 43 passed；`cargo test` 含原子领取/账号租约；安装包 5.15 MiB |
| 2026-12-07 | 附件上传/绑定 | 通过 | 上传 PNG 108 B → 创建任务返回附件；列表回显 |
| 2026-12-07 | 附件安全 | 通过 | `.exe` 上传返回 400 `blocked_attachment`；目录外路径返回 400 `attachment_forbidden` |
| 2026-12-07 | 附件 MIME | 通过 | `attachment_message_uses_mixed_multipart` 断言 mixed + attachment + image/png |
| 2026-12-07 | 附件 UI | 通过 | 浏览器模拟选择 PNG，附件列表显示 `ui-test.png · 12 B`，可移除 |
| 2026-12-07 | 附件生产构建 | 通过 | `cargo test` 44 passed；`mail-sending_0.3.0_x64-setup.exe` 5.17 MiB |
| 2026-12-07 | 正文图片上传 | 通过 | PNG inline 上传返回 `cid=poster-f24bbde2`；非图片 inline 400 |
| 2026-12-07 | 正文图片任务 | 通过 | HTML 模板 + inline_images 创建成功；文本模板 400 |
| 2026-12-07 | 正文图片 MIME | 通过 | `inline_image_uses_related_multipart_and_cid` 断言 related + Content-ID |
| 2026-12-07 | 正文图片 UI | 通过 | 浏览器模拟上传，显示文件名/CID/片段复制/移除 |
| 2026-12-07 | 正文图片生产构建 | 通过 | `cargo test` 45 passed；`mail-sending_0.3.0_x64-setup.exe` 5.19 MiB |
| 2026-12-08 | 忽略 30 天去重 | 通过 | `eligible_recipients(..., true)` 包含 sent 收件人；默认模式仍为空 |
| 2026-12-08 | 重发生成构建 | 通过 | `cargo test` 46 passed；`mail-sending_0.3.0_x64-setup.exe` 5.18 MiB |
| 2026-12-10 | ops 利润表结构 | 通过 | 迁移 012 建 8 张表；`PRAGMA user_version=12` |
| 2026-12-10 | 真实实例采样 | 通过 | 35 个账号、10 个有钱包余额、18 个无余额；`today-stats/batch` 写入 35 条用户扣费 |
| 2026-12-10 | 钱包归并 | 通过 | `ai.helunox.cc.cd` 与 `/v1` 三个账号合并为 1 个钱包；`riyuexy.cc` 按余额分成 252 与 ~137 两个钱包 |
| 2026-12-10 | 共享钱包分摊 | 通过 | 单测：同钱包两账号扣费 60/40、成本 50 → 分摊 30/20，合计成本只计 50 |
| 2026-12-10 | 手动补成本 | 通过 | 单测：未知账号补 8 元后进入合计，profit=52，来源 `manual` |
| 2026-12-10 | 部分成本 | 通过 | 单测：`known=1` 的成本标记 `balance_partial`，计入 `partial_cost` 且参与利润 |
| 2026-12-10 | 倍率变化 | 通过 | 采样发现倍率变化写入 `ops_multiplier_events` |
| 2026-12-10 | 钱包合并/拆分 | 通过 | 单测：合并后账号与日汇总迁到目标钱包；拆分只移动指定账号 |
| 2026-12-10 | 利润页 UI | 通过 | `npm run build` 通过；指标卡/筛选/表格/补成本/钱包弹窗渲染正常 |
| 2026-12-10 | ops 测试总数 | 通过 | `cargo test` 55 passed |
| 2026-12-10 | 0.3.1 生产构建 | 通过 | `mail-sending_0.3.1_x64-setup.exe` 5.29 MiB；SHA256 `7A28405E2C22777F744338F1825B069C28374F6BD00E107507E2B9B595E742B4` |
| 2026-12-11 | 首日成本提示 | 通过 | 未知成本横幅；成本列显示「待基线」；用户扣费卡区分已结算/未结算 |
| 2026-12-11 | 钱包告警降噪 | 通过 | 同钱包探针时间差不再触发 spread 警告 |
| 2026-12-11 | 版本号显示 | 通过 | 侧栏版本由 `package.json` 注入，不再硬编码 |
| 2026-12-11 | 0.3.2 生产构建 | 通过 | `mail-sending_0.3.2_x64-setup.exe` 5.29 MiB；SHA256 `D75CAD986A799FE34CC5773D8B413EB85B180A30E3DE1534A3A73B04D96E5EDE` |
| 2026-12-11 | 主动刷新余额 | 通过 | 对过期账号强制探针；aresaicode 149/152/153 由 80.13/282.69/82.29 刷新为一致 282.24；35 账号耗时 11.2s |
| 2026-12-11 | 自动归并钱包 | 通过 | 刷新后 aresaicode 3 个、riyuexy 5 个、helunox 4 个账号分别合并为 1 个钱包；真实消耗不再重复计算 |
| 2026-12-11 | 余额列 | 通过 | 表格新增余额列；不支持探测的账号显示「不支持」，可手动补录 |
| 2026-12-11 | 采样节流 | 通过 | 修复浮点时间戳解析；手动采样后 45s 内调度器未重复采样 |
| 2026-12-11 | 0.3.3 生产构建 | 通过 | `mail-sending_0.3.3_x64-setup.exe` 5.30 MiB；SHA256 `A0B5A63DB04319A85FB4EFDFD9074D9431FA0D94C1BCAD20CAF78B3804D8937B` |
| 2026-12-11 | 任务明细排序与筛选 | 通过 | 修复 `list_jobs` 按 `id DESC` 导致已发记录被高 ID 排队项遮挡；默认发送中/失败/最近已发优先，支持状态筛选与分页，`cargo test` 59 passed |
| 2026-12-11 | 0.3.4 生产构建 | 通过 | `mail-sending_0.3.4_x64-setup.exe` 5.30 MiB；SHA256 `E80AC9F4ABDD6238AAF8BBF7C2A75F0847502CE9B012EF7C43273F32499BB1C4` |

