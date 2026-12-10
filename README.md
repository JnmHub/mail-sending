# mail-sending

基于 Outlook / Hotmail 账号池的模板化群发工具（本地桌面端）。

- **协议层**：微软个人账号 OAuth2 换票 → SMTP XOAUTH2 投递 → IMAP 核对
- **产品层**：发件账号池 × 收件人 × 模板 × 配额 → 单收件人队列 → 实时进度

> **当前状态：v0.3 群发闭环 + sub2api 外部客户 / 优惠券 / 运维利润对接可运行。**
> 已完成：Tauri 窗口、SQLite、账号池、收件人分组与 Excel 导入、模板、群发任务与多 worker 队列、
> SMTP XOAUTH2 真实投递、配额/冷却/跨日重置、SSE 进度、自动 IMAP Sent 核对、
> 中英文退信扫描、四类列表多选批量操作、sub2api 客户同步/活跃评分/时间筛选/导入分组、
> 优惠券规则与发信前自动创建兑换码、逐客户个性化正文与手动编辑、
> 任务附件与正文内嵌图片（multipart/mixed + related）、发送并发可调、
> sub2api 上游余额采样与账号日利润（共享钱包归并、手动补成本、倍率历史）、
> 无边框自定义标题栏、托盘常驻与 NSIS 安装包、shadcn/ui 全界面。
> 未完成：断点续跑人工确认、代码签名/自动更新。

## 技术栈

| 层 | 选型 |
|---|---|
| 桌面外壳 | Tauri v2（Windows WebView2） |
| 后端 | Rust：axum、rusqlite、reqwest、tokio |
| 前端 | React 19 + TypeScript + Vite 8 |
| UI | Tailwind CSS v4 + shadcn/ui（Radix）+ lucide + sonner |
| 数据库 | SQLite（WAL），`%APPDATA%\mail-sending\mailer.db` |

选型依据见 [ADR-0001](docs/decisions/0001-rust-gui-stack.md)。

## 快速开始

前置：Rust（MSVC 工具链）、Node 20+、WebView2 运行时。

```powershell
# 安装依赖（根目录只装 Tauri CLI，前端依赖在 ui/）
npm install
npm --prefix ui install
```

### 开发（热更新）

```powershell
# 一条命令：Vite 1420 + Tauri 窗口 + 本地 API 17321
npm run desktop:dev
```

只想调前端/接口时也可以分开跑：

```powershell
# 终端 A：只跑 API（不开窗口）
cd src-tauri
$env:MAILER_NO_WINDOW=1; cargo run

# 终端 B：浏览器打开 http://localhost:1420（/api 由 Vite 代理到 17321）
npm run dev
```

### 生产

```powershell
npm run desktop:build
# 安装包： src-tauri\target\release\bundle\nsis\mail-sending_0.3.0_x64-setup.exe
# 绿色版： src-tauri\target\release\mail-sending.exe
```

> 关闭窗口会最小化到托盘，发信继续；彻底退出请用托盘右键菜单「退出」。
> 手动用 cargo 构建时必须带 `--features custom-protocol`，否则会误用 `devUrl`：
> `cd src-tauri; cargo build --release --features custom-protocol`。
> 前端 HMR 走 Vite 的 `/api` 代理；生产走 `http://127.0.0.1:17321`，CORS 已放行 Tauri 源。

## 目录

```
src-tauri/          Rust 后端 + Tauri 宿主
  src/api.rs        REST：账号/收件人/模板/群发/SSE/sub2api/优惠券
  src/sub2api.rs    sub2api 管理员 API 客户端、缓存与活跃评分
  src/ops.rs        sub2api 余额采样、钱包归并、日成本/利润、倍率历史
  src/coupons.rs    优惠券规则匹配、自动文案与券信息
  src/scheduler.rs  多 worker 群发循环（并发可调，账号租约 + job 原子领取）
  src/campaigns.rs  容量预估与队列生成
  src/templates.rs  变量校验、渲染、HTML 降级
  src/recipients.rs 收件人文本解析与去重
  src/excel.rs      Excel 邮箱列识别与导入
  src/smtp.rs       SMTP STARTTLS + XOAUTH2 + MIME 构造（正文/附件）
  src/imap_check.rs IMAP Sent 核对 + 中英文退信扫描
  src/verifier.rs   自动 IMAP 核对循环
  src/tokens.rs     access_token 缓存（按 scope 分开，提前 5 分钟刷新）
  src/db.rs         SQLite schema、配额/冷却、跨日重置
  src/oauth.rs      微软 consumers 换票
  src/credentials.rs 凭据文件解析
  migrations/       001 schema、002 app_meta、003 jobs.from_name
ui/                 React + Vite + shadcn/ui
  src/App.tsx       页面路由（侧栏）
  src/pages/        账号池之外的页面（含外部客户、优惠券、利润）
  src/components/   侧边栏、弹窗、表格、shadcn 组件
docs/               规范与实现文档
run/                本地凭据（gitignore，勿提交）
```

## 文档

| 文档 | 内容 |
|---|---|
| [文档索引](docs/README.md) | 全部文档的阅读顺序与状态 |
| [协议层规范](docs/spec/01-protocol.md) | 1–12 章：换票、SMTP、IMAP、内容、限流、坑位 |
| [产品层规范](docs/spec/02-product.md) | 13–21 章：数据模型、业务不变量、API、界面、验收 |
| [架构](docs/architecture.md) | 模块划分、数据流、路径、已实现端点 |
| [ADR-0001](docs/decisions/0001-rust-gui-stack.md) | Tauri + axum + React/shadcn 选型 |
| [待决问题](docs/open-questions.md) | 实现前必须先回答的问题 |
| [验收清单](docs/acceptance.md) | 可勾选的验收表 |

## 安全提示

`run/outlook-mailboxes.txt` 中的 `refresh_token` 等同于邮箱控制权，**永远不要提交到 Git**。
仓库已在 `.gitignore` 中排除 `run/*.txt`、`data/`、`*.db`、`.env*`。

## 开发状态

- [x] Git 仓库与远程
- [x] 规范文档骨架
- [x] 确定 GUI 框架（Tauri v2）
- [x] 项目脚手架（Tauri + axum + React/shadcn）
- [x] SQLite schema、账号导入、换票探活
- [x] SMTP 单封投递（lettre + XOAUTH2 + 中文编码）
- [x] 收件人导入/去重、分组与 Excel 导入、模板 CRUD/复制/预览
- [x] 群发任务按收件人分组选人、队列生成、多 worker 并发轮转、SSE 进度
- [x] 配额/冷却/跨日重置与 token 缓存
- [x] IMAP Sent 核对（自动 + 手动）与中英文退信扫描
- [x] 托盘常驻（关闭窗口不退出）与 NSIS 安装包
- [x] 10 封长跑轮转与 554 冷却真实触发
- [x] sub2api 客户同步、活跃评分与时间筛选、一键导入收件人分组
- [x] 优惠券规则（评分/余额/时间条件）与发信前创建 sub2api 兑换码
- [x] 个性化正文变量、自动文案与逐客户手动编辑
- [x] 发送并发可调（1–20），账号租约避免同一账号并发，job 原子领取
- [x] 任务附件：上传本地文件，单文件 10MB、总计 15MB，SMTP multipart/mixed
- [x] 正文内嵌图片：HTML 模板 + CID，multipart/related，任务创建时绑定
- [x] 任务级「忽略 30 天去重」，允许重发最近发过的收件人
- [ ] 断点续跑人工确认
- [ ] 代码签名 / 自动更新
- [ ] 按 [验收清单](docs/acceptance.md) 完整验收
