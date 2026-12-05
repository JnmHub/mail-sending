# mail-sending

基于 Outlook / Hotmail 账号池的模板化群发工具（本地桌面端）。

- **协议层**：微软个人账号 OAuth2 换票 → SMTP XOAUTH2 投递 → IMAP 核对
- **产品层**：发件账号池 × 收件人 × 模板 × 配额 → 单收件人队列 → 实时进度

> **当前状态：v0.2 单封发信链路可运行。**
> 已完成：Tauri 窗口、SQLite schema、账号导入（50 个）、换票探活（49/50 通过）、
> SMTP XOAUTH2 单封投递（真实 250）、账号编辑、shadcn/ui 账号页与测试发信。
> 未完成：队列/调度、收件人、模板、群发向导、SSE 进度、IMAP 核对。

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
npm run desktop:build -- --no-bundle
.\src-tauri\target\release\mail-sending.exe
```

> 生产构建会嵌入 `ui/dist` 并通过 `http://tauri.localhost` 加载，不再依赖 Vite。
> 手动用 cargo 构建时必须带 `--features custom-protocol`，否则会误用 `devUrl`：
> `cd src-tauri; cargo build --release --features custom-protocol`。
> 前端 HMR 走 Vite 的 `/api` 代理；生产走 `http://127.0.0.1:17321`，CORS 已放行 Tauri 源。

## 目录

```
src-tauri/          Rust 后端 + Tauri 宿主
  src/api.rs        REST：health / senders / import / patch / verify / test-send
  src/smtp.rs       SMTP STARTTLS + XOAUTH2 + MIME 构造
  src/tokens.rs     access_token 缓存（提前 5 分钟刷新）
  src/db.rs         SQLite schema、配额/冷却、跨日重置
  src/oauth.rs      微软 consumers 换票
  src/credentials.rs 凭据文件解析
  migrations/       001 schema、002 app_meta
ui/                 React + Vite + shadcn/ui
  src/App.tsx       账号页
  src/components/   侧边栏、导入/编辑/发信弹窗、账号表格、shadcn 组件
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
- [x] 配额/冷却/跨日重置与 token 缓存
- [ ] 账号池选号 / 队列 / 群发调度
- [ ] 收件人、模板与群发向导
- [ ] 按 [验收清单](docs/acceptance.md) 完整验收
