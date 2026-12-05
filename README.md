# mail-sending

基于 Outlook / Hotmail 账号池的模板化群发工具。

- **协议层**：微软个人账号 OAuth2 换票 → SMTP XOAUTH2 投递 → IMAP 核对
- **产品层**：发件账号池 × 收件人 × 模板 × 配额 → 单收件人队列 → 实时进度

> **当前状态：只有文档骨架，还没有可运行代码。**
> 技术栈尚未最终确定，倾向 Rust + WebView GUI，首选候选 Tauri（见 [ADR-0001](docs/decisions/0001-rust-gui-stack.md)）。

## 文档

| 文档 | 内容 |
|---|---|
| [文档索引](docs/README.md) | 全部文档的阅读顺序与状态 |
| [协议层规范](docs/spec/01-protocol.md) | 1–12 章：换票、SMTP、IMAP、内容、限流、坑位 |
| [产品层规范](docs/spec/02-product.md) | 13–21 章：数据模型、业务不变量、API、界面、验收 |
| [架构草稿](docs/architecture.md) | 模块划分与 Rust 技术选型候选（待定） |
| [ADR-0001](docs/decisions/0001-rust-gui-stack.md) | Rust + WebView GUI 框架选型 |
| [待决问题](docs/open-questions.md) | 实现前必须先回答的问题 |
| [验收清单](docs/acceptance.md) | 按规范第 20 章拆分的可勾选清单 |

## 安全提示

`run/outlook-mailboxes.txt` 中的 `refresh_token` 等同于邮箱控制权，**永远不要提交到 Git**。
仓库已在 `.gitignore` 中排除 `run/*.txt`、`data/`、`*.db`、`.env*`。当前工作区里还没有这个文件。

## 开发状态

- [x] 建立 Git 仓库与远程
- [x] 整理规范文档骨架
- [ ] 确定 GUI 框架（ADR-0001）
- [ ] 项目脚手架
- [ ] 按 [验收清单](docs/acceptance.md) 实现
