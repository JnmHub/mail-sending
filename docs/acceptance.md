# 验收清单

> 状态：**骨架项已完成，发信链路未开始**。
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

- [ ] 换票成功，`access_token` 长度 > 1000
- [ ] SMTP `AUTH` 返回 `235`
- [ ] 投递返回 250 且无被拒收件人
- [ ] IMAP `Sent` 能查到，`From` / `To` / `Subject` 正确
- [ ] 中文主题不乱码（base64 编码正确）

### B2. 内容（§10.2）

- [ ] 主题不含「测试」「test」
- [ ] `From` 有显示名，不是裸地址
- [ ] 显式 `Date` + `Message-ID`
- [ ] 纯文本 `charset=utf-8`
- [ ] 收件人在 `To`，`CC`/`BCC` 为空

### B3. 池化（§10.3）

- [ ] 连发 10 封自动切换账号
- [ ] `554` 账号进冷却，24h 内不再被选中
- [ ] `invalid_grant` 账号标记 `dead`
- [ ] 每日 0 点 `sent_today` 归零
- [ ] `refresh_token` 轮换后落盘

### B4. 收件方人工确认（§10.4）

- [ ] 收件箱可见，显示名正确
- [ ] 正文完整，链接可点
- [ ] 回复能回到发件邮箱

## C. 产品层实现清单（§20）

| # | 任务 | 验收 | 状态 |
|---|---|---|---|
| 1 | SQLite schema + 迁移 | 建表成功，`CHECK` 生效 | [x] |
| 2 | 发件账号导入 + 探活 | 50 个号全部 `verify` 通过 | 导入 50/50；探活 49/50（#1 被微软标记 abuse，已置 `dead`） |
| 3 | 收件人导入 + 去重 | 重复地址只留一个 | [ ] |
| 4 | 模板 CRUD + 复制 | 复制出 `X 副本`、`X 副本 2` | [ ] |
| 5 | 模板预览（iframe sandbox） | 带 `<script>` 的内容不执行 | [ ] |
| 6 | 发送前检查 | 主题含「测试」弹警告 | [ ] |
| 7 | 容量预估接口 | 120 收件人 / 2 账号 / 4 封 → 15 天 | [ ] |
| 8 | 队列生成 | 每个 job 只有 1 个收件人 | [ ] |
| 9 | 发送循环 | 按配额轮转，`To` 只有一个地址 | [ ] |
| 10 | 限流处理 | 触发 `554` 的账号 24h 不再被选 | [ ] |
| 11 | 断点续跑 | 杀掉进程重启，不重复发 | [ ] |
| 12 | 实时进度（SSE） | 界面数字实时跳 | [ ] |
| 13 | HTML 模式 | 同时带 `text/plain` 降级 | [ ] |
| 14 | 退信识别 | 主题含 `Undeliverable` 自动标 `bounced` | [ ] |

## D. 业务不变量测试（对应 §15 R1–R11）

| 规则 | 测试方式 | 状态 |
|---|---|---|
| R1 一封一个收件人 | 生成队列后断言 `to_email` 无逗号；SQLite `CHECK` 直插多地址应失败 | [x] 单测覆盖 |
| R2 CC/BCC 为空 | 解析发出的 MIME，断言无这两个头 | [ ] |
| R3 From == 登录账号 | 用 `+alias` 发信应 550；正常发信 `From` 地址等于账号 | [ ] |
| R4 日配额 | 超过 `day_quota` 后不再被选中 | [ ] |
| R5 任务配额 | `per_sender_cap` 生效，且与 R4 取 `min` | [ ] |
| R6 同账号间隔 | 两次发送间隔 ≥ `gap_seconds` | [ ] |
| R7 554 冷却 24h | 模拟 `554`，断言 `last_throttled_at` 与跳过逻辑 | [ ] |
| R8 invalid_grant 移除 | 模拟错误，断言 `dead` 且不再被选中 | 接口已实现，未单测 |
| R9 N 天去重 | 刚发过的收件人不进入新队列 | [ ] |
| R10 refresh_token 回写 | 模拟轮换，断言数据库已更新 | [x] 单测覆盖 |
| R11 跨日重置 | 伪造日期，断言 `sent_today = 0` | [ ] |

## E. 代码骨架验收（v0.1）

| 检查 | 命令 | 状态 |
|---|---|---|
| 前端类型检查 + 构建 | `cd ui && npm run build` | [x] 通过 |
| Rust 单元测试 | `cd src-tauri && cargo test` | [x] 7 passed |
| 无头 API | `MAILER_NO_WINDOW=1 cargo run` 后 `curl /api/mailer/health` | [x] 通过（端口 17399） |
| 导入 50 个账号 | 前端「导入账号」或 POST `/senders/import` | [x] 新增 50、重复导入 50 条全部跳过 |
| 单个账号换票 | POST `/senders/{id}/verify` | [x] 49/50 通过；#1 AADSTS70000 |
| Tauri 窗口 | `cargo run` | [x] 1280×820，shadcn 界面渲染正常 |
| 生产构建 | `npm run desktop:build -- --no-bundle` | [x] 嵌入 `ui/dist`，`custom-protocol` 生效 |
| 生产运行 + CORS | 启动 release 后页面 fetch `/health` | [x] `tauri.localhost` → 127.0.0.1:17321 成功 |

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

