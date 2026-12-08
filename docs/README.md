# 文档索引

> 文档 v0.9 · 2026-12-08
> 状态：**群发闭环 + sub2api 外部客户 / 优惠券 / 多 worker 并发 / 附件与正文内嵌图片 / 30 天内重发已落地**。技术栈：Tauri v2 + axum + React/Vite/Tailwind/shadcn-ui（[ADR-0001](decisions/0001-rust-gui-stack.md)）。

## 规范原文（权威）

以下两份是需求方提供的规范原文，**未经改写**，是实现的唯一事实来源：

| 文档 | 章节 | 内容 |
|---|---|---|
| [spec/01-protocol.md](spec/01-protocol.md) | 0–12 + 附录 A/B | 凭据、OAuth2 换票、SMTP、IMAP、实测台账、内容规则、限流、架构、参考实现、坑位、规模上限 |
| [spec/02-product.md](spec/02-product.md) | 13–21 | 产品定位、数据模型、业务不变量、模板、群发编排、API、界面、实现清单、已知限制 |

## 实现文档（本仓库维护）

| 文档 | 用途 | 状态 |
|---|---|---|
| [architecture.md](architecture.md) | 模块边界、数据流、Rust 技术选型 | 已定稿（v0.9） |
| [decisions/0001-rust-gui-stack.md](decisions/0001-rust-gui-stack.md) | GUI / 前端 / 通道选型 | 已接受 |
| [open-questions.md](open-questions.md) | 实现前必须先回答的问题 | 全部已定（Q4 不做加密） |
| [acceptance.md](acceptance.md) | 可勾选的验收清单 | 群发闭环 + 外部客户 + 优惠券已验收 |

## 文档约定

1. **规范原文只增不改**：发现新事实时，在原文对应位置补一条带证据的记录，并在文末追加「修订记录」。不要凭「最佳实践」删改已实测的结论。
2. **证据标注**：有实测的写来源（命令输出、SMTP 返回码、日期），没有的标 `[未验证]`。
3. **实现文档与原文解耦**：实现层设计写在 `architecture.md` / `decisions/`，只引用规范章节号，不复制结论。
4. **凭据不入库**：`run/`、`data/`、`.env` 已在 `.gitignore` 排除。

## 章节 → 文件速查

| 想找 | 去哪 |
|---|---|
| 账号文件格式、refresh_token 生命周期 | [spec/01 §1](spec/01-protocol.md#1-凭据格式) |
| 换票请求/错误码 | [spec/01 §2](spec/01-protocol.md#2-oauth2-换票) |
| SMTP 连接与 XOAUTH2 | [spec/01 §3](spec/01-protocol.md#3-smtp-投递) |
| IMAP 核对与坑 | [spec/01 §4](spec/01-protocol.md#4-imap-核对可选但强烈建议) |
| 50 账号实测台账 | [spec/01 §5](spec/01-protocol.md#5-实测台账) |
| 内容规则 | [spec/01 §6](spec/01-protocol.md#6-内容规则) |
| 限流模型 | [spec/01 §7](spec/01-protocol.md#7-限流模型) |
| 参考实现（Python） | [spec/01 §9](spec/01-protocol.md#9-参考实现) |
| 坑位清单 | [spec/01 §11](spec/01-protocol.md#11-坑位清单) |
| 数据模型 SQL | [spec/02 §14](spec/02-product.md#14-数据模型) |
| 业务不变量 R1–R23 | [spec/02 §15](spec/02-product.md#15-核心业务规则不变量) |
| sub2api 外部客户 / 活跃评分 | [spec/02 §18.6](spec/02-product.md#186-外部客户sub2api) |
| 优惠券规则 / 发信前发券 | [spec/02 §18.7](spec/02-product.md#187-优惠券规则与兑换码) |
| 发送并发设置 | [spec/02 §18.8](spec/02-product.md#188-发送并发设置) |
| 附件与正文图片 | [spec/02 §18.9](spec/02-product.md#189-附件) |
| REST API | [spec/02 §18](spec/02-product.md#18-api-设计) |
| 界面结构 | [spec/02 §19](spec/02-product.md#19-界面结构) |
