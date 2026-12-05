# ADR-0001：Rust + WebView GUI 框架选型

- 状态：**已接受（Accepted）**
- 日期：2026-12-05
- 决策者：项目所有者
- 相关：规范 §16.4（iframe sandbox 预览）、§18（REST + SSE）、§19（界面）；[architecture.md](../architecture.md)

## 背景

产品是 Windows 本地桌面工具：SQLite 单文件、后台按账号池排队发信、GUI 管理账号/模板/任务。
规范里的界面按 HTML/CSS/JS 描述，且要求：

- 模板预览放在 `sandbox=""` 的 iframe 里（§16.4）
- 群发进度用 SSE 实时推送（§18.4）
- 后端是 REST + JSON（§18）

需求方确定使用 **Rust + WebView**，并要求前端使用 **shadcn/ui**，不使用原生控件。

## 决策

| 层 | 选型 |
|---|---|
| 桌面外壳 | **Tauri v2**（Windows 使用 WebView2，本机已装 158.x） |
| 前端 | **React 19 + TypeScript + Vite 8** |
| 样式/组件 | **Tailwind CSS v4 + shadcn/ui**（`radix-nova` 预设，Radix 基础） |
| 图标/提示 | lucide-react + sonner（shadcn 默认组合） |
| 本地 API | Rust **axum 0.8**，绑定 `127.0.0.1:17321` |
| 数据库 | SQLite（`rusqlite` bundled，WAL） |
| 通信 | 前端 `fetch` 调本地 REST；开发期 Vite 代理 `/api` |

### 为什么不走 Tauri IPC

- 规范 §18 已经定义了 REST + SSE，直接实现可以保留契约；
- 前端能脱离 Tauri 在浏览器里调试（`npm run dev`）；
- 后端可以用 `curl` 做无头验收（`MAILER_NO_WINDOW=1`）。

代价是本地 HTTP 端口与 CORS 配置。缓解：

- 只绑定回环地址；
- CORS 白名单只放 `http://tauri.localhost`、`tauri://localhost`、`http://localhost:1420`、`http://127.0.0.1:1420`；
- 后续可加随机 token + `Origin` 校验（open-questions Q19）。

### 运行方式

| 场景 | 命令 |
|---|---|
| 前端热更新（Tauri 窗口） | `npm run desktop:dev`（Tauri 调起 Vite 1420） |
| 浏览器调试前端 | `npm run dev` + `cargo run`（API 17321，Vite 代理） |
| 生产构建 | `npm run desktop:build -- --no-bundle`（嵌入 `ui/dist`） |
| 无头 API | `MAILER_NO_WINDOW=1 cargo run` |

> 手动 `cargo build --release` 时必须加 `--features custom-protocol`，否则 Tauri 仍按 dev 模式加载 `devUrl`。

## 候选对比（决策依据）

| 方案 | 形态 | 结论 |
|---|---|---|
| **Tauri v2** | Rust 核心 + 系统 WebView + 任意前端 | **选中**：生态成熟，WebView2 已具备，打包/托盘/更新齐全 |
| Dioxus Desktop | 纯 Rust RSX + wry | 未选：shadcn/ui 是 React 生态，无法直接使用 |
| wry + tao | 低层 WebView 封装 | 未选：IPC/托盘/打包都要自写 |
| egui / iced / Slint | 原生绘制 | 未选：iframe sandbox 预览与 shadcn 组件无法复用 |

## 影响

- 需要 Node 工具链；生产构建先 `npm --prefix ui run build` 生成 `ui/dist`，再由 Tauri CLI 嵌入。`frontendDist` 缺失会让 Rust 编译失败。
- 规范 §9 的 Python 代码仍只作算法参考，需移植为 Rust。
- 所有界面控件必须使用 shadcn/ui 组件（Button/Input/Table/Dialog/Select/Checkbox/Badge…），不手写原生控件，不使用 `alert/confirm/prompt`。
- 本地 API 与前端分离后，§18 的端点可以逐条落地并被浏览器直接验收。

## 待验证

- [ ] Tauri v2 打包（`bundle.active` 目前为 false）与图标/签名
- [ ] 关闭窗口后托盘常驻继续发信
- [ ] 本地 API 加随机 token 后，前端如何获取（Tauri 注入 vs 配置）
- [ ] SSE 在 `http://tauri.localhost` 下的 CORS/长连接表现
- [x] lettre 的 XOAUTH2 支持满足 §3.2（格式为 `user=…\x01auth=Bearer …\x01\x01`；必须显式声明 `Mechanism::Xoauth2`）

## 决策记录

| 日期 | 结论 | 备注 |
|---|---|---|
| 2026-12-05 | 提议 Tauri v2 + 本地 axum + 静态前端 | 初始草案 |
| 2026-12-05 | **接受**：Tauri v2 + axum + React/Vite/Tailwind/shadcn-ui | 需求方确认 Tauri 与 shadcn/ui |
