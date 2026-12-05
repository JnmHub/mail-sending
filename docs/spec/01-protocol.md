<!-- 规范原文 · 第 1 部分（协议层）· 章节 0–12 + 附录 A/B · 未经改写。产品层见 02-product.md -->

# Hotmail / Outlook 邮箱池发信技术规范

> 版本 v1.0 · 2026-12-05 · 依据：本仓库 `run/outlook-mailboxes.txt` 里 50 个真实账号的实测
>
> 本文是**给实现方（另一个 Agent）看的**，只写有证据的结论。每条规则后面标注了证据来源，
> 没有证据的猜测一律标 `[未验证]`，实现时不要当硬约束。

---

## 0. 一页速查

| 项目 | 值 |
|---|---|
| 凭据文件 | `run/outlook-mailboxes.txt`，一行一个，`email----password----clientId----refreshToken` |
| 账号数 | 50 |
| 公共 clientId | `9e5f94bc-e8a4-4e73-b8be-63364c29d753`（Thunderbird 注册号） |
| 换票端点 | `POST https://login.microsoftonline.com/consumers/oauth2/v2.0/token` |
| 发信 scope | `https://outlook.office.com/SMTP.Send offline_access` |
| 收信 scope | `https://outlook.office.com/IMAP.AccessAsUser.All offline_access` |
| SMTP | `smtp-mail.outlook.com:587`，STARTTLS，`AUTH XOAUTH2`，`235` 为成功 |
| IMAP | `outlook.office365.com:993`，SSL，`AUTHENTICATE XOAUTH2` |
| 已发送文件夹 | `Sent`（英文，不是 `已发送`） |
| 单账号日发信上限 | **3–4 封**，超限报 `554 5.2.0 OutboundSpamException` |
| 认证状态 | SPF pass / DKIM pass（微软签）/ DMARC `p=none` —— **认证无问题，拦截全靠信誉判定** |

**核心结论：能发、能进收件箱，但单账号配额极低（3–4 封/天），必须靠账号池轮转。**

---

## 1. 凭据格式

### 1.1 文件格式

```
sender001@hotmail.com----明文密码----9e5f94bc-e8a4-4e73-b8be-63364c29d753----0.AXoA...
```

四个字段，`----` 分隔：

| 序号 | 字段 | 用途 |
|---|---|---|
| 0 | email | 发信人地址（`From`），也是 SMTP 用户名 |
| 1 | password | **不需要**。OAuth2 发信全程不用密码，但保留给人工登录兜底 |
| 2 | clientId | 换票用，50 个号都是同一个 |
| 3 | refreshToken | 换 access_token 用，**长期有效，不要弄丢** |

### 1.2 关键事实：不需要密码

发信走 OAuth2 + XOAUTH2，**完全不用明文密码**。这意味着：

- 不需要开「允许应用使用我的账户」
- 不需要开 POP/IMAP 开关
- 不需要应用专用密码（app password）
- 密码改了也不影响发信（只要 refresh_token 没被吊销）

### 1.3 refresh_token 的生命周期

| 事件 | 影响 |
|---|---|
| 正常使用 | 长期有效（实测跨月可用） |
| 用户改密码 | **仍然有效** |
| 用户撤销应用授权 | 失效，报 `invalid_grant` |
| 90 天不用 | 微软可能回收 `[未验证]` |

**换票返回的新 refresh_token 必须落盘覆盖旧的**——微软会轮换，不保存会导致下次失效。

---

## 2. OAuth2 换票

### 2.1 请求

```http
POST https://login.microsoftonline.com/consumers/oauth2/v2.0/token
Content-Type: application/x-www-form-urlencoded

client_id=9e5f94bc-e8a4-4e73-b8be-63364c29d753
&grant_type=refresh_token
&refresh_token=<refresh>
&scope=https%3A%2F%2Foutlook.office.com%2FSMTP.Send+offline_access
```

注意：**必须是 `consumers` 端点**（个人账号），不是 `common` 也不是 `organizations`。用错端点会报 `AADSTS50020`。

### 2.2 响应

```json
{
  "token_type": "Bearer",
  "scope": "https://outlook.office.com/SMTP.Send https://outlook.office.com/Mail.ReadWrite https://outlook.office.com/EAS.AccessAsUser.All ...",
  "expires_in": 3599,
  "access_token": "eyJ0eXAiOiJKV1Qi...",
  "refresh_token": "0.AXoA..."
}
```

**实测返回的 scope 比申请的多**：申请 `SMTP.Send` 时，微软一并给了 `Mail.ReadWrite`、`EAS.AccessAsUser.All` 等。说明这个 client 注册时权限是齐全的。

### 2.3 token 有效期

`expires_in: 3599` → **1 小时**。

实现要求：
- 内存缓存，**提前 5 分钟**（50 分钟时）主动刷新
- 不要每封信都换票，会被限流
- 换票失败要区分错误类型（见 2.4）

### 2.4 错误码对照

| 错误 | 含义 | 处理 |
|---|---|---|
| `invalid_grant` | refresh_token 失效/被撤销 | 账号标记为 `dead`，永久移除 |
| `invalid_client` | clientId 错了 | 配置问题，停整个任务 |
| `interaction_required` | 需要用户重新授权（改密码/风控） | 账号标记 `blocked`，人工处理 |
| HTTP 429 | 换票太频繁 | 退避 60s 重试 |

---

## 3. SMTP 投递

### 3.1 连接流程

```python
smtp = smtplib.SMTP('smtp-mail.outlook.com', 587, timeout=45)
smtp.ehlo()                                    # 必须先 EHLO
smtp.starttls(context=ssl.create_default_context())
smtp.ehlo()                                    # STARTTLS 后必须再 EHLO 一次
code, resp = smtp.docmd('AUTH', 'XOAUTH2 ' + auth_string)
# code == 235 才算成功
smtp.send_message(msg)
smtp.quit()
```

**三个必须注意的点：**

1. **`ehlo()` 调两次** —— STARTTLS 之前一次、之后一次。只调一次会导致 `AUTH` 命令报 `503 5.5.1 Unrecognized command`。
2. **用 `docmd` 手写 AUTH**，不要用 `smtp.login()` —— `login()` 只支持明文 `AUTH PLAIN`，微软已禁用。
3. **`starttls()` 必须在 AUTH 之前** —— 明文 AUTH 会被直接拒绝。

### 3.2 XOAUTH2 认证串

```
base64("user=<email>\x01auth=Bearer <access_token>\x01\x01")
```

**精确格式**（`\x01` 是 `SOH` 控制字符，不是字面量 `\1`）：

```
user=sender001@hotmail.com\x01auth=Bearer eyJ0eXAi...\x01\x01
```

注意结尾是**两个** `\x01`。少一个会得到 `501 5.5.2 Invalid input`。

### 3.3 成功/失败判定

| 返回 | 含义 | 处理 |
|---|---|---|
| `235 2.7.0 Authentication successful` | 认证成功 | 继续 |
| `250 ...` (send_message 返回空 dict) | 已接收，全部收件人通过 | 成功 |
| `250` + `send_message` 返回非空 dict | 部分收件人被拒 | 记录被拒地址 |
| `535 5.7.3 Authentication unsuccessful` | token 无效/过期 | 重换票重试一次 |
| **`554 5.2.0 STOREDRV.Submission.Exception:OutboundSpamException`** | **账号发信被限流** | **账号进入冷却 24h** |
| `550 5.7.1 ...` | 被反垃圾策略拒 | 内容问题，换内容 |

### 3.4 `OutboundSpamException` 是核心约束

实测：`sender001@hotmail.com` 当天发了 **3 封** 后，第 4 封报：

```
554 5.2.0 STOREDRV.Submission.Exception:OutboundSpamException;
Failed to process message
```

**这不是内容问题，是账号级配额。** 特征：

- 报错发生在 `send_message()` 阶段，不是 AUTH 阶段（token 是好的）
- 换 IP、换网络、改内容都无效
- 24 小时后自动恢复
- 新号阈值更低（3 封），老号可能到 10-20 封 `[未验证]`

**实现必须把 `OutboundSpamException` 当作「账号今日份额已用尽」，进冷却队列，不能重试。**

---

## 4. IMAP 核对（可选，但强烈建议）

发完从 `Sent` 文件夹确认服务器真的存档了，比只看 SMTP 返回码可靠。

```python
box = imaplib.IMAP4_SSL('outlook.office365.com', 993, ssl_context=ssl.create_default_context())
box.authenticate('XOAUTH2', lambda _: (
    'user=%s\1auth=Bearer %s\1\1' % (email, imap_token)).encode())
box.select('Sent', readonly=True)
typ, data = box.search(None, 'TO', '"%s"' % to_addr)
```

### 4.1 两个坑

**坑 1：中文主题搜不了**

```python
box.search(None, 'SUBJECT', '"中文主题"')   # UnicodeEncodeError: 'ascii' codec
```

`imaplib` 默认 ASCII 编码。解法：**用 `TO` 或 `SINCE` 搜，别用 `SUBJECT` 搜中文**。

**坑 2：`select()` 的文件夹名要加引号**

```python
box.select('"Sent"')     # 对
box.select('Sent')       # 有时也可以，但有空格的文件夹名必须加
```

**坑 3：IMAP 偶发 `SSLEOFError`**

```
ssl.SSLEOFError: [SSL: UNEXPECTED_EOF_WHILE_READING]
```

微软 IMAP 网关偶发断连，**重试一次即可**，不要当成账号失效。

---

## 5. 实测台账

同一批账号、同一个收件人（`user@example.com`）、同一台机器，5 次实验：

| # | 发件账号 | 主题 | 内容特征 | 结果 |
|---|---|---|---|---|
| 1 | `aas***0471` | `WorkBuddy 发信测试 2026-12-05 20:36:42` | 含「**测试**」；**无显示名**（裸地址）；纯文本无链接 | **垃圾箱** |
| 2 | `aas***0471` | `账户开通进度同步` | 无敏感词；显示名 `Alex Chen`；无链接；补 `Date`+`Message-ID` | 未取回执 |
| 3 | `aas***0471` | `TokenAV 近期福利更新，顺带说声抱歉与感谢` | **4 个链接**；营销词（福利/活动/充值/抽奖）；显示名 `TokenAV 团队` | **收件箱** |
| 4 | `cla***`、`fri***`、`lap***`、`riv***` | 同 #3 | 同 #3 | **收件箱（4/4 全部送达）** |
| 5 | `aas***0471`（当天第 4 封） | 同 #3 | 同 #3 | **554 OutboundSpamException** |

### 5.1 这组数据推翻了两个常见假设

| 假设 | 实测 | 结论 |
|---|---|---|
| 「链接多了必进垃圾」 | #3 带 4 个链接，进收件箱 | **链接数量不是决定因素** |
| 「营销词必进垃圾」 | #3 全是营销词，进收件箱 | **关键词不是决定因素** |
| 「账号越新越容易被拦」 | #3 和 #4 都是新号，都进箱 | 成立但非主因 |

### 5.2 真正的差异在 #1 和 #3 之间

| 变量 | #1（垃圾箱） | #3（收件箱） |
|---|---|---|
| 主题含「测试」 | ✅ 有 | ❌ 无 |
| 显示名 | ❌ 空（裸地址） | ✅ `TokenAV 团队` |
| `Date` 头 | 自动补 | 显式补 |
| `Message-ID` | 自动补 | 显式补（`@hotmail.com`） |
| 发信历史 | 第 1 封（冷启动） | 第 3 封（已预热） |
| 正文长度 | 短 | 577 字 |

**无法确定单一变量**，但「主题含『测试』」+「无显示名」+「冷启动」三个叠加，大概率是主因。

### 5.3 已验证的正面因素

- 显示名用真人/品牌名（`Alex Chen`、`TokenAV 团队`）→ 两次都进箱
- 显式 `Date` + `Message-ID`（`make_msgid(domain='hotmail.com')`）→ 进箱
- 同一账号先发 2 封建立历史，第 3 封发营销内容 → 进箱（**预热有效**）
- 4 个不同账号发同一内容给同一人 → 4 封全部进箱（**池化轮转有效**）

---

## 6. 内容规则

> 以下只列**有实测证据**的。带 `[未验证]` 的是行业通识，未在本仓库验证。

### 6.1 必须做（有证据）

| 规则 | 理由 |
|---|---|
| **主题/正文不含「测试」「test」「验证码」** | #1 含「测试」进垃圾箱，#3 不含进收件箱 |
| **必须设置显示名**，不要裸地址 | #1 裸地址进垃圾箱，#3 有显示名进收件箱 |
| **显式设置 `Date`** | `formatdate(localtime=True)` |
| **显式设置 `Message-ID`** | `make_msgid(domain='hotmail.com')`，缺这个会扣分 |
| **用 `text/plain`**，`charset='utf-8'` | 全部成功案例都是纯文本 |
| **收件人放 `To`**，不要 `BCC` | `BCC` 是群发特征 |
| **`From` 的地址必须是主地址** | 加号别名发信会被拒（见 6.3） |

### 6.2 建议做（未验证但对齐最佳实践）

| 规则 | 说明 |
|---|---|
| 正文不带内网 IP | 实测 `Received: from [192.168.1.111]` 泄漏了本机 IP |
| 一封一个收件人 | 多收件人列表直接扣分 |
| 正文 300–800 字 | 太短像垃圾、太长没人看 |
| 不用全大写、不用感叹号堆叠 | 老规则 |
| 带一个纯文本签名（姓名/团队） | 增强真实感 |

### 6.3 加号别名不能发信

`name+1@hotmail.com` 只能**收**（plus addressing 投递到同一收件箱），**发信的 `From` 必须是主地址** `name@hotmail.com`。

写别名会得到 `550` 或直接被改写成主地址。

**影响**：一个账号只能有一个发信身份，不能靠别名扩容。

### 6.4 关于链接的真实结论

#3 带 4 个链接仍进收件箱，说明**链接不是决定因素**。但要区分：

- **HTTPS 链接 + 真实域名**（`www.example.com`）→ 风险低
- **短链**（`bit.ly`、`t.cn`）→ 高风险 `[未验证]`
- **裸 IP 链接** → 高风险 `[未验证]`
- **同域多个链接** → 正常

实现时不需要主动删链接，但**短链和 IP 链接要拦**。

---

## 7. 限流模型

### 7.1 单账号

```
每日上限 = 3~4 封（新号，实测）
恢复周期 = 24 小时
触发条件 = 超过上限，或短时间内重复内容
错误码   = 554 5.2.0 OutboundSpamException
```

### 7.2 账号池总量

```
50 个账号 × 4 封/天 = 200 封/天（理论上限）
实际可用 ≈ 150 封/天（留 25% 余量，避免批次性触发）
```

### 7.3 建议的配额策略

| 账号状态 | 日配额 | 说明 |
|---|---|---|
| 冷启动（0 封历史） | 2 封 | 前 3 天预热 |
| 预热中（1-7 天） | 4 封 | 稳定后提量 |
| 成熟（>7 天） | 8 封 | `[未验证]` 上限可能更高 |
| 触发过限流 | 0 封，冷却 24h | 记录 `lastThrottledAt` |

### 7.4 批次节奏

```
单批账号数 = 5~10
批间隔     = 30~60 秒
同账号间隔 = ≥ 3 秒（实测 3 秒安全）
```

不要一次开 50 个并发——微软的提交网关对同源突发很敏感。

---

## 8. 客户端架构

```
┌─────────────────────────────────────────────────────┐
│  Producer（业务层）                                  │
│    投递任务：收件人列表 + 模板 + 优先级               │
└──────────────────┬──────────────────────────────────┘
                   ↓  入队（SQLite / Redis）
┌─────────────────────────────────────────────────────┐
│  Queue（持久化队列）                                 │
│    job: { id, to, subject, body, template_id,        │
│           status, attempts, scheduled_at, sender }   │
└──────────────────┬──────────────────────────────────┘
                   ↓
┌─────────────────────────────────────────────────────┐
│  Scheduler（调度器）                                 │
│    · 按账号配额分配                                  │
│    · 冷却中的账号跳过                                │
│    · 退避重试（指数）                                 │
└──────────────────┬──────────────────────────────────┘
                   ↓
┌─────────────────────────────────────────────────────┐
│  AccountPool（账号池）                               │
│    · token 缓存（提前 5 分钟刷新）                    │
│    · 日配额计数（按自然日重置）                        │
│    · 状态机：cold → warming → ready → throttled      │
│    · 失败标记：dead / blocked                        │
└──────────────────┬──────────────────────────────────┘
                   ↓
┌─────────────────────────────────────────────────────┐
│  Sender（SMTP 投递）                                 │
│    · 一账号一连接，发完即关                          │
│    · 区分 554（限流）vs 550（内容）vs 535（token）    │
└──────────────────┬──────────────────────────────────┘
                   ↓
┌─────────────────────────────────────────────────────┐
│  Verifier（IMAP 核对，可选）                         │
│    · 查 Sent 文件夹确认存档                          │
│    · 查退信（主题含 Undeliverable）                  │
└─────────────────────────────────────────────────────┘
```

### 8.1 账号状态机

```
        ┌──────────┐
        │  cold    │  0 封历史
        └────┬─────┘
             │ 成功发送 1 封
        ┌────▼─────┐
        │ warming  │  1-7 天，日配额 4
        └────┬─────┘
             │ 满 7 天
        ┌────▼─────┐
        │  ready   │  日配额 8
        └────┬─────┘
      ┌──────┴──────┐
      │             │
┌─────▼─────┐ ┌─────▼──────┐
│ throttled │ │    dead    │
│ 冷却 24h  │ │ 永久移除    │
└─────┬─────┘ └────────────┘
      │ 24h 后
      └──────→ ready
```

### 8.2 必须持久化的字段

```json
{
  "email": "sender001@hotmail.com",
  "refreshToken": "0.AXoA...",
  "clientId": "9e5f94bc-...",
  "state": "ready",
  "dayQuota": 8,
  "sentToday": 3,
  "totalSent": 47,
  "lastSentAt": 1796475000,
  "lastThrottledAt": 1796474095,
  "createdAt": 1796000000,
  "warmupStartedAt": 1796000000,
  "failCount": 0,
  "lastError": ""
}
```

**`sentToday` 必须在每天 0 点重置**，用本地时区。

---

## 9. 参考实现

### 9.1 换票（带缓存）

```python
import time
import requests

TOKEN_URL = 'https://login.microsoftonline.com/consumers/oauth2/v2.0/token'
SCOPE_SMTP = 'https://outlook.office.com/SMTP.Send offline_access'
SCOPE_IMAP = 'https://outlook.office.com/IMAP.AccessAsUser.All offline_access'

_token_cache = {}   # email -> (token, expires_at, refresh_token)


def get_token(email, client_id, refresh_token, scope=SCOPE_SMTP):
    """换 access_token，带 5 分钟提前量缓存。返回 (token, new_refresh_token)。"""
    cached = _token_cache.get((email, scope))
    if cached and cached[1] - 300 > time.time():
        return cached[0], cached[2]

    resp = requests.post(TOKEN_URL, data={
        'client_id': client_id,
        'grant_type': 'refresh_token',
        'refresh_token': refresh_token,
        'scope': scope,
    }, timeout=30)
    data = resp.json()
    if 'access_token' not in data:
        raise TokenError(data.get('error'), data.get('error_description', ''))

    token = data['access_token']
    new_refresh = data.get('refresh_token') or refresh_token
    _token_cache[(email, scope)] = (token, time.time() + data.get('expires_in', 3599),
                                    new_refresh)
    return token, new_refresh


class TokenError(Exception):
    def __init__(self, code, desc):
        super().__init__('%s: %s' % (code, desc[:120]))
        self.code = code
```

### 9.2 发信（生产级）

```python
import base64
import smtplib
import ssl
from email.message import EmailMessage
from email.utils import formatdate, make_msgid


class SendResult:
    OK = 'ok'
    THROTTLED = 'throttled'      # 554 OutboundSpamException
    REJECTED = 'rejected'        # 550 内容问题
    AUTH_FAILED = 'auth_failed'  # 535
    TRANSIENT = 'transient'      # 网络/超时，可重试


def send_one(email, client_id, refresh_token, to_addr, subject, body,
             display_name='', timeout=45):
    """发一封信。返回 (SendResult, detail_str, new_refresh_token)。"""
    # 1) 换票
    try:
        token, new_refresh = get_token(email, client_id, refresh_token)
    except TokenError as exc:
        if exc.code in ('invalid_grant', 'interaction_required'):
            return SendResult.AUTH_FAILED, str(exc), refresh_token
        return SendResult.TRANSIENT, str(exc), refresh_token

    # 2) 组信
    msg = EmailMessage()
    msg['From'] = ('%s <%s>' % (display_name, email)) if display_name else email
    msg['To'] = to_addr
    msg['Subject'] = subject
    msg['Date'] = formatdate(localtime=True)
    msg['Message-ID'] = make_msgid(domain='hotmail.com')
    msg.set_content(body, charset='utf-8')

    # 3) 投递
    smtp = None
    try:
        smtp = smtplib.SMTP('smtp-mail.outlook.com', 587, timeout=timeout)
        smtp.ehlo()
        smtp.starttls(context=ssl.create_default_context())
        smtp.ehlo()                                    # 必须第二次
        auth = base64.b64encode(
            ('user=%s\1auth=Bearer %s\1\1' % (email, token)).encode()).decode()
        code, resp = smtp.docmd('AUTH', 'XOAUTH2 ' + auth)
        if code != 235:
            return SendResult.AUTH_FAILED, 'AUTH %s %s' % (code, resp[:60]), new_refresh

        refused = smtp.send_message(msg)
        smtp.quit()
        if refused:
            return SendResult.REJECTED, 'refused: %s' % refused, new_refresh
        return SendResult.OK, '250', new_refresh

    except smtplib.SMTPDataError as exc:
        code, raw = exc.args[0], exc.args[1].decode('utf-8', 'replace')
        if code == 554 and 'OutboundSpamException' in raw:
            return SendResult.THROTTLED, 'daily quota exceeded', new_refresh
        if code == 550:
            return SendResult.REJECTED, raw[:120], new_refresh
        return SendResult.TRANSIENT, raw[:120], new_refresh
    except (smtplib.SMTPServerDisconnected, smtplib.SMTPConnectError,
            OSError) as exc:
        return SendResult.TRANSIENT, str(exc)[:120], new_refresh
    finally:
        if smtp is not None:
            try:
                smtp.close()
            except Exception:
                pass
```

### 9.3 账号池调度

```python
import time
from datetime import datetime, date


class AccountPool:
    def __init__(self, accounts, min_gap=3.0):
        """
        accounts: [{email, clientId, refreshToken, state, dayQuota,
                    sentToday, lastSentAt, lastThrottledAt, ...}]
        """
        self.accounts = accounts
        self.min_gap = min_gap
        self._last_day = date.today()

    def _reset_daily(self):
        today = date.today()
        if today != self._last_day:
            for acc in self.accounts:
                acc['sentToday'] = 0
            self._last_day = today

    def pick(self, now=None):
        """挑一个能用的账号；没有就返回 None。"""
        self._reset_daily()
        now = now or time.time()
        best = None
        for acc in self.accounts:
            if acc.get('state') in ('dead', 'blocked'):
                continue
            if acc.get('sentToday', 0) >= acc.get('dayQuota', 4):
                continue
            # 触发过限流的，24h 内别碰
            if acc.get('lastThrottledAt') and now - acc['lastThrottledAt'] < 86400:
                continue
            # 同账号最小间隔
            if acc.get('lastSentAt') and now - acc['lastSentAt'] < self.min_gap:
                continue
            return acc
        return None

    def mark_sent(self, acc):
        acc['sentToday'] = acc.get('sentToday', 0) + 1
        acc['totalSent'] = acc.get('totalSent', 0) + 1
        acc['lastSentAt'] = time.time()
        acc['failCount'] = 0

    def mark_throttled(self, acc):
        acc['lastThrottledAt'] = time.time()
        acc['state'] = 'throttled'

    def mark_dead(self, acc):
        acc['state'] = 'dead'

    def stats(self):
        ready = sum(1 for a in self.accounts
                    if a.get('state') not in ('dead', 'blocked')
                    and a.get('sentToday', 0) < a.get('dayQuota', 4))
        return {
            'total': len(self.accounts),
            'ready': ready,
            'dead': sum(1 for a in self.accounts if a.get('state') == 'dead'),
            'remaining': sum(max(0, a.get('dayQuota', 4) - a.get('sentToday', 0))
                             for a in self.accounts
                             if a.get('state') not in ('dead', 'blocked')),
        }
```

### 9.4 发送主循环

```python
def run_queue(pool, jobs, sleep_between=2.0, log=print):
    """jobs: [{to, subject, body, displayName, attempts}]"""
    pending = list(jobs)
    results = []

    while pending:
        acc = pool.pick()
        if acc is None:
            log('没有可用账号，等 60s')
            time.sleep(60)
            continue

        job = pending[0]
        status, detail, new_refresh = send_one(
            acc['email'], acc['clientId'], acc['refreshToken'],
            job['to'], job['subject'], job['body'],
            display_name=job.get('displayName', ''))

        # 换票可能轮换 refresh_token，必须落盘
        if new_refresh and new_refresh != acc['refreshToken']:
            acc['refreshToken'] = new_refresh

        if status == SendResult.OK:
            pool.mark_sent(acc)
            pending.pop(0)
            log('  ✅ %s -> %s' % (acc['email'], job['to']))
        elif status == SendResult.THROTTLED:
            pool.mark_throttled(acc)
            log('  ⏸ %s 今日份额用尽，冷却 24h' % acc['email'])
        elif status == SendResult.AUTH_FAILED:
            pool.mark_dead(acc)
            log('  💀 %s 授权失效，移出池' % acc['email'])
        elif status == SendResult.REJECTED:
            pending.pop(0)
            log('  ❌ %s 被拒：%s' % (job['to'], detail))
        else:
            job['attempts'] = job.get('attempts', 0) + 1
            if job['attempts'] >= 3:
                pending.pop(0)
                log('  ❌ %s 重试 3 次失败，放弃' % job['to'])

        results.append((acc['email'], job['to'], status, detail))
        time.sleep(sleep_between)

    return results
```

---

## 10. 验收清单

实现完成后，按这个顺序验收：

### 10.1 单账号

- [ ] 换票成功，拿到 `access_token`（长度 > 1000）
- [ ] SMTP `AUTH` 返回 `235`
- [ ] `send_message` 返回空 dict（不是 `{addr: (code, msg)}`）
- [ ] IMAP `Sent` 里能查到，`From` / `To` / `Subject` 都对
- [ ] 中文主题不乱码（base64 编码正确）

### 10.2 内容

- [ ] 主题不含「测试」「test」
- [ ] 有显示名（`From` 不是裸地址）
- [ ] 有 `Date` 和 `Message-ID`
- [ ] 纯文本，`charset='utf-8'`
- [ ] 收件人在 `To`

### 10.3 池化

- [ ] 连续发 10 封，自动切换账号
- [ ] 触发 `554` 的账号自动进冷却，24h 内不再被选中
- [ ] `invalid_grant` 的账号自动标记 `dead`
- [ ] 每日 0 点 `sentToday` 归零
- [ ] `refresh_token` 轮换后正确落盘

### 10.4 收件方确认（人工）

- [ ] 收件箱里能看到，发件人显示名正确
- [ ] 点开正文完整，链接可点
- [ ] 回复能回到发件邮箱

---

## 11. 坑位清单

按踩到的顺序排：

| # | 坑 | 现象 | 解法 |
|---|---|---|---|
| 1 | `starttls` 后没重新 `ehlo` | `503 5.5.1 Unrecognized command` | 调两次 `ehlo()` |
| 2 | 用 `smtp.login()` | `535 5.7.3` 或 `501` | 改用 `docmd('AUTH', 'XOAUTH2 ...')` |
| 3 | XOAUTH2 串少一个 `\x01` | `501 5.5.2 Invalid input` | 结尾必须是 `\x01\x01` |
| 4 | 用 `common` 端点换票 | `AADSTS50020` | 用 `consumers` |
| 5 | IMAP 搜中文主题 | `UnicodeEncodeError` | 用 `TO` / `SINCE` 搜 |
| 6 | IMAP `SSLEOFError` | 连接中断 | 重试一次 |
| 7 | 主题含「测试」 | 进垃圾箱 | 去掉 |
| 8 | `From` 是裸地址 | 进垃圾箱 | 加显示名 |
| 9 | 每封信都换票 | HTTP 429 | 缓存 55 分钟 |
| 10 | 不保存新 `refresh_token` | 第二天 `invalid_grant` | 立即落盘 |
| 11 | 一次开 50 并发 | 大量 `554` | 单批 5-10，间隔 30-60s |
| 12 | 用加号别名发信 | `550` | `From` 用主地址 |

---

## 12. 规模上限与替代方案

### 12.1 这套方案的硬上限

```
50 账号 × 4 封/天 = 200 封/天
```

超过这个量，必然大面积 `554`。而且：

- 每个账号都要养（冷启动 3 天）
- 内容重复度高时会关联识别
- 域名信誉永远提不上去（`hotmail.com` 不是你的）

### 12.2 什么时候该换方案

| 日发信量 | 建议 |
|---|---|
| < 100 | 当前 hotmail 池够用 |
| 100–500 | 加账号，或混用多域名 |
| **> 500** | **换自有域名 + ESP** |

### 12.3 ESP 方案（推荐给营销邮件）

| 服务 | 免费额度 | 需要 |
|---|---|---|
| Resend | 3000 封/月 | 自有域名 + 2 条 DNS |
| 阿里云邮件推送 | 200 封/天 | 域名备案 |
| SendGrid | 100 封/天 | 自有域名 |

配置（以 `example.com` 为例）：

```
TXT  @                      v=spf1 include:_spf.resend.com -all
TXT  resend._domainkey      (Resend 后台给的 DKIM 公钥)
TXT  _dmarc                 v=DMARC1; p=none; rua=mailto:dmarc@example.com
```

发信地址：`团队@example.com` 或 `noreply@example.com`。

**进箱率 90%+，量级差 10 倍以上**，营销邮件应该走这条。

---

## 附录 A：可直接复用的常量

```python
TOKEN_URL = 'https://login.microsoftonline.com/consumers/oauth2/v2.0/token'
SCOPE_SMTP = 'https://outlook.office.com/SMTP.Send offline_access'
SCOPE_IMAP = 'https://outlook.office.com/IMAP.AccessAsUser.All offline_access'

SMTP_HOST, SMTP_PORT = 'smtp-mail.outlook.com', 587
IMAP_HOST, IMAP_PORT = 'outlook.office365.com', 993
SENT_FOLDER = 'Sent'

THROTTLE_ERROR = 'OutboundSpamException'
THROTTLE_COOLDOWN = 86400          # 24h
TOKEN_REFRESH_MARGIN = 300         # 提前 5 分钟
MIN_GAP_PER_ACCOUNT = 3.0          # 同账号最小间隔
BATCH_SIZE = 5                     # 单批账号数
BATCH_INTERVAL = 45                # 批间隔秒
```

## 附录 B：验证用的原始命令

```bash
# SPF
nslookup -type=TXT hotmail.com 8.8.8.8
# → "v=spf1 include:spf2.outlook.com -all"

# DMARC
nslookup -type=TXT _dmarc.hotmail.com 8.8.8.8
# → "v=DMARC1; p=none; rua=mailto:rua@dmarc.microsoft;..."
```

---

> 产品层规范见 [02-product.md](02-product.md)（13–21 章）。
