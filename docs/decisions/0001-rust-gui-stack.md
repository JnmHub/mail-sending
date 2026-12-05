# ADR-0001：Rust + WebView GUI 框架选型

- 状态：**提议（Proposed），未决**
- 日期：2026-12-05
- 决策者：项目所有者
- 相关：规范 §16.4（iframe sandbox 预览）、§18（REST + SSE）、§19（界面）；[architecture.md](../architecture.md)

## 背景

产品是 Windows 本地桌面工具：SQLite 单文件、后台按账号池排队发信、GUI 管理账号/模板/任务。
需求方倾向 **Rust + WebView**，但框架名尚未确定。规范里的界面按 HTML/CSS/JS 描述，且要求：

- 模板预览放在 `sandbox=""` 的 iframe 里（§16.4）
- 群发进度用 SSE 实时推送（§18.4）
- 后端是 REST + JSON（§18）

## 候选

| 方案 | 形态 | 优点 | 代价 / 风险 | 适配度 |
|---|---|---|---|---|
| **Tauri v2** | Rust 核心 + 系统 WebView（Windows 用 WebView2）+ 任意前端 | 生态最成熟；IPC/事件/托盘/打包/自动更新齐全；前端可直接用 HTML/CSS/JS；可用本地 axum 保留 §18 契约 | 需要 WebView2 运行时（Win10/11 通常自带）；前端若用框架需 Node 工具链（也可纯静态）；Tauri 的安全模型需要配置 CSP/权限 | **最高**，默认候选 |
| Dioxus Desktop | 纯 Rust 组件（RSX）渲染到 WebView（底层 wry） | 单一语言，无 JS 构建；桌面打包可用 | 生态较新；HTML 片段/iframe srcdoc 的直出不如「前端就是网页」自然；团队需接受 RSX | 中 |
| wry + tao | 低层 WebView 封装 | 依赖少、完全可控 | IPC、托盘、打包、更新都要自己写 | 中，适合极小体积需求 |
| egui / iced | 原生绘制，无 WebView | 无 WebView 依赖，启动快 | §16.4 的 iframe sandbox 预览、§19 的 HTML 布局要重做；等于重写界面规范 | 低，不推荐 |
| Slint | 声明式原生 UI | 轻量、可嵌入式 | 同上，且 Web 内容展示弱 | 低 |

> 说明：「Rust + WebView」在 Windows 上实际就是 WebView2；Tauri 与 wry 都基于微软 WebView2。

## 建议

**首选 Tauri v2**，但保留一个关键结构决定：

1. Rust 侧用 `axum` 在 `127.0.0.1` 起本地 HTTP 服务，完整实现规范 §18 的 REST + SSE。
2. 前端作为静态资源，既可由 Tauri 窗口加载，也可用浏览器打开同一地址调试。
3. Tauri 只负责窗口、托盘、打包与进程生命周期；业务逻辑不与 Tauri API 耦合。

这样即使最终不用 Tauri（例如改 Dioxus 或纯服务 + 浏览器），§18 契约和前端都能保留。

**反方意见**：如果确定只做 Tauri、不打算浏览器调试，直接用 IPC + 事件更简单（少一个端口、少一层鉴权）。代价是 §18 的 API 表要改写为 command 表，SSE 改为事件订阅。

## 待验证

- [ ] Tauri v2 在目标 Windows 版本（Win10/11）上的 WebView2 可用性与安装包体积
- [ ] 关闭窗口后后台继续发信：托盘 + 阻止退出 的实现方式
- [ ] 本地 HTTP 端口冲突处理（随机端口 + 前端注入）vs 固定端口
- [ ] 本地 API 是否需要 token 防本机其他进程调用（建议至少校验 `Origin` + 随机 token）
- [ ] 前端技术：纯 HTML/JS（零构建）vs Vue/React（需 Node）；规范界面规模不大，纯静态可行
- [ ] lettre 的 XOAUTH2 支持是否满足 §3.2 的精确格式（需实测）

## 影响

- 规范 §9 的 Python 代码只作算法参考，需移植为 Rust。
- 若选 Tauri + 本地 HTTP：§18 原样保留；若选 IPC：需要新增一份 command 映射文档。
- 任何选择都必须保留 §15 的 R1–R11 不变量与 §14 的数据库约束。

## 决策记录

| 日期 | 结论 | 备注 |
|---|---|---|
| 2026-12-05 | 提议 Tauri v2 + 本地 axum + 静态前端 | 等待项目所有者确认 |
