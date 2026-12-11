<!-- 规范原文 · 第 2 部分（产品层）· 章节 13–21 · 未经改写。协议层见 01-protocol.md -->

# 第二部分 · 产品规格

> 上面 1-12 章是**协议层**（怎么把信发出去）。
> 下面 13 章起是**产品层**（把这个能力做成一个群发客户端）。
>
> 产品只服务一个场景：**用微软邮箱（Outlook / Hotmail）群发**。不要做通用 SMTP。

---

## 13. 产品定义

### 13.1 定位

| 项 | 定义 |
|---|---|
| 名称 | 微软邮箱群发器（暂定） |
| 支持渠道 | **仅** Outlook / Hotmail（`@hotmail.com` / `@outlook.com` / `@live.com`） |
| 核心能力 | 模板化群发：多选发件邮箱 × 多选收件人 × 配额控制 |
| 不做 | 通用 SMTP 配置、其他邮箱服务商、邮件营销自动化漏斗 |

### 13.2 边界（明确不做）

- ❌ 不做通用 SMTP/IMAP 服务器配置（只认微软那两个端点）
- ❌ 不做收件人 CRM（只做名单导入 + 状态标记）
- ❌ 不做 A/B 测试、打开率追踪（像素追踪会显著降低进箱率）
- ❌ 不做定时营销日历（只做「现在发」+ 配额排队）

### 13.3 一条硬约束（**实现方必读**）

**`From` 地址必须等于 SMTP 登录的账号，不能伪造。**

微软会在 `MAIL FROM` 阶段校验发件人是否拥有该邮箱，不匹配直接：

```
550 5.7.60 SMTP; Client does not have permissions to send as this sender
```

**推论：模板里「固定发件人」只能固定「显示名」，不能固定「地址」。**

```
✅ 正确：From: TokenAV 团队 <sender001@hotmail.com>
         From: TokenAV 团队 <sender003@hotmail.com>
         ↑ 显示名固定，地址随轮转账号变

❌ 错误：From: TokenAV 团队 <team@example.com>
         ↑ 用 hotmail 账号发，却写 example.com 的地址 → 550
```

如果业务上必须让收件人看到 `@example.com`，**只能用 ESP（12.3 节），不能用 hotmail 池**。

这条决定了下面所有设计：**「发件人」在数据模型里拆成两个字段**——`displayName`（可固定）+ `accountEmail`（随轮转）。

---

## 14. 数据模型

SQLite，单文件 `data/mailer.db`。开 WAL 模式支持并发读。

### 14.1 发件账号 `senders`

```sql
CREATE TABLE senders (
  id                INTEGER PRIMARY KEY AUTOINCREMENT,
  email             TEXT    NOT NULL UNIQUE,      -- aasxxx@hotmail.com
  client_id         TEXT    NOT NULL,             -- 9e5f94bc-...
  refresh_token     TEXT    NOT NULL,             -- 轮换后必须回写
  display_name      TEXT    NOT NULL DEFAULT '',  -- 默认显示名，可被模板覆盖
  state             TEXT    NOT NULL DEFAULT 'cold',
                            -- cold | warming | ready | throttled | dead | blocked
  day_quota         INTEGER NOT NULL DEFAULT 4,   -- 每日最多发几封
  sent_today        INTEGER NOT NULL DEFAULT 0,
  total_sent        INTEGER NOT NULL DEFAULT 0,
  fail_count        INTEGER NOT NULL DEFAULT 0,
  last_sent_at      REAL    NOT NULL DEFAULT 0,
  last_throttled_at REAL    NOT NULL DEFAULT 0,
  last_error        TEXT    NOT NULL DEFAULT '',
  created_at        REAL    NOT NULL,
  warmup_started_at REAL    NOT NULL DEFAULT 0,
  enabled           INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX idx_senders_pick ON senders(state, enabled, sent_today, last_sent_at);
```

**状态机：**

```
cold ──(发送成功 1 封)──→ warming ──(满 7 天)──→ ready
                                                   │
   ┌───────────────────────────────────────────────┤
   │ 554 OutboundSpamException                     │ invalid_grant
   ▼                                               ▼
throttled ──(24h 后)──→ ready                    dead
   │
   └─ interaction_required ──→ blocked（人工处理）
```

### 14.2 收件人 `recipients`

```sql
CREATE TABLE recipients (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  email        TEXT    NOT NULL UNIQUE,      -- 全局去重
  name         TEXT    NOT NULL DEFAULT '',  -- 可选，用于 {{name}} 变量
  tags         TEXT    NOT NULL DEFAULT '',  -- 逗号分隔
  state        TEXT    NOT NULL DEFAULT 'pending',
                       -- pending | sending | sent | failed | bounced | unsubscribed
  last_sent_at REAL    NOT NULL DEFAULT 0,
  send_count   INTEGER NOT NULL DEFAULT 0,   -- 累计发送次数（防重复骚扰）
  last_error   TEXT    NOT NULL DEFAULT '',
  created_at   REAL    NOT NULL
);

CREATE INDEX idx_recipients_state ON recipients(state, last_sent_at);
```

**去重规则（可配）：**

```
同一收件人，N 天内不重复发（默认 N=30）
```

导入名单时先 `INSERT OR IGNORE`，再按 `last_sent_at` 过滤。

### 14.3 模板 `templates`

```sql
CREATE TABLE templates (
  id            INTEGER PRIMARY KEY AUTOINCREMENT,
  name          TEXT    NOT NULL,
  display_name  TEXT    NOT NULL DEFAULT '',   -- 发件人显示名，如「TokenAV 团队」
  format        TEXT    NOT NULL DEFAULT 'text',
                        -- text | html
  subject       TEXT    NOT NULL,
  body          TEXT    NOT NULL,              -- 正文（纯文本或 HTML 源码）
  variables     TEXT    NOT NULL DEFAULT '',   -- 用到的变量名，逗号分隔，供校验
  copied_from   INTEGER NOT NULL DEFAULT 0,    -- 复制来源模板 id
  created_at    REAL    NOT NULL,
  updated_at    REAL    NOT NULL
);
```

**「一个模板固定一个发件人」的落地：**

| 字段 | 含义 | 是否被群发覆盖 |
|---|---|---|
| `display_name` | 收件人看到的发件人名 | ❌ 不覆盖（模板说了算） |
| 实际地址 | 来自当前轮转的 sender | ✅ 每封不同 |

### 14.4 群发任务 `campaigns`

```sql
CREATE TABLE campaigns (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  name           TEXT    NOT NULL,
  template_id    INTEGER NOT NULL REFERENCES templates(id),
  sender_ids     TEXT    NOT NULL,   -- JSON 数组，多选发件邮箱
  per_sender_cap INTEGER NOT NULL DEFAULT 4,
                                     -- 单个发件邮箱「本次任务」最多发几个
  gap_seconds    REAL    NOT NULL DEFAULT 3.0,
  batch_size     INTEGER NOT NULL DEFAULT 5,
  batch_interval REAL    NOT NULL DEFAULT 45.0,
  status         TEXT    NOT NULL DEFAULT 'draft',
                         -- draft | running | paused | done | aborted
  total          INTEGER NOT NULL DEFAULT 0,
  sent           INTEGER NOT NULL DEFAULT 0,
  failed         INTEGER NOT NULL DEFAULT 0,
  created_at     REAL    NOT NULL,
  started_at     REAL    NOT NULL DEFAULT 0,
  finished_at    REAL    NOT NULL DEFAULT 0
);
```

> 后续迁移追加：`group_id`（v6）、`coupon_enabled`（v8）、`ignore_dedupe`（v11）。
> `ignore_dedupe=1` 时允许把 30 天内已发送/失败的收件人重新入队；退订/退信仍排除。

### 14.5 发送队列 `jobs`

**一封一个收件人**——这是整个系统的核心不变量。

```sql
CREATE TABLE jobs (
  id            INTEGER PRIMARY KEY AUTOINCREMENT,
  campaign_id   INTEGER NOT NULL REFERENCES campaigns(id),
  recipient_id  INTEGER NOT NULL REFERENCES recipients(id),
  sender_id     INTEGER NOT NULL REFERENCES senders(id),
  to_email      TEXT    NOT NULL,   -- 冗余，方便查日志
  subject       TEXT    NOT NULL,   -- 渲染后的快照
  body          TEXT    NOT NULL,   -- 渲染后的快照（改了模板不影响已排队的）
  format        TEXT    NOT NULL,
  status        TEXT    NOT NULL DEFAULT 'queued',
                        -- queued | sending | sent | failed | throttled
  attempts      INTEGER NOT NULL DEFAULT 0,
  message_id    TEXT    NOT NULL DEFAULT '',
  error         TEXT    NOT NULL DEFAULT '',
  scheduled_at  REAL    NOT NULL,
  sent_at       REAL    NOT NULL DEFAULT 0,

  -- 硬约束：一个 job 只能有一个收件人
  CHECK (to_email NOT LIKE '%,%')
);

CREATE INDEX idx_jobs_pick ON jobs(campaign_id, status, scheduled_at);
```

`CHECK (to_email NOT LIKE '%,%')` 是**数据库级**的兜底——防止上层代码不小心塞进多地址。

### 14.6 事件日志 `events`

```sql
CREATE TABLE events (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  job_id     INTEGER,
  sender_id  INTEGER,
  at         REAL    NOT NULL,
  level      TEXT    NOT NULL,   -- info | warn | error
  action     TEXT    NOT NULL,   -- sent | throttled | auth_failed | failed | retried
  detail     TEXT    NOT NULL DEFAULT ''
);
```

### 14.7 外部客户缓存 `external_customers`

从 sub2api 管理员 API 拉取后本地缓存，用于活跃度评分、筛选和导入收件人分组。

```sql
CREATE TABLE external_customers (
  id                  INTEGER PRIMARY KEY AUTOINCREMENT,
  source              TEXT    NOT NULL DEFAULT 'sub2api',
  external_id         INTEGER NOT NULL,          -- sub2api 用户 ID
  email               TEXT    NOT NULL,          -- 小写归一
  username            TEXT    NOT NULL DEFAULT '',
  role                TEXT    NOT NULL DEFAULT '',
  status              TEXT    NOT NULL DEFAULT '', -- active | disabled ...
  balance             REAL    NOT NULL DEFAULT 0,
  frozen_balance      REAL    NOT NULL DEFAULT 0,
  total_recharged     REAL    NOT NULL DEFAULT 0,
  current_concurrency INTEGER NOT NULL DEFAULT 0,
  last_active_at      REAL    NOT NULL DEFAULT 0, -- 最后活跃（站内活动）
  last_used_at        REAL    NOT NULL DEFAULT 0, -- 最后使用（API 调用）
  created_at          REAL    NOT NULL DEFAULT 0, -- 注册时间
  updated_at          REAL    NOT NULL DEFAULT 0,
  notes               TEXT    NOT NULL DEFAULT '',
  synced_at           REAL    NOT NULL,
  UNIQUE(source, external_id)
);

CREATE INDEX idx_external_email  ON external_customers(email);
CREATE INDEX idx_external_active ON external_customers(last_active_at, last_used_at);
```

- **全量快照**：每次同步成功后，删除 `synced_at` 早于本次的 `source='sub2api'` 记录；即 sub2api 已删除的用户本地也会消失。
- **不进入发信链路**：缓存只用于筛选；真正群发前必须显式导入到某个收件人分组（写入 `recipients` + `recipient_group_members`）。
- **配置存储**：`app_meta.sub2api_base_url` / `sub2api_admin_key` / `sub2api_last_sync`，仅本机明文保存。

### 14.8 优惠券规则 `coupon_rules` 与 job 快照

```sql
CREATE TABLE coupon_rules (
  id                  INTEGER PRIMARY KEY AUTOINCREMENT,
  name                TEXT    NOT NULL,
  enabled             INTEGER NOT NULL DEFAULT 1,
  priority            INTEGER NOT NULL DEFAULT 0,   -- 大的先匹配

  -- 条件；0 表示不限制
  min_score           INTEGER NOT NULL DEFAULT 0,
  max_score           INTEGER NOT NULL DEFAULT 100,
  min_balance         REAL    NOT NULL DEFAULT 0,
  max_balance         REAL    NOT NULL DEFAULT 0,
  min_recharged       REAL    NOT NULL DEFAULT 0,
  max_recharged       REAL    NOT NULL DEFAULT 0,
  active_days_min     INTEGER NOT NULL DEFAULT 0,   -- 距最后活跃 ≥ N 天
  active_days_max     INTEGER NOT NULL DEFAULT 0,   -- 距最后活跃 ≤ N 天
  created_days_min    INTEGER NOT NULL DEFAULT 0,
  created_days_max    INTEGER NOT NULL DEFAULT 0,
  require_active      INTEGER NOT NULL DEFAULT 1,

  -- 发券动作
  coupon_type         TEXT    NOT NULL DEFAULT 'balance',
                      -- balance | concurrency | subscription | invitation
  value               REAL    NOT NULL DEFAULT 0,
  validity_days       INTEGER NOT NULL DEFAULT 0,   -- subscription
  group_id            INTEGER,                      -- subscription
  expires_in_days     INTEGER NOT NULL DEFAULT 0,   -- 兑换码有效期
  message             TEXT    NOT NULL DEFAULT '',  -- 覆盖 {{auto_message}}

  created_at          REAL    NOT NULL,
  updated_at          REAL    NOT NULL
);

ALTER TABLE campaigns ADD COLUMN coupon_enabled INTEGER NOT NULL DEFAULT 1;
ALTER TABLE jobs ADD COLUMN coupon_rule_id         INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN coupon_type            TEXT    NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN coupon_value           REAL    NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN coupon_validity_days   INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN coupon_group_id        INTEGER;
ALTER TABLE jobs ADD COLUMN coupon_expires_in_days INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN coupon_code            TEXT    NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN coupon_status          TEXT    NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN coupon_error           TEXT    NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN coupon_expires_at      REAL    NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN coupon_attempts        INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN external_user_id       INTEGER NOT NULL DEFAULT 0;
```

- **入队快照**：命中规则时把规则 id、类型、面额、订阅天数/分组、兑换码有效天数写入 job；
  客户评分/余额/时间字段也在入队时快照进正文。之后改规则不影响已排队的信。
- **发券时机**：真正调用 sub2api 生成兑换码发生在发信前；`coupon_expires_at` 按发信时间重新计算。
- **幂等**：请求头 `Idempotency-Key: mailer-job-<job_id>`；重试复用同一 job 的兑换码，不重复创建。
- **失败策略**：创建失败时该 job 回到队列，最多 3 次；仍失败则 job `failed`，**不会发送不带券的邮件**。
- **手动编辑**：`queued` 状态的 job 可单独改 `subject/body`；发信时仍会替换 `{{coupon_code}}`。

### 14.9 群发附件 `campaign_attachments`

```sql
CREATE TABLE campaign_attachments (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  campaign_id INTEGER NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
  path        TEXT    NOT NULL,          -- 数据目录 attachments/<uuid>/<filename>
  filename    TEXT    NOT NULL,
  mime        TEXT    NOT NULL DEFAULT 'application/octet-stream',
  size        INTEGER NOT NULL DEFAULT 0,
  inline      INTEGER NOT NULL DEFAULT 0,   -- 1 = 正文内嵌图片
  cid         TEXT    NOT NULL DEFAULT '',  -- Content-ID，如 poster-1a2b3c4d
  created_at  REAL    NOT NULL
);
```

- **先上传后建任务**：前端把文件 base64 上传到本地 API，文件落到
  `%APPDATA%\mail-sending\attachments\<uuid>\<原文件名>`；创建任务时只传返回的路径。
- **安全限制**：只能引用上传目录内的文件；禁止 `.exe/.bat/.js/.ps1/.msi/.dll/.svg/.html` 等类型。
- **大小限制**：单文件 ≤10 MB、总计 ≤15 MB、最多 5 个附件 + 5 张正文图片。
- **普通附件**：scheduler 读取任务附件字节，SMTP 构造 `multipart/mixed`：
  HTML 时内层 `multipart/alternative`，附件用 `Content-Disposition: attachment`。
- **正文内嵌图片**：`inline=1` 且带 `cid`。HTML 模板用
  `<img src="cid:poster-1a2b3c4d">` 引用；SMTP 构造 `multipart/related`，
  图片带 `Content-ID: <cid>` 和 `Content-Disposition: inline`。
  内嵌图片要求任务选择 HTML 模板；正文纯文本时不能使用。
- **不可变**：附件在任务创建时固定；发送中修改文件内容会影响后续邮件，建议任务开始后不要动文件。
- **失败**：附件/图片文件丢失或读取失败时该 job 直接 `failed`，不会发送缺附件的邮件。


---

## 15. 核心业务规则（不变量）

实现时这些是**必须**成立的，写测试要逐条覆盖：

| # | 规则 | 违反后果 |
|---|---|---|
| R1 | **一封邮件只有一个收件人**，且在 `To` | 多收件人 = 群发特征，直接降权 |
| R2 | **`CC` / `BCC` 永远为空** | `BCC` 是垃圾邮件第一特征 |
| R3 | **`From` 地址 == SMTP 登录账号** | 否则 `550 5.7.60` |
| R4 | **单发件账号 ≤ `day_quota`** | 超了 `554 OutboundSpamException` |
| R5 | **单发件账号本次任务 ≤ `per_sender_cap`** | 业务侧配额，与 R4 取 `min` |
| R6 | **同一账号两封间隔 ≥ `gap_seconds`**（默认 3s） | 突发会被限流 |
| R7 | **`554` 的账号 24h 内不再被选中** | 重试只会加重风控 |
| R8 | **`invalid_grant` 的账号立即移出池** | 每封都会失败 |
| R9 | **同一收件人 N 天内不重复发**（默认 30 天；任务可显式 `ignore_dedupe` 覆盖） | 骚扰投诉 |
| R10 | **`refresh_token` 轮换立即落盘** | 第二天全池失效 |
| R11 | **每日 0 点（本地时区）重置 `sent_today`** | 配额算错 |
| R12 | **外部客户按 `(source, external_id)` 幂等缓存；同步是覆盖式全量快照** | 重复客户 / 已删客户残留 |
| R13 | **活跃评分满分 100，停用账号 0 分；评分只影响筛选，不绕过 R1–R11** | 评分越权改变发信规则 |
| R14 | **外部客户必须显式导入分组后才可进入群发** | 未确认名单被误发 |
| R15 | **命中券规则的 job 必须先拿到兑换码才发送；失败重试不降级为无券邮件** | 客户收到空券/承诺不兑现 |
| R16 | **兑换码按 job 幂等创建，同一 job 重试不重复发券** | 重复发券 / 超发 |
| R17 | **兑换码到期时间按发信时间计算** | 长任务后半段发已过期券 |
| R18 | **同一 job 只能被一个 worker 领取；领取必须原子化** | 同一收件人收到多封 |
| R19 | **同一发件账号同一时刻最多一个在途请求（进程内租约）** | 并发绕过间隔/配额 |
| R20 | **并发不改变 R1–R17；提高并发只允许不同账号同时发** | 用并发突破限流 |
| R21 | **附件只能来自上传目录，且受类型/大小限制** | 任意文件读取或超限退信 |
| R22 | **附件读取失败时不得发送缺附件的邮件** | 客户收到不完整附件 |
| R23 | **正文内嵌图片必须使用 HTML 模板和 CID 引用** | 图片不显示或退化为附件 |

### 15.1 配额的两个层级

```
实际可发 = min(sender.day_quota - sender.sent_today,   ← 平台日配额（硬）
              campaign.per_sender_cap - 本任务已发)      ← 业务配额（软）
```

例：`day_quota=4`，`per_sender_cap=2`，这个账号今天发了 1 封 → 本次任务还能发 `min(3, 1) = 1` 封。

### 15.2 容量计算

```python
def campaign_capacity(campaign, senders, recipients_count):
    """本次任务最多能发多少封 / 需要跨几天。"""
    per = 0
    for sender in senders:
        # 平台侧：今天还能发几封
        platform_left = max(0, sender['day_quota'] - sender['sent_today'])
        # 业务侧：本次任务还剩几封
        business_left = campaign['per_sender_cap']
        per += min(platform_left, business_left)

    days = 1 if recipients_count <= per else math.ceil(recipients_count / per) if per else 99
    return {'capacity_today': per, 'days_needed': days}
```

**界面上必须显示这个数字**，用户点「开始」前就知道要发几天。

---

## 16. 模板系统

### 16.1 两种格式

| 格式 | 存储 | 发送 | 适用 |
|---|---|---|---|
| `text` | 纯文本 | `set_content(body, charset='utf-8')` | **推荐**，进箱率最高 |
| `html` | HTML 源码 | `set_content(html, subtype='html', charset='utf-8')` | 需要排版/图片 |

**HTML 模式要强制加纯文本降级**（否则部分客户端显示空白）：

```python
msg.set_content(plain_text)
msg.add_alternative(html_source, subtype='html')
```

### 16.2 变量

| 变量 | 替换为 | 示例 |
|---|---|---|
| `{{email}}` | 收件人地址 | `user@example.com` |
| `{{name}}` | 收件人姓名（空则用 `{{email}}` 的 @ 前缀） | `105626` |
| `{{sender_name}}` | 模板的 `display_name` | `TokenAV 团队` |
| `{{date}}` | 发送日期 | `2026-12-05` |
| `{{coupon_code}}` | 发信前创建的兑换码 | `MOCK-0001-ABCDEF` |
| `{{coupon_value}}` | 券面额（订阅为天数） | `10` / `30` |
| `{{coupon_type}}` | 券类型中文名 | `余额` |
| `{{coupon_expires}}` | 兑换码到期日 | `2027-01-05` / `长期有效` |
| `{{auto_message}}` | 按客户分层生成的自动文案 | `感谢你一直以来的活跃支持…` |
| `{{score}}` | 客户活跃评分 0–100 | `82` |
| `{{segment}}` | 评分分层 | `高活跃` |
| `{{balance}}` | 客户当前余额 | `12.50` |
| `{{recharged}}` | 累计充值 | `100.00` |
| `{{last_active_days}}` | 距最后活跃天数（从未活跃为 1000000） | `5` |
| `{{created_days}}` | 注册天数 | `45` |

**渲染时机：入队时渲染大部分变量并存进 `jobs.subject/body`**；`{{coupon_code}}` 与
`{{coupon_expires}}` 例外——它们要等发信前创建兑换码后再替换，避免长任务排到后面时券已过期。
排队中的邮件可通过 UI 单独修改主题/正文，保存后下一封发送时生效。

```python
def render(template, recipient, sender):
    data = {
        'email': recipient['email'],
        'name': recipient['name'] or recipient['email'].split('@')[0],
        'sender_name': template['display_name'],
        'date': time.strftime('%Y-%m-%d'),
        # 优惠券/客户字段在入队时快照；coupon_code 留到发信前
    }
    def sub(text):
        for key, value in data.items():
            text = text.replace('{{%s}}' % key, str(value))
        return text
    return sub(template['subject']), sub(template['body'])
```

### 16.3 复制模板

「复制」= 整行复制 + 名称加后缀 + 记录 `copied_from`：

```python
def duplicate_template(template_id):
    src = db.one('SELECT * FROM templates WHERE id = ?', (template_id,))
    name = src['name']
    # 名称递增：副本 → 副本 2 → 副本 3
    base = name.split(' 副本')[0]
    n = 1
    while db.one('SELECT 1 FROM templates WHERE name = ?', ('%s 副本%s' % (base, '' if n == 1 else ' %d' % n),)):
        n += 1
    suffix = '' if n == 1 else ' %d' % n
    return db.insert('templates', {
        **{k: src[k] for k in ('display_name', 'format', 'subject', 'body', 'variables')},
        'name': '%s 副本%s' % (base, suffix),
        'copied_from': template_id,
        'created_at': time.time(),
        'updated_at': time.time(),
    })
```

### 16.4 预览

预览必须**在沙箱 iframe 里渲染**，不能直接 `innerHTML`（用户可能粘贴带 `<script>` 的内容）：

```html
<iframe
  sandbox=""
  srcdoc="<pre style='white-space:pre-wrap;font-family:inherit'>{{escaped_body}}</pre>"
></iframe>
```

- `sandbox=""` 空值 = 禁用一切脚本/表单/弹窗
- HTML 模板用 `sandbox` 不带 `allow-scripts`
- 纯文本模板用 `<pre>` 保留换行

**预览还要显示：**

```
From:    TokenAV 团队 <aasxxx0471@hotmail.com>   ← 用第一个选中的发件账号
To:      user@example.com                          ← 用第一个收件人
Subject: TokenAV 近期福利更新...
---
(正文)
```

### 16.5 发送前检查（保存时执行）

| 检查 | 处理 |
|---|---|
| 主题为空 | ❌ 阻止保存 |
| 主题含「测试」「test」 | ⚠ 警告（实测会进垃圾箱，见 5.2） |
| 正文为空 | ❌ 阻止保存 |
| `display_name` 为空 | ⚠ 警告（实测裸地址进垃圾箱） |
| 正文含短链（bit.ly / t.cn 等） | ⚠ 警告（高风险） |
| 正文含内网 IP | ⚠ 警告 |
| HTML 里有 `<script>` | ❌ 阻止保存（会被判定恶意） |
| 变量未定义 | ❌ 阻止保存 |

```python
SPAM_SUBJECT_WORDS = ('测试', 'test', '验证码', '免费领取')
SHORT_LINK_HOSTS = ('bit.ly', 't.cn', 'url.cn', 'tinyurl.com', 'dwz.cn')

def check_template(template):
    problems, warnings = [], []
    if not template['subject'].strip():
        problems.append('主题不能为空')
    if not template['body'].strip():
        problems.append('正文不能为空')
    if not template['display_name'].strip():
        warnings.append('没设显示名，裸地址进垃圾箱概率高')
    lowered = template['subject'].lower()
    for word in SPAM_SUBJECT_WORDS:
        if word in lowered:
            warnings.append('主题含「%s」，实测容易进垃圾箱' % word)
    for host in SHORT_LINK_HOSTS:
        if host in template['body']:
            warnings.append('含短链 %s，风险高' % host)
    if template['format'] == 'html' and '<script' in template['body'].lower():
        problems.append('HTML 里不能有 <script>')
    return problems, warnings
```

---

## 17. 群发编排

### 17.1 用户操作流程

```
① 导入收件人
     粘贴 / 上传 .txt / .csv
     → 去重 → 显示「新增 120 个，跳过重复 35 个」
     ↓
② 选发件邮箱（多选）
     ☑ aasxxx0471@hotmail.com   今日 1/4
     ☑ sender003@hotmail.com  今日 0/4
     ☐ sender005@hotmail.com   已冷却（今天 21:10 触发限流）
     ↓
③ 选模板（一个模板 = 一个发件人显示名）
     模板：TokenAV 福利更新  →  From: TokenAV 团队
     ↓
④ 设配额
     单个发件邮箱最多发：[4] 封
     同账号间隔：[3] 秒
     ↓
     容量预览：2 个账号 × 4 封 = 8 封/天
               120 个收件人 → 需要 15 天
     ↓
⑤ 预览（第 1 个收件人的实际效果）
     ↓
⑥ 开始 → 队列执行，实时进度
```

### 17.2 队列生成

```python
def build_jobs(campaign_id):
    """把「多收件人 × 多发件账号」摊平成 N 个单收件人 job。"""
    campaign = db.one('SELECT * FROM campaigns WHERE id = ?', (campaign_id,))
    template = db.one('SELECT * FROM templates WHERE id = ?', (campaign['template_id'],))
    sender_ids = json.loads(campaign['sender_ids'])
    senders = [db.one('SELECT * FROM senders WHERE id = ?', (i,)) for i in sender_ids]
    senders = [s for s in senders if s and s['enabled'] and s['state'] not in ('dead', 'blocked')]
    if not senders:
        raise ValueError('没有可用的发件账号')

    recipients = db.query("""
        SELECT * FROM recipients
        WHERE state IN ('pending', 'failed')
          AND (last_sent_at = 0 OR last_sent_at < ?)
        ORDER BY id
    """, (time.time() - 30 * 86400,))

    jobs = []
    idx = 0
    for recipient in recipients:
        # 轮转分配发件账号（round-robin，带配额检查）
        for _ in range(len(senders) * 2):     # 最多绕两圈
            sender = senders[idx % len(senders)]
            idx += 1
            used = sum(1 for j in jobs if j['sender_id'] == sender['id'])
            platform_left = sender['day_quota'] - sender['sent_today']
            if used < min(platform_left, campaign['per_sender_cap']):
                break
        else:
            break        # 所有账号配额都用完了，剩下的明天发

        subject, body = render(template, recipient, sender)
        jobs.append({
            'campaign_id': campaign_id,
            'recipient_id': recipient['id'],
            'sender_id': sender['id'],
            'to_email': recipient['email'],      # 只有一个地址
            'subject': subject,
            'body': body,
            'format': template['format'],
            'status': 'queued',
            'scheduled_at': time.time(),
        })

    db.insert_many('jobs', jobs)
    db.update('campaigns', campaign_id, {'total': len(jobs)})
    return len(jobs)
```

### 17.3 执行循环

```python
def run_campaign(campaign_id, stop_event):
    while not stop_event.is_set():
        job = db.one("""
            SELECT * FROM jobs
            WHERE campaign_id = ? AND status = 'queued'
            ORDER BY scheduled_at, id LIMIT 1
        """, (campaign_id,))
        if job is None:
            break

        sender = db.one('SELECT * FROM senders WHERE id = ?', (job['sender_id'],))
        pool = AccountPool([sender])
        if pool.pick() is None:
            # 这个账号不能用了（配额/冷却），换一个
            replacement = pick_other_sender(campaign_id, exclude=sender['id'])
            if replacement is None:
                log('所有账号都不可用，等 60s')
                time.sleep(60)
                continue
            db.update('jobs', job['id'], {'sender_id': replacement['id']})
            continue

        db.update('jobs', job['id'], {'status': 'sending'})
        status, detail, new_refresh = send_one(
            sender['email'], sender['client_id'], sender['refresh_token'],
            job['to_email'], job['subject'], job['body'],
            display_name=get_template_display_name(campaign_id))

        # 关键：refresh_token 轮换必须回写
        if new_refresh and new_refresh != sender['refresh_token']:
            db.update('senders', sender['id'], {'refresh_token': new_refresh})

        if status == SendResult.OK:
            db.update('jobs', job['id'], {
                'status': 'sent', 'sent_at': time.time(), 'error': ''})
            pool.mark_sent(sender)
            db.update('recipients', job['recipient_id'], {
                'state': 'sent', 'last_sent_at': time.time(),
                'send_count': sender['total_sent'] + 1})
            db.update('campaigns', campaign_id, {'sent': campaign_['sent'] + 1})
        elif status == SendResult.THROTTLED:
            pool.mark_throttled(sender)
            db.update('jobs', job['id'], {'status': 'queued'})   # 退回队列，换账号
        elif status == SendResult.AUTH_FAILED:
            pool.mark_dead(sender)
            db.update('jobs', job['id'], {'status': 'queued'})
        elif status == SendResult.REJECTED:
            db.update('jobs', job['id'], {'status': 'failed', 'error': detail})
            db.update('recipients', job['recipient_id'], {'state': 'failed'})
        else:
            attempts = job['attempts'] + 1
            if attempts >= 3:
                db.update('jobs', job['id'], {
                    'status': 'failed', 'error': detail, 'attempts': attempts})
            else:
                db.update('jobs', job['id'], {
                    'status': 'queued', 'attempts': attempts,
                    'scheduled_at': time.time() + 60 * attempts})

        write_event(job['id'], sender['id'], status, detail)
        time.sleep(campaign['gap_seconds'])
```

**多 worker 实现（v0.6）**：上面的循环可同时运行 N 份（默认 4，可调 1–20）。
每个 worker 用 `BEGIN IMMEDIATE` 事务原子领取 job，避免同一封被领两次；发件账号用进程内
租约占位，同一账号同一时刻只有一个在途请求。并发只让不同账号同时发，
`day_quota`、`per_sender_cap`、`gap_seconds`、554 冷却仍然生效。批次间隔按最新
`campaigns.sent` 计算，每达到 `batch_size` 的倍数暂停 `batch_interval`。

### 17.4 断点续跑

进程被杀后重启，**不能重复发已发的信**：

```python
def resume_campaign(campaign_id):
    # sending 状态的 job 说明发到一半断了，结果未知 → 标记待确认
    db.execute("""
        UPDATE jobs SET status = 'queued', attempts = attempts + 1
        WHERE campaign_id = ? AND status = 'sending'
    """, (campaign_id,))
    # 已 sent 的收件人不会再进 build_jobs（state != pending）
```

---

## 18. API 设计

REST + JSON，全部挂在 `/api/mailer/` 下。

### 18.1 发件账号

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/senders` | 列表（含今日配额、状态、冷却剩余时间） |
| `POST` | `/senders/import` | 批量导入 `email----password----clientId----refreshToken` |
| `POST` | `/senders/{id}/verify` | 换票探活，返回 `ok` / 错误码 |
| `PATCH` | `/senders/{id}` | 改 `day_quota` / `display_name` / `enabled` |
| `DELETE` | `/senders/{id}` | 删除（有未完成 job 时拒绝） |
| `POST` | `/senders/reset-daily` | 手动重置 `sent_today`（调试用） |

### 18.2 收件人

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/recipients?state=&q=&page=` | 列表 + 分页 |
| `POST` | `/recipients/import` | `{"text": "a@b.com\nc@d.com", "tags": "vip"}` |
| `DELETE` | `/recipients/{id}` | 删除 |
| `POST` | `/recipients/import-to-unsubscribe` | 加入退订黑名单 |

### 18.3 模板

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/templates` | 列表 |
| `POST` | `/templates` | 新建 |
| `PATCH` | `/templates/{id}` | 修改 |
| `POST` | `/templates/{id}/duplicate` | **复制**（返回新模板） |
| `POST` | `/templates/{id}/preview` | 预览（传 `recipient_id` 可选） |
| `DELETE` | `/templates/{id}` | 删除（被 campaign 引用时拒绝） |

### 18.4 群发

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/campaigns` | 列表 |
| `POST` | `/campaigns` | 创建（返回容量预估） |
| `POST` | `/campaigns/{id}/start` | 开始（生成 job 队列） |
| `POST` | `/campaigns/{id}/pause` | 暂停（不 kill 已发出去的） |
| `POST` | `/campaigns/{id}/resume` | 继续 |
| `POST` | `/campaigns/{id}/abort` | 终止（剩余 job 标记 `aborted`） |
| `GET` | `/campaigns/{id}/jobs?status=` | 逐封日志 |
| `GET` | `/campaigns/{id}/stats` | 实时统计（SSE 推送） |

### 18.5 容量预估（界面必用）

```http
POST /api/mailer/campaigns/estimate
Content-Type: application/json

{
  "template_id": 3,
  "sender_ids": [1, 2],
  "per_sender_cap": 4,
  "recipient_count": 120
}
```

```json
{
  "capacity_today": 8,
  "days_needed": 15,
  "per_sender": [
    {"email": "aasxxx0471@hotmail.com", "quota": 4, "used": 1, "left": 3},
    {"email": "sender003@hotmail.com", "quota": 4, "used": 0, "left": 4}
  ],
  "warnings": ["需要 15 天才能发完，要不要加账号？"]
}
```

### 18.6 外部客户（sub2api）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/integrations/sub2api` | 返回 `{base_url, key_set, configured, last_sync_at, customers}`（不回传 API Key） |
| `PUT` | `/integrations/sub2api` | `{base_url, api_key?}`；`api_key` 留空表示不修改 |
| `POST` | `/integrations/sub2api/test` | 拉 1 页验证连接，返回 `{ok, total}` |
| `POST` | `/integrations/sub2api/sync` | 全量分页拉取并覆盖缓存（单页 100，最多 200 页） |
| `GET` | `/integrations/sub2api/customers` | 筛选 + 排序 + 分页：`q / status / role / last_active_before / last_used_before / created_from / created_to / min_score / max_score / sort_by / sort_order / page / page_size` |
| `POST` | `/integrations/sub2api/import` | `{ids[] \| all, group_id, filters?}`；写入收件人与分组 |

上游只读接口：`GET <base_url>/api/v1/admin/users?page=&page_size=100`，鉴权头 `x-api-key: <admin-api-key>`；
响应 `{code:0, data:{items[], total, page, page_size, pages}}`，时间字段为 RFC 3339。

**时间筛选语义**（Unix 秒，0 表示不限）：

- `last_active_before` / `last_used_before`：`last_*_at = 0`（从未活跃/使用）或 `< 阈值`，即「N 天没动过」。
- `created_from` / `created_to`：注册时间闭区间。
- `min_score` / `max_score`：评分区间，默认 `0–100`。
- `sort_by`：`score`（默认）/ `email` / `last_active_at` / `last_used_at` / `created_at` / `balance` / `total_recharged` / `current_concurrency` / `status`；
  `sort_order` 为 `asc` / `desc`（默认 `desc`）。排序在分页前对全部筛选结果生效。

**活跃评分（满分 100）**：

| 维度 | 分值 | 规则 |
|---|---|---|
| 最后活跃 | 45 | ≤3 天 45；≤7 天 37；≤30 天 25；≤90 天 12；≤180 天 5；更久 0 |
| 最后使用 | 30 | ≤3 天 30；≤7 天 26；≤30 天 17；≤90 天 8；更久 0 |
| 注册时长 | 10 | ≤30 天 10；≤90 天 7；≤365 天 4；更久 2 |
| 余额 | 5 | `balance > 0` |
| 充值记录 | 5 | `total_recharged > 0` |
| 实时并发 | 5 | `current_concurrency > 0` |

`status != 'active'` 直接 0 分并标记「已停用」。分层：高活跃 80–100、活跃 60–79、一般 40–59、沉睡 20–39、流失 0–19。

**筛选 → 群发流程**：同步缓存 → 按时间/评分筛选 → 勾选或「全部筛选结果」导入目标分组 → 在群发任务中选择该分组。

### 18.7 优惠券规则与兑换码

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET/POST` | `/coupons/rules` | 规则列表 / 新建 |
| `PATCH/DELETE` | `/coupons/rules/{id}` | 修改 / 删除 |
| `GET` | `/campaigns/{id}/jobs/{job_id}` | 单封邮件详情（含 body、券信息） |
| `PATCH` | `/campaigns/{id}/jobs/{job_id}` | 修改排队中邮件的 `subject/body` |

上游接口（sub2api 管理员 API）：

```http
POST <base_url>/api/v1/admin/redeem-codes/generate
x-api-key: <admin-api-key>
Idempotency-Key: mailer-job-<job_id>
Content-Type: application/json

{"count":1,"type":"balance","value":10,"expires_at":"2027-01-05T00:00:00+08:00"}
```

订阅类型额外传 `group_id` 和 `validity_days`。响应 `data[0].code` 即兑换码。
注意：生成的兑换码**未绑定用户**，谁拿到都能兑换；邮件只发给目标客户，不要在公开渠道展示。

规则匹配语义：

- 所有条件取交集；`0` 表示不限制（评分上限默认 100）。
- `active_days_min/max` 是「距最后活跃天数」；从未活跃按 1,000,000 天处理。
- `created_days_min/max` 是注册天数。
- 规则按 `priority DESC, id ASC` 排序，第一条命中即停止。
- `require_active=1` 时只匹配 `status=active` 的客户。
- `message` 为空时按评分分层生成默认文案；非空时用模板变量渲染后替换 `{{auto_message}}`。

示例：

| 规则 | 条件 | 动作 |
|---|---|---|
| 高活跃回馈 | 评分 80–100 | 余额 20 元券，30 天有效 |
| 沉睡唤醒 | ≥30 天未活跃 | 余额 10 元券，15 天有效 |
| 新用户礼 | 注册 ≤7 天且余额 0 | 余额 5 元券 |
| 兜底 | 无其他条件 | 余额 3 元券 |

### 18.8 发送并发设置

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/settings/scheduler` | `{concurrency, max}`，默认 4，max=20 |
| `PUT` | `/settings/scheduler` | `{concurrency: 1–20}`，5 秒内生效，无需重启 |

并发只提高同时使用不同发件账号的数量；单账号日配额、任务配额、最小间隔和 554 冷却仍然生效。

### 18.9 附件

| 方法 | 路径 | 说明 |
|---|---|---|
| `POST` | `/attachments/upload` | `{filename, data(base64), inline?}`；`inline=true` 返回 `cid` |
| `POST` | `/campaigns` | 可选 `attachments: [path]` 和 `inline_images: [{path, cid}]`；最多各 5 个、单文件 10 MB、总计 15 MB |

- 禁止可执行/脚本扩展名；只允许引用 `attachments/` 下的文件。
- 普通附件随每封邮件发送；`inline_images` 要求 HTML 模板，正文用 `<img src="cid:...">` 引用。
- 正文图片仍建议使用 HTTPS 外链，附件/内嵌图片更容易触发垃圾邮件过滤。

---

## 19. 界面结构

### 19.1 页面

```
┌─ 发件账号 ──────────────────────────────┐
│  导入 / 状态 / 今日配额 / 探活 / 冷却中   │
├─ 收件人 ────────────────────────────────┤
│  导入 / 去重 / 标签 / 退订黑名单          │
├─ 外部客户 ──────────────────────────────┤
│  sub2api 连接 / 同步 / 活跃评分 / 时间筛选 │
│  → 勾选或按筛选结果导入收件人分组          │
├─ 发件模板 ──────────────────────────────┤
│  列表 / 新建 / 编辑 / 复制 / 预览         │
├─ 优惠券 ────────────────────────────────┤
│  规则 CRUD / 优先级 / 条件 / 发券动作     │
├─ 群发 ──────────────────────────────────┤
│  顶部：发送并发 [4]                       │
│  向导：收件人 → 发件账号 → 模板 → 配额     │
│        → 容量预估 → 预览 → 开始           │
└─ 发送日志 ──────────────────────────────┘
   逐封：时间 / 收件人 / 发件账号 / 状态 / 错误
```

### 19.2 模板编辑页

```
┌──────────────────────────────────────────────┐
│ 名称  [TokenAV 福利更新            ]          │
│ 发件人 [TokenAV 团队              ]  ⓘ 显示名 │
│ 格式   (●) 纯文本   ( ) HTML                  │
│                                               │
│ 主题  [TokenAV 近期福利更新，顺带说声抱歉与感谢]│
│                                               │
│ 正文  ┌──────────────────────────────────┐   │
│       │ 您好，                            │   │
│       │ 我们是 TokenAV（https://...）      │   │
│       │ ...                              │   │
│       └──────────────────────────────────┘   │
│                                               │
│ 变量：{{email}} {{name}} {{sender_name}} {{date}}│
│                                               │
│ ⚠ 主题含「测试」容易进垃圾箱                   │
│                                               │
│ [预览]  [复制此模板]  [保存]                   │
└──────────────────────────────────────────────┘
```

### 19.3 群发向导

```
步骤 1/4 · 选收件人
  ○ 全部待发（120）
  ○ 按标签：[vip] [普通] [流失]
  ☑ 排除 30 天内已发过的

步骤 2/4 · 选发件账号
  ☑ aasxxx0471@hotmail.com    今日 1/4   冷却中
  ☑ sender003@hotmail.com   今日 0/4
  ☐ sender005@hotmail.com    今日 4/4   已满

  单个账号最多发：[4] 封
  同账号间隔：[3] 秒
  批量大小：[5]（0=关闭）  批次间隔：[45] 秒
  附件：[添加附件] 最多 5 个，单文件 10 MB，总计 15 MB
  ☐ 忽略 30 天去重（允许重发最近发过的收件人）
  正文图片：[添加正文图片] 仅 HTML 模板；点「片段」复制 <img src="cid:...">

步骤 3/4 · 选模板
  [TokenAV 福利更新]  From: TokenAV 团队

步骤 4/4 · 确认
  ┌─────────────────────────────┐
  │ 收件人    120 个             │
  │ 发件账号  2 个（有效 1 个）   │
  │ 日容量    4 封               │
  │ 预计      30 天              │
  │ ⚠ 时间较长，建议补充账号      │
  └─────────────────────────────┘
  [预览第一封]  [开始群发]
```

### 19.4 外部客户页

```
┌ 账号池 > 外部客户  [已配置] [筛选/评分] [连接设置] [同步客户] ┐
├─ 客户列表 1764 ──────────────────────────────────────────────┤
│ 点击列头排序 · [目标分组▾] [全部筛选结果入组]                 │
│ ☐ 邮箱 / 用户名   评分  最后活跃  最后使用  注册  …  状态     │
│ ☐ mock@example    82 高活跃  …      …       …      …  正常     │
│ …（表格填满剩余高度，内部滚动，表头吸顶）                      │
│ 第 1 / 36 页，共 1764 个客户          [上一页] [下一页]       │
└──────────────────────────────────────────────────────────────┘
[筛选/评分] 和 [连接设置] 打开右侧抽屉：
  筛选抽屉：搜索 / 状态 / 最低评分 / 未活跃天数 / 注册区间 / 查询 / 重置
  连接抽屉：Base URL / 管理员 API Key / 保存 / 测试连接 / 缓存状态
勾选后出现批量条：[目标分组▾] [加入所选到分组] [清除]
列表卡片占满剩余高度；分页固定在卡片底部，始终可见。
点击“客户/评分/最后活跃/最后使用/注册时间/余额/并发/状态”列头切换升序/降序。
```

### 19.5 优惠券页与发信联调

```
┌─ 优惠券规则 ───────────────────────────────────┐
│ [新建规则]                                     │
│ 启用  规则        匹配条件       发券动作  优先级│
│ ☑    高活跃回馈   评分 80–100    余额 20 …   100│
│ ☑    沉睡唤醒     ≥30 天未活跃   余额 10 …    50│
└────────────────────────────────────────────────┘
新建/编辑弹窗：名称 · 优先级 · 启用 · 仅正常账号
条件：评分 / 余额 / 累计充值 / 未活跃天数 / 注册天数
动作：类型（余额/并发/订阅/邀请）· 面额 · 订阅分组/天数
      兑换码有效期 · 自定义自动文案
```

- 群发创建弹窗增加「按优惠券规则发券」勾选，显示启用规则数。
- 任务进度弹窗增加「优惠券」列和排队项「编辑」按钮；编辑弹窗可逐客户改主题/正文。
- 模板编辑页展示全部可用变量；预览用 `SAMPLE-CODE`、示例客户数据渲染。

---

## 20. 实现清单

按依赖顺序，每条可独立验收：

| # | 任务 | 验收 |
|---|---|---|
| 1 | SQLite schema + 迁移 | 建表成功，`CHECK` 生效 |
| 2 | 发件账号导入 + 探活 | 50 个号全部 `verify` 通过 |
| 3 | 收件人导入 + 去重 | 重复地址只留一个 |
| 4 | 模板 CRUD + 复制 | 复制出 `X 副本`、`X 副本 2` |
| 5 | 模板预览（iframe sandbox） | 带 `<script>` 的内容不执行 |
| 6 | 发送前检查 | 主题含「测试」弹警告 |
| 7 | 容量预估接口 | 120 收件人 / 2 账号 / 4 封 → 15 天 |
| 8 | 队列生成 | 每个 job 只有 1 个收件人 |
| 9 | 发送循环 | 按配额轮转，`To` 里只有一个地址 |
| 10 | 限流处理 | 触发 `554` 的账号 24h 不再被选 |
| 11 | 断点续跑 | 杀掉进程重启，不重复发 |
| 12 | 实时进度（SSE） | 界面数字实时跳 |
| 13 | HTML 模式 | 同时带 `text/plain` 降级 |
| 14 | 退信识别 | 主题含 `Undeliverable` 的自动标 `bounced` |
| 15 | sub2api 客户同步 | 管理员 Key 分页拉取并本地缓存 |
| 16 | 活跃评分与筛选 | 按最后活跃/使用/注册时间/评分筛出目标客户 |
| 17 | 外部客户导入分组 | 勾选或全部筛选结果一键进入收件人分组 |
| 18 | 优惠券规则 CRUD | 评分/余额/时间条件，优先级匹配 |
| 19 | 发信前创建兑换码 | 幂等、失败重试、不发送无券邮件 |
| 20 | 个性化正文 | 模板变量 + 自动文案 + 逐客户手动编辑 |

---

## 21. 已知限制

| 限制 | 数值 | 说明 |
|---|---|---|
| 单账号日发信 | 3–4 封 | 硬限制，`554` 拦不住 |
| 50 账号总容量 | ~150 封/天 | 留 25% 余量 |
| 发件地址 | 只能是 hotmail 账号本身 | 见 13.3，不能伪造 |
| 加号别名 | 不能发信 | 只能收 |
| token 有效期 | 1 小时 | 自动刷新 |

**超过 500 封/天，必须换 ESP（12.3 节）。**

---

## 22. sub2api 运维与利润

### 22.1 口径

- 利润 = 账号当天用户扣费 − 账号当天上游余额消耗。
- 成本只看上游钱包余额的**下降**；余额上升视为充值（topup），不计入成本。
- 不处理订阅消耗，不把用户充值计入利润。
- 所有金额按人民币处理，不做汇率换算。

### 22.2 钱包归并

- 同一上游站点（规范化 host，去掉 `www.`、`api.`、端口后的 `/v1` 等路径）且余额接近的账号，视为同一上游钱包。
- 同站点、余额几乎相同（≤0.05%）的钱包会自动合并；手动拆分过的钱包会被锁定，不再自动合并。
- 共享钱包的成本只计一次，再按账号当天用户扣费占比分摊到账号。
- 管理员 API 不返回原始 `api_key`，无法精确判断「url + key 相同」，因此用 host + 余额指纹做启发式归并，并提供手动合并/拆分兜底。
- 无法读到余额的账号挂到该站点主钱包，不单独产生成本桶。

### 22.3 采样与日期

- 默认每 5 分钟采样一次，可在 1–1440 分钟之间调整。
- 默认每 15 分钟对余额快照过期的账号主动触发一次上游探针（0 关闭），避免 sub2api 缓存过旧导致长期没有成本。
- 每次采样同时记录：钱包余额快照、账号倍率、今日用户扣费。
- 余额快照由本软件持久化；sub2api 本身不提供历史余额曲线。
- 当天第一次采样前若已有前一采样（含前一天），该钱包当天成本记为**完整**；否则记为**部分**（自首次采样起），仍参与合计并标注 `余额(部分)`。
- 采样时间倒退或重复的探针数据会被丢弃，不产生成本。

### 22.4 未知成本

- 余额接口不可用、或当天没有任何可用基线的账号，成本为未知。
- 未知成本账号默认不计入利润合计，单独展示其用户扣费。
- 支持手动补录账号-日期级成本；手动成本优先，补录后参与合计。

### 22.5 倍率

- 每次采样记录 `cost_multiplier`，发生变化时写入倍率历史。

### 22.6 API

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api/mailer/ops/settings` | 采样间隔、最近采样、账号/钱包数量 |
| PUT | `/api/mailer/ops/settings` | 保存采样间隔 |
| POST | `/api/mailer/ops/sample` | 立即采样 |
| GET | `/api/mailer/ops/report?from=&to=&platform=&account_id=&include_unknown=` | 利润报表 |
| PUT/DELETE | `/api/mailer/ops/manual-cost` | 补录/删除手动成本 |
| POST | `/api/mailer/ops/wallets/merge` | 合并两个钱包 |
| POST | `/api/mailer/ops/wallets/split` | 把账号拆为独立钱包 |

### 22.7 界面

- 「利润」页：用户扣费、上游余额消耗、利润、毛利率四个指标 + 日环比。
- 筛选：日期范围、平台、账号、是否显示未知成本。
- 表格：日期 / 账号 / 平台 / 钱包 / 倍率 / 用户扣费 / 上游成本 / 利润 / 毛利率 / 来源 / 补成本。
- 「钱包」弹窗：查看每个钱包下的账号，支持合并与拆分。

---

**文档结束。** 实现时遇到本文没覆盖的情况，按「先测再写规则」的原则补充，不要凭直觉加约束。

产品层（13–21 章）的所有规则都可以在 `docs/` 下继续补，协议层（1–12 章）的结论有实测支撑，不要为了「最佳实践」改掉它。

> 协议层规范见 [01-protocol.md](01-protocol.md)（0–12 章 + 附录）。
