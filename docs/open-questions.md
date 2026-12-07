# 待决问题

> 状态：全部已定/已实现；Q4 按需求方决定**不做**（继续明文 SQLite）。
> 规范没覆盖的问题记在这里，确认后回填 `docs/spec/` 或 ADR。

## 已解决

| # | 问题 | 结论 | 记录 |
|---|---|---|---|
| Q1 | GUI 框架 | **Tauri v2**（WebView2） | [ADR-0001](decisions/0001-rust-gui-stack.md) |
| Q2 | 前后端通道 | **本地 HTTP**（axum `127.0.0.1:17321`）+ REST；开发期 Vite 代理 `/api` | ADR-0001 |
| Q3 | 凭据文件来源 | 源文件 `workbuddy-proto-20261113/run/outlook-mailboxes.txt`；已复制到本仓库 `run/`（gitignore）。解析顺序见 [architecture.md §2.2](architecture.md#22-数据与凭据路径) | architecture |
| Q8 | `jobs.status` 缺 `aborted` | schema 已加入 `aborted` 并加 `CHECK` | `migrations/001_init.sql` |
| Q4 | refresh_token 存储 | **不做加密**：按规范明文 SQLite（需求方决定） | `docs/open-questions.md` |
| Q5 | 断点续跑 | 启动时把 `sending` 退回 `queued` 并 `attempts+1`（§17.4）；结果未知可能重发的风险保留 | `db::recover_sending_jobs` |
| Q6 | HTML 纯文本降级 | 自动用 `templates::html_to_text` 生成；模板仍只存 HTML | `src/templates.rs` |
| Q7 | 收件人导入/去重 | 文本/CSV/Excel（自动找邮箱列）、分组与复制、大小写归一；N 固定 30 天 | `src/recipients.rs` + `excel.rs` |
| Q9 | 暂停/终止语义 | 暂停不打断已取出的 job；终止把剩余 `queued → aborted`，不可恢复 | `scheduler.rs` + `api.rs` |
| Q11 | 并发模型 | 多 worker（默认 4，可调 1–20）+ 账号租约 + job 原子领取 | `scheduler.rs` |
| Q13 | 变量校验 | 白名单 `email/name/sender_name/date`，其他变量保存时拒绝 | `templates::validate` |
| Q10 | IMAP 核对 | 自动 + 手动 Sent 核对、中英文退信扫描已实现 | `src/imap_check.rs` + `verifier.rs` |
| Q12 | 关闭窗口后继续发信 | 关闭 = 隐藏到托盘，worker 继续；托盘「退出」结束进程 | `src/lib.rs` |
| Q20 | sub2api 对接 | 管理员 API Key（`x-api-key`）读 `/api/v1/admin/users`；客户本地缓存，按时间/评分筛选后显式导入分组 | `src/sub2api.rs` + [architecture.md §2.9](architecture.md#29-sub2api-外部客户v04) |
| Q21 | 优惠券发放 | 用 sub2api 兑换码（balance/concurrency/subscription/invitation）；规则在入队时匹配，发信前幂等创建 | `src/coupons.rs` + [architecture.md §2.10](architecture.md#210-优惠券规则与发信前创建v05) |

## P0 · 阻塞完整链路

### Q4. `refresh_token` 如何存储？

- 现状：按规范明文存 SQLite（`senders.refresh_token`）。
- 建议：Windows Credential Manager（`keyring` crate）存 token，SQLite 只存引用；至少提供「加密存储」开关。
- 风险：偏离规范；换机需重新导入。
- 状态：**不做**（需求方 2026-12-06 决定）。继续按规范明文存 SQLite，依赖本机磁盘权限。

### Q5. 断点续跑时，`sending` 状态的 job 怎么处理？

- 规范 §17.4 直接退回 `queued`，但可能重复发送「已发出但没来得及落库」的邮件。
- 建议：退回前用 IMAP 查 `Sent` 确认；或标记 `needs_review` 让用户决定。v1 可先按规范实现并记录风险。
- 状态：按规范实现（已记录风险）。

### Q6. HTML 模板的 `text/plain` 降级怎么生成？

- 规范 §16.1 要求必须带降级，但没规定来源。
- 选项：① 自动转换（`html2text`）；② 模板里额外存一份 plain；③ 用户手填。
- 建议：① 自动生成 + 编辑器可改（需要给 `templates` 加 `body_text` 字段）。
- 状态：采用 ① 自动转换（`html_to_text`）；暂未加 `body_text` 字段。

### Q7. 收件人导入格式与去重规则

- 规范只说粘贴 / .txt / .csv，`name`、`tags` 可选。
- 需要定：CSV 是否有表头、列顺序、分隔符；`tags` 是导入级还是行级；N 天去重的 N 是否可配。
- 建议：一行一个地址；CSV 支持 `email,name,tags` 无表头 + 自动识别表头；N 全局默认 30，可按任务覆盖。
- 状态：已实现文本/CSV/Excel 导入、分组（含复制）、大小写归一；N 暂固定 30。

## P1 · 不阻塞但需尽早定

### Q9. 暂停/终止的语义

- 暂停：停止取新 job，正在发的那封是否等它发完？
- 终止：`aborted` 的 job 是否还能「恢复」？
- 建议：暂停等当前封完成；终止不可恢复，但保留日志。
- 状态：已按此实现（暂停不打断已取出的 job；终止把剩余 `queued → aborted`）。

### Q10. IMAP 核对是否进 v1？

- 规范标「可选，但强烈建议」。
- 建议：v1 提供手动「核对已发送」按钮 + 退信扫描；自动逐封核对放 v2（成本高、偶发 `SSLEOFError`）。
- 状态：v0.3 已实现自动 + 手动 Sent 核对，以及中英文退信扫描。

### Q11. 多任务并发模型

- 同一时刻允许多少个 campaign？多个 worker 并发时，同一发件账号仍只能有一个在途请求。
- 建议：默认 4 个 worker，可在「群发任务」页顶部调整 1–20；任务按账号配额轮转。
- 状态：已实现多 worker + 进程内 sender 租约 + `claim_next_job` 事务领取；改动并发 5 秒内生效。

### Q12. 关闭窗口后是否继续发信？

- Tauri 需要托盘 + 阻止退出 + 后台任务。
- 建议：默认最小化到托盘继续；明确退出时暂停。
- 状态：v0.3 已实现：关闭窗口隐藏到托盘，发信继续；托盘「退出」才结束进程。

### Q13. 「变量未定义」如何判定？

- 规范 §16.5 要求变量未定义阻止保存。需要固定变量白名单（`email`/`name`/`sender_name`/`date`），其他 `{{x}}` 视为错误？
- 建议：白名单外一律报错并列出变量名。
- 状态：已实现白名单校验（保存时报错）。

## P2 · 后续

| # | 问题 | 建议 |
|---|---|---|
| Q14 | 退订是全局黑名单还是按活动 | 全局，`recipients.state = unsubscribed` |
| Q15 | `events` 日志保留多久 | 90 天，启动时清理 |
| Q16 | 打包/签名/自动更新是否 v1 | v1 只出免安装压缩包 |
| Q17 | 日配额重置用哪个时区 | 本机时区（规范），界面显示下次重置时间 |
| Q18 | 参考代码疑似笔误（`campaign_['sent']`、`send_count`） | 已记入 [architecture.md](architecture.md#5-参考实现的注意事项)，实测后回填规范修订记录 |
| Q19 | 本地 API 鉴权 | 随机 token + 校验 `Origin`，防止本机其他页面调用 |

## 实现备注

- 前端技术栈已按需求方要求定为 **React + Vite + Tailwind + shadcn/ui**，所有控件必须用 shadcn 组件。
- 数据库路径与规范不同（`%APPDATA%\mail-sending\mailer.db`），原因见 [architecture.md §2.2](architecture.md#22-数据与凭据路径)。
- 导入默认**不覆盖**已有 `refresh_token`，避免把轮换后的新 token 用旧文件覆盖（R10）；需要覆盖时显式勾选。
- v0.2 已接 SMTP：lettre 必须显式 `Mechanism::Xoauth2`；`554 + OutboundSpamException` 落 24h 冷却。
- `POST /senders/{id}/test-send` 是**规范外调试端点**，会真实发信并计入配额，后续由 campaign 复用同一 `smtp::send`。
- 中文主题/显示名按 RFC 2047 编码，单元测试已断言；收件箱人工确认（B4）仍待做。
- v0.3 队列在 start 时一次性生成全部收件人 job，配额在调度时按当天计算；与规范 §17.2「只生成当天容量」不同，见 [architecture.md §2.5](architecture.md#25-与规范参考实现的差异)。
- v0.4 外部客户缓存与发信数据分离：`external_customers` 只读 sub2api，导入分组后才写入 `recipients`；管理员 API Key 与 refresh_token 一样明文存本机（Q4 决定不做加密）。
- v0.5 优惠券规则只做「匹配 + 发券」，不改写 sub2api 已有余额；兑换码未绑定用户，邮件转发后他人也能兑换，敏感活动应改用直接到账或缩短有效期。
