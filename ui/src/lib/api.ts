const DEFAULT_PROD_BASE = "http://127.0.0.1:17321/api/mailer"

const BASE =
  (import.meta.env.VITE_API_BASE as string | undefined)?.replace(/\/$/, "") ??
  (import.meta.env.DEV ? "/api/mailer" : DEFAULT_PROD_BASE)

export type SenderState =
  | "cold"
  | "warming"
  | "ready"
  | "throttled"
  | "dead"
  | "blocked"

export interface Sender {
  id: number
  email: string
  display_name: string
  state: SenderState | string
  day_quota: number
  sent_today: number
  total_sent: number
  has_token: boolean
  last_error: string
  last_sent_at: number
  last_throttled_at: number
  cooldown_remaining: number
  enabled: boolean
}

export interface Health {
  ok: boolean
  version: string
  senders: number
  credentials_path: string
  db_path: string
  port: number
}

export interface ImportIssue {
  line: number
  reason: string
}

export interface ImportResult {
  path: string
  total: number
  added: number
  updated: number
  skipped: number
  invalid: number
  issues: ImportIssue[]
}

export interface VerifyResult {
  ok: boolean
  email?: string
  expires_in?: number
  scope?: string
  error?: string
  detail?: string
}

export interface SenderPatch {
  display_name?: string
  day_quota?: number
  enabled?: boolean
}

export interface TestSendInput {
  to: string
  subject: string
  text: string
  html?: string
  display_name?: string
}

export interface TestSendResult {
  ok: boolean
  message_id?: string
  warnings?: string[]
  sent_today?: number
  day_quota?: number
  error?: string
  detail?: string
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`${BASE}${path}`, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers ?? {}),
    },
  })

  if (!response.ok) {
    let detail = `HTTP ${response.status}`
    try {
      const body = (await response.json()) as { error?: string; detail?: string }
      detail = body.detail ?? body.error ?? detail
    } catch {
      // 保持默认错误
    }
    throw new Error(detail)
  }

  return (await response.json()) as T
}

export const api = {
  health: () => request<Health>("/health"),
  senders: () => request<Sender[]>("/senders"),
  importSenders: (path: string, replace: boolean) =>
    request<ImportResult>("/senders/import", {
      method: "POST",
      body: JSON.stringify({ path, replace }),
    }),
  verifySender: (id: number) =>
    request<VerifyResult>(`/senders/${id}/verify`, { method: "POST" }),
  patchSender: (id: number, patch: SenderPatch) =>
    request<Sender>(`/senders/${id}`, {
      method: "PATCH",
      body: JSON.stringify(patch),
    }),
  testSend: (id: number, input: TestSendInput) =>
    request<TestSendResult>(`/senders/${id}/test-send`, {
      method: "POST",
      body: JSON.stringify(input),
    }),
}
