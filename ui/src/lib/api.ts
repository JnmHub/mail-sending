const DEFAULT_PROD_BASE = "http://127.0.0.1:17321/api/mailer"

const BASE =
  (import.meta.env.VITE_API_BASE as string | undefined)?.replace(/\/$/, "") ??
  (import.meta.env.DEV ? "/api/mailer" : DEFAULT_PROD_BASE)

export const API_BASE = BASE
export const apiUrl = (path: string) => `${BASE}${path}`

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

export interface SchedulerSettings {
  concurrency: number
  max: number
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

export interface Recipient {
  id: number
  email: string
  name: string
  tags: string
  state: string
  last_sent_at: number
  send_count: number
  last_error: string
  created_at: number
}

export interface RecipientList {
  items: Recipient[]
  total: number
  page: number
  page_size: number
  group_id: number
  counts: { state: string; count: number }[]
}

export interface Group {
  id: number
  name: string
  count: number
  created_at: number
}

export interface ImportResultBase {
  total: number
  added: number
  skipped?: number
  group_added?: number
  group_skipped?: number
  invalid: number
  source?: string
  issues: ImportIssue[]
}

export interface Template {
  id: number
  name: string
  display_name: string
  format: "text" | "html" | string
  subject: string
  body: string
  variables: string
  copied_from: number
  created_at: number
  updated_at: number
}

export interface TemplateInput {
  name: string
  display_name: string
  format: "text" | "html"
  subject: string
  body: string
}

export interface TemplatePreview {
  subject: string
  body: string
  text: string
  format: string
  display_name: string
  recipient: { email: string; name: string }
}

export interface CampaignAttachment {
  id: number
  filename: string
  mime: string
  size: number
  inline: boolean
  cid: string
}

export interface UploadedAttachment {
  path: string
  filename: string
  mime: string
  size: number
  inline: boolean
  cid: string
}

export interface Campaign {
  id: number
  name: string
  template_id: number
  sender_ids: number[]
  group_id: number
  coupon_enabled: boolean
  ignore_dedupe: boolean
  attachments: CampaignAttachment[]
  per_sender_cap: number
  gap_seconds: number
  batch_size: number
  batch_interval: number
  status: string
  total: number
  sent: number
  failed: number
  created_at: number
  started_at: number
  finished_at: number
}

export interface SenderCapacity {
  email: string
  quota: number
  used: number
  left: number
}

export interface Estimate {
  capacity_today: number
  days_needed: number
  per_sender: SenderCapacity[]
  warnings: string[]
}

export interface CampaignStats {
  id: number
  name: string
  status: string
  total: number
  sent: number
  failed: number
  queued: number
  sending: number
  aborted: number
  remaining: number
  started_at: number
  finished_at: number
}

export interface Job {
  id: number
  campaign_id: number
  recipient_id: number
  sender_id: number
  sender_email: string
  to_email: string
  subject: string
  status: string
  attempts: number
  message_id: string
  error: string
  scheduled_at: number
  sent_at: number
  imap_verified: boolean
  coupon_rule_id: number
  coupon_type: string
  coupon_value: number
  coupon_validity_days: number
  coupon_group_id: number | null
  coupon_expires_in_days: number
  coupon_code: string
  coupon_status: string
  coupon_error: string
  coupon_expires_at: number
  coupon_attempts: number
  external_user_id: number
}

export interface JobDetail extends Job {
  body: string
}

export interface CheckSentResult {
  ok: boolean
  checked?: number
  verified?: number
  missing?: number
  errors?: { job_id: number; to?: string; error: string }[]
  error?: string
  detail?: string
}

export interface BounceScanResult {
  ok: boolean
  scanned?: number
  bounced?: number
  recipients?: string[]
  error?: string
  detail?: string
}

export interface CampaignInput {
  name: string
  template_id: number
  sender_ids: number[]
  group_id: number
  coupon_enabled?: boolean
  ignore_dedupe?: boolean
  attachments?: string[]
  inline_images?: { path: string; cid: string }[]
  per_sender_cap: number
  gap_seconds: number
  batch_size: number
  batch_interval: number
}

export interface BulkResult {
  ok: boolean
  succeeded: number
  failed: number
  results: { id: number; ok: boolean; error?: string; data?: unknown }[]
}

export interface Sub2ApiSettings {
  base_url: string
  key_set: boolean
  configured: boolean
  last_sync_at: number
  customers: number
}

export interface ExternalCustomer {
  id: number
  source: string
  external_id: number
  email: string
  username: string
  role: string
  status: string
  balance: number
  frozen_balance: number
  total_recharged: number
  current_concurrency: number
  last_active_at: number
  last_used_at: number
  created_at: number
  updated_at: number
  notes: string
  synced_at: number
  score: number
  segment: string
}

export interface CustomerFilters {
  q?: string
  status?: string
  role?: string
  last_active_before?: number
  last_used_before?: number
  created_from?: number
  created_to?: number
  min_score?: number
  max_score?: number
  sort_by?: string
  sort_order?: "asc" | "desc"
}

export interface CustomerList {
  items: ExternalCustomer[]
  total: number
  page: number
  page_size: number
  sort_by?: string
  sort_order?: "asc" | "desc"
}

export interface Sub2ApiImportResult {
  total: number
  added: number
  skipped: number
  group_added: number
  group_skipped: number
}

export interface OpsTotals {
  user_charge: number
  upstream_cost: number
  profit: number
  margin: number
  unknown_accounts: number
  unknown_user_charge: number
  known_rows: number
  partial_cost: number
  partial_rows: number
}

export interface OpsRow {
  account_id: number
  account_name: string
  platform: string
  wallet_key: string
  wallet_label: string
  date: string
  user_charge: number
  upstream_cost: number | null
  profit: number | null
  margin: number | null
  cost_source: string
  multiplier: number
  balance: number | null
  currency: string
  balance_status: string
  manual_note: string
}

export interface OpsAccountView {
  account_id: number
  name: string
  platform: string
  wallet_key: string
  multiplier: number
  balance: number | null
  currency: string
  balance_status: string
}

export interface OpsWalletView {
  wallet_key: string
  label: string
  site_url: string
  accounts: number
}

export interface OpsReport {
  from: string
  to: string
  totals: OpsTotals
  previous: OpsTotals | null
  rows: OpsRow[]
  accounts: OpsAccountView[]
  wallets: OpsWalletView[]
}

export interface OpsSettings {
  sample_interval_minutes: number
  force_probe_minutes: number
  last_sample_at: number
  last_attempt_at: number
  last_error: string
  last_report: unknown
  accounts: number
  wallets: number
  configured: boolean
}

export interface OpsSampleReport {
  accounts: number
  wallets: number
  balances: number
  unknown_balances: number
  user_charges: number
  warnings: string[]
}

export interface CouponRule {
  id: number
  name: string
  enabled: boolean
  priority: number
  min_score: number
  max_score: number
  min_balance: number
  max_balance: number
  min_recharged: number
  max_recharged: number
  active_days_min: number
  active_days_max: number
  created_days_min: number
  created_days_max: number
  require_active: boolean
  coupon_type: string
  value: number
  validity_days: number
  group_id: number | null
  expires_in_days: number
  message: string
  created_at: number
  updated_at: number
}

export type CouponRuleInput = Omit<CouponRule, "id" | "created_at" | "updated_at">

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
  importSenders: (input: { path?: string; text?: string; replace: boolean }) =>
    request<ImportResult>("/senders/import", {
      method: "POST",
      body: JSON.stringify(input),
    }),
  verifySender: (id: number) =>
    request<VerifyResult>(`/senders/${id}/verify`, { method: "POST" }),
  patchSender: (id: number, patch: SenderPatch) =>
    request<Sender>(`/senders/${id}`, {
      method: "PATCH",
      body: JSON.stringify(patch),
    }),
  bulkSenders: (ids: number[], action: string, day_quota?: number) =>
    request<BulkResult>("/senders/bulk", {
      method: "POST",
      body: JSON.stringify({ ids, action, day_quota }),
    }),
  bulkRecipients: (ids: number[], action: string, group_id?: number) =>
    request<BulkResult>("/recipients/bulk", {
      method: "POST",
      body: JSON.stringify({ ids, action, group_id }),
    }),
  bulkTemplates: (ids: number[], action: string) =>
    request<BulkResult>("/templates/bulk", {
      method: "POST",
      body: JSON.stringify({ ids, action }),
    }),
  bulkCampaigns: (ids: number[], action: string) =>
    request<BulkResult>("/campaigns/bulk", {
      method: "POST",
      body: JSON.stringify({ ids, action }),
    }),
  testSend: (id: number, input: TestSendInput) =>
    request<TestSendResult>(`/senders/${id}/test-send`, {
      method: "POST",
      body: JSON.stringify(input),
    }),
  groups: () => request<Group[]>("/groups"),
  createGroup: (name: string) =>
    request<Group>("/groups", {
      method: "POST",
      body: JSON.stringify({ name }),
    }),
  renameGroup: (id: number, name: string) =>
    request<Group>(`/groups/${id}`, {
      method: "PATCH",
      body: JSON.stringify({ name }),
    }),
  deleteGroup: (id: number) =>
    request<{ ok: boolean }>(`/groups/${id}`, { method: "DELETE" }),
  duplicateGroup: (id: number) =>
    request<Group>(`/groups/${id}/duplicate`, { method: "POST" }),
  recipients: (params: {
    group_id?: number
    state?: string
    q?: string
    page?: number
    page_size?: number
  }) => {
    const search = new URLSearchParams()
    if (params.group_id) search.set("group_id", String(params.group_id))
    if (params.state) search.set("state", params.state)
    if (params.q) search.set("q", params.q)
    if (params.page) search.set("page", String(params.page))
    if (params.page_size) search.set("page_size", String(params.page_size))
    const suffix = search.toString()
    return request<RecipientList>(`/recipients${suffix ? `?${suffix}` : ""}`)
  },
  importRecipients: (input: {
    text?: string
    path?: string
    tags?: string
    group_id?: number
  }) =>
    request<ImportResultBase>("/recipients/import", {
      method: "POST",
      body: JSON.stringify(input),
    }),
  deleteRecipient: (id: number) =>
    request<{ ok: boolean }>(`/recipients/${id}`, { method: "DELETE" }),
  unsubscribe: (text: string) =>
    request<{ total: number; added: number; invalid: number }>(
      "/recipients/import-to-unsubscribe",
      { method: "POST", body: JSON.stringify({ text }) },
    ),
  templates: () => request<Template[]>("/templates"),
  createTemplate: (input: TemplateInput) =>
    request<Template>("/templates", {
      method: "POST",
      body: JSON.stringify(input),
    }),
  updateTemplate: (id: number, input: TemplateInput) =>
    request<Template>(`/templates/${id}`, {
      method: "PATCH",
      body: JSON.stringify(input),
    }),
  duplicateTemplate: (id: number) =>
    request<Template>(`/templates/${id}/duplicate`, { method: "POST" }),
  deleteTemplate: (id: number) =>
    request<{ ok: boolean }>(`/templates/${id}`, { method: "DELETE" }),
  previewTemplate: (id: number, recipientId?: number) =>
    request<TemplatePreview>(`/templates/${id}/preview`, {
      method: "POST",
      body: JSON.stringify({ recipient_id: recipientId }),
    }),
  campaigns: () => request<Campaign[]>("/campaigns"),
  createCampaign: (input: CampaignInput) =>
    request<{ campaign: Campaign; estimate: Estimate }>("/campaigns", {
      method: "POST",
      body: JSON.stringify(input),
    }),
  estimateCampaign: (
    senderIds: number[],
    perSenderCap: number,
    groupId?: number,
    ignoreDedupe = false,
  ) =>
    request<{ estimate: Estimate; recipient_count: number }>("/campaigns/estimate", {
      method: "POST",
      body: JSON.stringify({
        sender_ids: senderIds,
        per_sender_cap: perSenderCap,
        group_id: groupId,
        ignore_dedupe: ignoreDedupe,
      }),
    }),
  startCampaign: (id: number) =>
    request<Campaign>(`/campaigns/${id}/start`, { method: "POST" }),
  pauseCampaign: (id: number) =>
    request<{ ok: boolean }>(`/campaigns/${id}/pause`, { method: "POST" }),
  resumeCampaign: (id: number) =>
    request<{ ok: boolean }>(`/campaigns/${id}/resume`, { method: "POST" }),
  abortCampaign: (id: number) =>
    request<{ ok: boolean; aborted: number }>(`/campaigns/${id}/abort`, {
      method: "POST",
    }),
  campaignJobs: (
    id: number,
    limit = 200,
    status?: string,
    offset = 0,
  ) => {
    const search = new URLSearchParams()
    search.set("limit", String(limit))
    if (status && status !== "all") search.set("status", status)
    if (offset > 0) search.set("offset", String(offset))
    return request<Job[]>(`/campaigns/${id}/jobs?${search.toString()}`)
  },
  campaignJob: (campaignId: number, jobId: number) =>
    request<JobDetail>(`/campaigns/${campaignId}/jobs/${jobId}`),
  patchCampaignJob: (
    campaignId: number,
    jobId: number,
    patch: { subject?: string; body?: string },
  ) =>
    request<JobDetail>(`/campaigns/${campaignId}/jobs/${jobId}`, {
      method: "PATCH",
      body: JSON.stringify(patch),
    }),
  couponRules: () => request<CouponRule[]>("/coupons/rules"),
  createCouponRule: (input: CouponRuleInput) =>
    request<CouponRule>("/coupons/rules", {
      method: "POST",
      body: JSON.stringify(input),
    }),
  updateCouponRule: (id: number, input: CouponRuleInput) =>
    request<CouponRule>(`/coupons/rules/${id}`, {
      method: "PATCH",
      body: JSON.stringify(input),
    }),
  deleteCouponRule: (id: number) =>
    request<{ ok: boolean }>(`/coupons/rules/${id}`, { method: "DELETE" }),
  campaignStats: (id: number) =>
    request<CampaignStats>(`/campaigns/${id}/stats`),
  schedulerSettings: () =>
    request<SchedulerSettings>("/settings/scheduler"),
  saveSchedulerSettings: (concurrency: number) =>
    request<{ ok: boolean; concurrency: number; max: number }>(
      "/settings/scheduler",
      { method: "PUT", body: JSON.stringify({ concurrency }) },
    ),
  uploadAttachment: (filename: string, data: string, inline = false) =>
    request<UploadedAttachment>("/attachments/upload", {
      method: "POST",
      body: JSON.stringify({ filename, data, inline }),
    }),
  opsSettings: () => request<OpsSettings>("/ops/settings"),
  saveOpsSettings: (input: {
    sample_interval_minutes?: number
    force_probe_minutes?: number
  }) =>
    request<{
      ok: boolean
      sample_interval_minutes: number
      force_probe_minutes: number
    }>("/ops/settings", {
      method: "PUT",
      body: JSON.stringify(input),
    }),
  sampleOps: () =>
    request<OpsSampleReport>("/ops/sample", { method: "POST" }),
  opsReport: (params: {
    from: string
    to: string
    platform?: string
    account_id?: number
    include_unknown?: boolean
  }) => {
    const search = new URLSearchParams()
    search.set("from", params.from)
    search.set("to", params.to)
    if (params.platform) search.set("platform", params.platform)
    if (params.account_id) search.set("account_id", String(params.account_id))
    if (params.include_unknown) search.set("include_unknown", "true")
    return request<OpsReport>(`/ops/report?${search.toString()}`)
  },
  setOpsManualCost: (input: {
    account_id: number
    date: string
    cost: number
    note?: string
  }) =>
    request<{ ok: boolean }>("/ops/manual-cost", {
      method: "PUT",
      body: JSON.stringify(input),
    }),
  deleteOpsManualCost: (account_id: number, date: string) =>
    request<{ ok: boolean }>(
      `/ops/manual-cost?account_id=${account_id}&date=${date}`,
      { method: "DELETE" },
    ),
  mergeOpsWallets: (target_wallet_key: string, source_wallet_key: string) =>
    request<{ ok: boolean }>("/ops/wallets/merge", {
      method: "POST",
      body: JSON.stringify({ target_wallet_key, source_wallet_key }),
    }),
  splitOpsWallet: (account_id: number) =>
    request<{ ok: boolean; wallet_key: string }>("/ops/wallets/split", {
      method: "POST",
      body: JSON.stringify({ account_id }),
    }),
  checkCampaignSent: (id: number) =>
    request<CheckSentResult>(`/campaigns/${id}/check-sent`, { method: "POST" }),
  scanBounces: (id: number) =>
    request<BounceScanResult>(`/senders/${id}/scan-bounces`, { method: "POST" }),
  sub2apiSettings: () =>
    request<Sub2ApiSettings>("/integrations/sub2api"),
  saveSub2apiSettings: (input: { base_url: string; api_key?: string }) =>
    request<{ ok: boolean }>("/integrations/sub2api", {
      method: "PUT",
      body: JSON.stringify(input),
    }),
  testSub2api: () =>
    request<{ ok: boolean; total?: number; error?: string; detail?: string }>(
      "/integrations/sub2api/test",
      { method: "POST" },
    ),
  syncSub2api: () =>
    request<{
      ok: boolean
      fetched?: number
      truncated?: boolean
      synced_at?: number
      error?: string
      detail?: string
    }>("/integrations/sub2api/sync", { method: "POST" }),
  sub2apiCustomers: (params: CustomerFilters & { page?: number; page_size?: number }) => {
    const search = new URLSearchParams()
    Object.entries(params).forEach(([key, value]) => {
      if (value === undefined || value === null || value === "") return
      if (typeof value === "number" && value === 0) return
      search.set(key, String(value))
    })
    const suffix = search.toString()
    return request<CustomerList>(
      `/integrations/sub2api/customers${suffix ? `?${suffix}` : ""}`,
    )
  },
  importSub2apiCustomers: (input: {
    ids?: number[]
    all?: boolean
    group_id: number
    filters?: CustomerFilters
  }) =>
    request<Sub2ApiImportResult>("/integrations/sub2api/import", {
      method: "POST",
      body: JSON.stringify(input),
    }),
}
