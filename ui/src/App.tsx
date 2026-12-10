import { useCallback, useEffect, useMemo, useState } from "react"
import {
  ChevronRight,
  CircleAlert,
  CircleCheck,
  Copy,
  Gauge,
  Inbox,
  Plus,
  Power,
  PowerOff,
  RefreshCw,
  Search,
  Send,
  ShieldCheck,
  TriangleAlert,
  Users,
  X,
} from "lucide-react"
import { toast } from "sonner"
import { AppSidebar, type PageKey } from "@/components/app-sidebar"
import { TitleBar } from "@/components/title-bar"
import { ImportDialog } from "@/components/senders/import-dialog"
import { SenderEditDialog } from "@/components/senders/sender-edit-dialog"
import { SenderSendDialog } from "@/components/senders/send-dialog"
import { SenderTable } from "@/components/senders/sender-table"
import { CampaignsPage } from "@/pages/campaigns-page"
import { CouponsPage } from "@/pages/coupons-page"
import { CustomersPage } from "@/pages/customers-page"
import { LogsPage } from "@/pages/logs-page"
import { OpsPage } from "@/pages/ops-page"
import { RecipientsPage } from "@/pages/recipients-page"
import { TemplatesPage } from "@/pages/templates-page"
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  SidebarInset,
  SidebarProvider,
  SidebarTrigger,
} from "@/components/ui/sidebar"
import { TooltipProvider } from "@/components/ui/tooltip"
import { api, type Health, type ImportResult, type Sender } from "@/lib/api"
import { cn } from "@/lib/utils"

type StateFilter = "all" | "available" | "throttled" | "dead"

function isAvailable(sender: Sender) {
  return (
    sender.enabled &&
    sender.has_token &&
    sender.state !== "dead" &&
    sender.state !== "blocked" &&
    sender.state !== "throttled" &&
    sender.cooldown_remaining <= 0 &&
    sender.sent_today < sender.day_quota
  )
}

function matchesFilter(sender: Sender, filter: StateFilter) {
  switch (filter) {
    case "available":
      return isAvailable(sender)
    case "throttled":
      return sender.state === "throttled" || sender.cooldown_remaining > 0
    case "dead":
      return sender.state === "dead" || sender.state === "blocked"
    default:
      return true
  }
}

function StatCard({
  label,
  value,
  hint,
  icon: Icon,
}: {
  label: string
  value: number
  hint: string
  icon: typeof Users
}) {
  return (
    <Card className="gap-2 py-4">
      <CardHeader className="px-4">
        <CardDescription className="flex items-center gap-2">
          <Icon className="size-3.5" />
          {label}
        </CardDescription>
      </CardHeader>
      <CardContent className="px-4">
        <div className="text-2xl font-semibold tabular-nums">{value}</div>
        <p className="mt-1 text-xs text-muted-foreground">{hint}</p>
      </CardContent>
    </Card>
  )
}

export default function App() {
  const [page, setPage] = useState<PageKey>("senders")
  const [senders, setSenders] = useState<Sender[]>([])
  const [health, setHealth] = useState<Health | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [query, setQuery] = useState("")
  const [filter, setFilter] = useState<StateFilter>("all")
  const [importOpen, setImportOpen] = useState(false)
  const [verifying, setVerifying] = useState<Set<number>>(new Set())
  const [editTarget, setEditTarget] = useState<Sender | null>(null)
  const [sendTarget, setSendTarget] = useState<Sender | null>(null)
  const [selectedSenders, setSelectedSenders] = useState<Set<number>>(new Set())
  const [quotaOpen, setQuotaOpen] = useState(false)
  const [bulkQuota, setBulkQuota] = useState("4")
  const [bulkBusy, setBulkBusy] = useState(false)

  const load = useCallback(async (silent = false) => {
    if (!silent) setLoading(true)
    try {
      const [nextHealth, nextSenders] = await Promise.all([
        api.health(),
        api.senders(),
      ])
      setHealth(nextHealth)
      setSenders(nextSenders)
      setError(null)
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    void load()
  }, [load])

  const stats = useMemo(() => {
    const available = senders.filter(isAvailable).length
    const sentToday = senders.reduce((sum, item) => sum + item.sent_today, 0)
    const quota = senders.reduce((sum, item) => sum + item.day_quota, 0)
    const attention = senders.filter(
      (item) =>
        item.state === "dead" ||
        item.state === "blocked" ||
        item.state === "throttled" ||
        item.cooldown_remaining > 0,
    ).length
    return { available, sentToday, quota, attention, remaining: Math.max(0, quota - sentToday) }
  }, [senders])

  const visible = useMemo(() => {
    const keyword = query.trim().toLowerCase()
    return senders.filter((sender) => {
      const hit =
        !keyword ||
        sender.email.toLowerCase().includes(keyword) ||
        sender.display_name.toLowerCase().includes(keyword)
      return hit && matchesFilter(sender, filter)
    })
  }, [senders, query, filter])

  const visibleIds = useMemo(() => visible.map((sender) => sender.id), [visible])
  const allVisibleSelected =
    visibleIds.length > 0 && visibleIds.every((id) => selectedSenders.has(id))
  const someVisibleSelected = visibleIds.some((id) => selectedSenders.has(id))
  const selectAllState: boolean | "indeterminate" = allVisibleSelected
    ? true
    : someVisibleSelected
      ? "indeterminate"
      : false

  function toggleSender(id: number) {
    setSelectedSenders((current) => {
      const next = new Set(current)
      if (next.has(id)) next.delete(id)
      else next.add(id)
      return next
    })
  }

  function toggleAllSenders(checked: boolean) {
    setSelectedSenders((current) => {
      const next = new Set(current)
      if (checked) visibleIds.forEach((id) => next.add(id))
      else visibleIds.forEach((id) => next.delete(id))
      return next
    })
  }

  async function runBulkSenders(
    action: string,
    dayQuota?: number,
  ) {
    if (selectedSenders.size === 0) return
    setBulkBusy(true)
    try {
      const result = await api.bulkSenders(
        [...selectedSenders],
        action,
        dayQuota,
      )
      toast.success(`批量操作完成：成功 ${result.succeeded}，失败 ${result.failed}`, {
        description:
          result.failed > 0
            ? result.results
                .filter((item) => !item.ok)
                .slice(0, 3)
                .map((item) => `#${item.id}: ${item.error}`)
                .join("；")
            : undefined,
      })
      setSelectedSenders(new Set())
      await load(true)
    } catch (err) {
      toast.error("批量操作失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setBulkBusy(false)
    }
  }

  async function copySelectedEmails() {
    const emails = senders
      .filter((sender) => selectedSenders.has(sender.id))
      .map((sender) => sender.email)
    if (emails.length === 0) return
    try {
      await navigator.clipboard.writeText(emails.join("\n"))
      toast.success(`已复制 ${emails.length} 个邮箱`)
    } catch {
      toast.error("复制失败")
    }
  }

  async function saveBulkQuota() {
    const quota = Number.parseInt(bulkQuota, 10)
    if (!Number.isFinite(quota) || quota < 0 || quota > 50) {
      toast.error("日配额必须是 0–50")
      return
    }
    await runBulkSenders("quota", quota)
    setQuotaOpen(false)
  }

  async function handleVerify(sender: Sender) {
    setVerifying((prev) => new Set(prev).add(sender.id))
    try {
      const result = await api.verifySender(sender.id)
      if (result.ok) {
        toast.success("换票成功", {
          description: `${result.email} · token 有效期 ${result.expires_in ?? 3599} 秒`,
        })
      } else {
        toast.error(`换票失败：${result.error ?? "未知错误"}`, {
          description: result.detail,
        })
      }
      await load(true)
    } catch (err) {
      toast.error("验证请求失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setVerifying((prev) => {
        const next = new Set(prev)
        next.delete(sender.id)
        return next
      })
    }
  }

  function handleImported(result: ImportResult) {
    toast.success("导入完成", {
      description: `新增 ${result.added}，跳过 ${result.skipped}，覆盖 ${result.updated}`,
    })
    void load(true)
  }

  async function handleScanBounces(sender: Sender) {
    const toastId = toast.loading(`正在扫描 ${sender.email} 的退信通知…`)
    try {
      const result = await api.scanBounces(sender.id)
      if (result.ok) {
        toast.success(
          `扫描完成：${result.scanned ?? 0} 封退信，标记 ${result.bounced ?? 0} 个地址`,
          { id: toastId },
        )
        await load(true)
      } else {
        toast.error("扫描失败", {
          id: toastId,
          description: result.detail ?? result.error,
        })
      }
    } catch (err) {
      toast.error("扫描失败", {
        id: toastId,
        description: err instanceof Error ? err.message : String(err),
      })
    }
  }

  const online = health?.ok === true

  return (
    <TooltipProvider>
      <div className="flex h-svh flex-col overflow-hidden">
        <TitleBar />
        <SidebarProvider className="min-h-0 flex-1">
        <AppSidebar
          activePage={page}
          onNavigate={setPage}
          senderCount={senders.length}
        />
        <SidebarInset className="min-h-0 min-w-0 overflow-hidden">
          {page === "recipients" ? (
            <RecipientsPage />
          ) : page === "ops" ? (
            <OpsPage />
          ) : page === "customers" ? (
            <CustomersPage />
          ) : page === "templates" ? (
            <TemplatesPage />
          ) : page === "coupons" ? (
            <CouponsPage />
          ) : page === "campaigns" ? (
            <CampaignsPage />
          ) : page === "logs" ? (
            <LogsPage />
          ) : (
            <>
          <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
            <SidebarTrigger className="-ml-1" />
            <div className="flex flex-1 items-center gap-1.5 text-sm">
              <span className="text-muted-foreground">账号池</span>
              <ChevronRight className="size-3.5 text-muted-foreground" />
              <span className="font-medium">发件账号</span>
            </div>
            <Badge
              variant="outline"
              className="mr-1 gap-1.5 font-normal text-muted-foreground"
            >
              <span
                className={cn(
                  "size-1.5 rounded-full",
                  online ? "bg-emerald-500" : "bg-destructive",
                )}
              />
              {online
                ? `本地服务 :${health?.port ?? 17321}`
                : "本地服务未连接"}
            </Badge>
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => void load()}
              disabled={loading}
              aria-label="刷新"
            >
              <RefreshCw className={loading ? "animate-spin" : ""} />
            </Button>
            <Button size="sm" onClick={() => setImportOpen(true)}>
              <Plus />
              导入账号
            </Button>
          </header>

          <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4 lg:p-6">
            {error ? (
              <Alert variant="destructive">
                <CircleAlert />
                <AlertTitle>无法读取本地服务</AlertTitle>
                <AlertDescription className="flex items-center justify-between gap-4">
                  <span className="break-all">{error}</span>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => void load()}
                  >
                    重试
                  </Button>
                </AlertDescription>
              </Alert>
            ) : null}

            <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
              <StatCard
                label="账号总数"
                value={senders.length}
                hint={`数据库共 ${health?.senders ?? senders.length} 个发件身份`}
                icon={Users}
              />
              <StatCard
                label="今日可用"
                value={stats.available}
                hint={`今日共可发 ${stats.quota} 封，剩余 ${stats.remaining} 封`}
                icon={CircleCheck}
              />
              <StatCard
                label="今日已发"
                value={stats.sentToday}
                hint="按本地时区在 0 点重置"
                icon={Send}
              />
              <StatCard
                label="需要处理"
                value={stats.attention}
                hint="冷却、失效或需重新授权"
                icon={TriangleAlert}
              />
            </div>

            {selectedSenders.size > 0 ? (
              <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-muted/40 px-3 py-2">
                <span className="text-sm">
                  已选 <span className="font-semibold tabular-nums">{selectedSenders.size}</span> 个账号
                </span>
                <div className="ml-auto flex flex-wrap items-center gap-1.5">
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={bulkBusy}
                    onClick={() => void runBulkSenders("verify")}
                  >
                    <ShieldCheck />
                    验证换票
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={bulkBusy}
                    onClick={() => void runBulkSenders("enable")}
                  >
                    <Power />
                    启用
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={bulkBusy}
                    onClick={() => void runBulkSenders("disable")}
                  >
                    <PowerOff />
                    停用
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={bulkBusy}
                    onClick={() => {
                      setBulkQuota("4")
                      setQuotaOpen(true)
                    }}
                  >
                    <Gauge />
                    设配额
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => void copySelectedEmails()}
                  >
                    <Copy />
                    复制邮箱
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => setSelectedSenders(new Set())}
                  >
                    <X />
                    清除
                  </Button>
                </div>
              </div>
            ) : null}

            <Card className="shrink-0">
              <CardHeader>
                <div className="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
                  <div className="space-y-1">
                    <CardTitle>账号列表</CardTitle>
                    <CardDescription>
                      导入、查看配额并单个探活。发信地址只能是账号本身，显示名可固定。
                    </CardDescription>
                  </div>
                  <div className="flex items-center gap-2">
                    <div className="relative">
                      <Search className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground" />
                      <Input
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder="搜索邮箱或显示名"
                        className="h-8 w-full pl-7 lg:w-56"
                      />
                    </div>
                    <Select
                      value={filter}
                      onValueChange={(value) =>
                        setFilter(value as StateFilter)
                      }
                    >
                      <SelectTrigger size="sm" className="w-32">
                        <SelectValue placeholder="全部状态" />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value="all">全部状态</SelectItem>
                        <SelectItem value="available">今日可用</SelectItem>
                        <SelectItem value="throttled">冷却中</SelectItem>
                        <SelectItem value="dead">失效/阻塞</SelectItem>
                      </SelectContent>
                    </Select>
                  </div>
                </div>
              </CardHeader>
              <CardContent>
                {senders.length === 0 && !loading ? (
                  <div className="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed py-16 text-center">
                    <div className="flex size-12 items-center justify-center rounded-full bg-muted">
                      <Inbox className="size-6 text-muted-foreground" />
                    </div>
                    <div className="space-y-1">
                      <p className="font-medium">还没有发件账号</p>
                      <p className="text-sm text-muted-foreground">
                        从
                        <code className="mx-1 rounded bg-muted px-1 py-0.5 text-xs">
                          run/outlook-mailboxes.txt
                        </code>
                        导入第一批账号。
                      </p>
                    </div>
                    <Button onClick={() => setImportOpen(true)}>
                      <Plus />
                      导入账号
                    </Button>
                  </div>
                ) : (
                  <>
                    <SenderTable
                      senders={visible}
                      loading={loading}
                      verifying={verifying}
                      onVerify={(sender) => void handleVerify(sender)}
                      onEdit={(sender) => setEditTarget(sender)}
                      onSend={(sender) => setSendTarget(sender)}
                      onScanBounces={(sender) => void handleScanBounces(sender)}
                      selected={selectedSenders}
                      onToggle={toggleSender}
                      onToggleAll={toggleAllSenders}
                      allSelected={selectAllState}
                    />
                    {visible.length === 0 ? (
                      <p className="py-6 text-center text-sm text-muted-foreground">
                        没有匹配的账号
                      </p>
                    ) : null}
                  </>
                )}
              </CardContent>
            </Card>

            <p className="text-xs text-muted-foreground">
              凭据保存在本机：
              <code className="mx-1 rounded bg-muted px-1 py-0.5">
                {health?.db_path ?? "…"}
              </code>
              。refresh_token 等同邮箱控制权，不要分享或提交到 Git。
            </p>
          </div>
            </>
          )}
        </SidebarInset>

        <ImportDialog
          open={importOpen}
          onOpenChange={setImportOpen}
          defaultPath={health?.credentials_path ?? ""}
          onImported={handleImported}
        />

        <SenderEditDialog
          sender={editTarget}
          open={editTarget !== null}
          onOpenChange={(open) => {
            if (!open) setEditTarget(null)
          }}
          onSaved={() => void load(true)}
        />

        <SenderSendDialog
          sender={sendTarget}
          open={sendTarget !== null}
          onOpenChange={(open) => {
            if (!open) setSendTarget(null)
          }}
          onSent={() => void load(true)}
        />

        <Dialog open={quotaOpen} onOpenChange={setQuotaOpen}>
          <DialogContent className="sm:max-w-sm">
            <DialogHeader>
              <DialogTitle>批量设置日配额</DialogTitle>
              <DialogDescription>
                将 {selectedSenders.size} 个账号的每日配额统一设为下面的值（0–50）。
              </DialogDescription>
            </DialogHeader>
            <div className="grid gap-2">
              <Label htmlFor="bulk-quota">每日配额</Label>
              <Input
                id="bulk-quota"
                type="number"
                min={0}
                max={50}
                value={bulkQuota}
                onChange={(event) => setBulkQuota(event.target.value)}
              />
            </div>
            <DialogFooter>
              <Button variant="outline" onClick={() => setQuotaOpen(false)}>
                取消
              </Button>
              <Button onClick={() => void saveBulkQuota()} disabled={bulkBusy}>
                保存
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </SidebarProvider>
      </div>
    </TooltipProvider>
  )
}
