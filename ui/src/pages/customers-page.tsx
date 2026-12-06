import { useCallback, useEffect, useMemo, useState } from "react"
import {
  ArrowDown,
  ArrowUp,
  ArrowUpDown,
  ChevronLeft,
  ChevronRight,
  CircleAlert,
  Download,
  LoaderCircle,
  PlugZap,
  RefreshCw,
  Search,
  SlidersHorizontal,
  UserRoundSearch,
  Users,
} from "lucide-react"
import { toast } from "sonner"
import {
  api,
  type CustomerFilters,
  type CustomerList,
  type ExternalCustomer,
  type Group,
  type Sub2ApiSettings,
} from "@/lib/api"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Checkbox } from "@/components/ui/checkbox"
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
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"

const PAGE_SIZE = 50

const SEGMENT_CLASS: Record<string, string> = {
  高活跃: "border-emerald-200 bg-emerald-50 text-emerald-700",
  活跃: "border-sky-200 bg-sky-50 text-sky-700",
  一般: "border-amber-200 bg-amber-50 text-amber-700",
  沉睡: "border-orange-200 bg-orange-50 text-orange-700",
  流失: "border-rose-200 bg-rose-50 text-rose-700",
  已停用: "border-border bg-muted text-muted-foreground",
}

function formatTime(seconds: number) {
  if (!seconds || seconds <= 0) return "从未"
  return new Date(seconds * 1000).toLocaleString("zh-CN", { hour12: false })
}

function dayStart(value: string) {
  if (!value) return 0
  const time = new Date(`${value}T00:00:00`).getTime()
  return Number.isFinite(time) ? Math.floor(time / 1000) : 0
}

function dayEnd(value: string) {
  if (!value) return 0
  const time = new Date(`${value}T23:59:59`).getTime()
  return Number.isFinite(time) ? Math.floor(time / 1000) : 0
}

export function CustomersPage() {
  const [settings, setSettings] = useState<Sub2ApiSettings | null>(null)
  const [baseUrl, setBaseUrl] = useState("")
  const [apiKey, setApiKey] = useState("")
  const [saving, setSaving] = useState(false)
  const [testing, setTesting] = useState(false)
  const [syncing, setSyncing] = useState(false)
  const [panel, setPanel] = useState<"filters" | "settings" | null>(null)

  const [data, setData] = useState<CustomerList | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)

  const [query, setQuery] = useState("")
  const [status, setStatus] = useState("active")
  const [minScore, setMinScore] = useState("")
  const [inactiveDays, setInactiveDays] = useState("")
  const [unusedDays, setUnusedDays] = useState("")
  const [createdFrom, setCreatedFrom] = useState("")
  const [createdTo, setCreatedTo] = useState("")
  const [sortBy, setSortBy] = useState("score")
  const [sortOrder, setSortOrder] = useState<"asc" | "desc">("desc")
  const [page, setPage] = useState(1)
  const [reloadKey, setReloadKey] = useState(0)

  const [groups, setGroups] = useState<Group[]>([])
  const [targetGroup, setTargetGroup] = useState(0)
  const [selected, setSelected] = useState<Set<number>>(new Set())
  const [importing, setImporting] = useState(false)

  const loadSettings = useCallback(async () => {
    try {
      const next = await api.sub2apiSettings()
      setSettings(next)
      setBaseUrl((current) => current || next.base_url)
    } catch {
      // 忽略设置读取失败，列表仍可用
    }
  }, [])

  const loadGroups = useCallback(async () => {
    try {
      const next = await api.groups()
      setGroups(next)
      setTargetGroup((current) => current || next[0]?.id || 0)
    } catch {
      // 保留旧分组
    }
  }, [])

  useEffect(() => {
    void loadSettings()
    void loadGroups()
  }, [loadSettings, loadGroups])

  const filters = useMemo<CustomerFilters>(() => {
    const now = Date.now() / 1000
    const activeDays = Number.parseFloat(inactiveDays)
    const usedDays = Number.parseFloat(unusedDays)
    const min = Number.parseInt(minScore, 10)
    return {
      q: query.trim() || undefined,
      status: status === "all" ? undefined : status,
      min_score: Number.isFinite(min) ? min : undefined,
      sort_by: sortBy,
      sort_order: sortOrder,
      last_active_before:
        Number.isFinite(activeDays) && activeDays > 0
          ? now - activeDays * 86_400
          : undefined,
      last_used_before:
        Number.isFinite(usedDays) && usedDays > 0
          ? now - usedDays * 86_400
          : undefined,
      created_from: dayStart(createdFrom) || undefined,
      created_to: dayEnd(createdTo) || undefined,
    }
  }, [
    query,
    status,
    minScore,
    inactiveDays,
    unusedDays,
    createdFrom,
    createdTo,
    sortBy,
    sortOrder,
  ])

  const load = useCallback(async () => {
    setLoading(true)
    try {
      const next = await api.sub2apiCustomers({
        ...filters,
        page,
        page_size: PAGE_SIZE,
      })
      setData(next)
      setError(null)
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setLoading(false)
    }
  }, [filters, page, reloadKey])

  useEffect(() => {
    void load()
  }, [load])

  function applyFilters() {
    setPage(1)
    setReloadKey((key) => key + 1)
    setPanel(null)
  }

  function resetFilters() {
    setQuery("")
    setStatus("active")
    setMinScore("")
    setInactiveDays("")
    setUnusedDays("")
    setCreatedFrom("")
    setCreatedTo("")
    setPage(1)
    setReloadKey((key) => key + 1)
  }

  function toggleSort(field: string) {
    setPage(1)
    if (sortBy === field) {
      setSortOrder((current) => (current === "asc" ? "desc" : "asc"))
    } else {
      setSortBy(field)
      setSortOrder(field === "email" || field === "status" ? "asc" : "desc")
    }
    setReloadKey((key) => key + 1)
  }

  function sortableHead(
    field: string,
    label: string,
    align?: "right",
  ) {
    const active = sortBy === field
    const Icon = !active ? ArrowUpDown : sortOrder === "asc" ? ArrowUp : ArrowDown
    return (
      <TableHead className={align === "right" ? "text-right" : undefined}>
        <Button
          variant="ghost"
          size="sm"
          className={`-ml-2 h-7 gap-1 px-1.5 text-xs ${
            align === "right" ? "ml-auto -mr-2" : ""
          } ${active ? "text-foreground" : "text-muted-foreground"}`}
          onClick={() => toggleSort(field)}
        >
          {label}
          <Icon className="size-3" />
        </Button>
      </TableHead>
    )
  }

  async function saveSettings() {
    if (!baseUrl.trim()) {
      toast.error("请填写 sub2api Base URL")
      return
    }
    setSaving(true)
    try {
      await api.saveSub2apiSettings({
        base_url: baseUrl.trim(),
        api_key: apiKey.trim() || undefined,
      })
      setApiKey("")
      toast.success("连接配置已保存")
      await loadSettings()
    } catch (err) {
      toast.error("保存失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setSaving(false)
    }
  }

  async function testConnection() {
    setTesting(true)
    try {
      const result = await api.testSub2api()
      if (result.ok) {
        toast.success("连接成功", {
          description: `sub2api 共有 ${result.total ?? 0} 个用户`,
        })
      } else {
        toast.error("连接失败", {
          description: result.detail ?? result.error,
        })
      }
    } catch (err) {
      toast.error("连接失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setTesting(false)
    }
  }

  async function syncNow() {
    setSyncing(true)
    try {
      const result = await api.syncSub2api()
      if (result.ok) {
        toast.success("同步完成", {
          description: `拉取 ${result.fetched ?? 0} 个用户${
            result.truncated ? "（已达分页上限，仅同步部分）" : ""
          }`,
        })
        await loadSettings()
        setPage(1)
        setReloadKey((key) => key + 1)
      } else {
        toast.error("同步失败", {
          description: result.detail ?? result.error,
        })
      }
    } catch (err) {
      toast.error("同步失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setSyncing(false)
    }
  }

  const items = data?.items ?? []
  const totalPages = data ? Math.max(1, Math.ceil(data.total / PAGE_SIZE)) : 1
  const allSelected =
    items.length > 0 && items.every((item) => selected.has(item.id))
  const someSelected = items.some((item) => selected.has(item.id))
  const selectAllState: boolean | "indeterminate" = allSelected
    ? true
    : someSelected
      ? "indeterminate"
      : false

  function toggleOne(id: number) {
    setSelected((current) => {
      const next = new Set(current)
      if (next.has(id)) next.delete(id)
      else next.add(id)
      return next
    })
  }

  function toggleAll(checked: boolean) {
    setSelected((current) => {
      const next = new Set(current)
      if (checked) items.forEach((item) => next.add(item.id))
      else items.forEach((item) => next.delete(item.id))
      return next
    })
  }

  async function importCustomers(mode: "selected" | "all") {
    if (!targetGroup) {
      toast.error("请选择要导入的目标分组")
      return
    }
    if (mode === "selected" && selected.size === 0) {
      toast.error("请先勾选客户")
      return
    }
    setImporting(true)
    try {
      const result = await api.importSub2apiCustomers({
        group_id: targetGroup,
        ids: mode === "selected" ? [...selected] : undefined,
        all: mode === "all",
        filters: mode === "all" ? filters : undefined,
      })
      toast.success("已导入到收件人", {
        description: `新增 ${result.added}，已存在 ${result.skipped}，分组新增 ${result.group_added}`,
      })
      setSelected(new Set())
      await loadGroups()
    } catch (err) {
      toast.error("导入失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setImporting(false)
    }
  }

  return (
    <>
      <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
        <div className="flex flex-1 items-center gap-1.5 text-sm">
          <span className="text-muted-foreground">账号池</span>
          <ChevronRight className="size-3.5 text-muted-foreground" />
          <span className="font-medium">外部客户</span>
        </div>
        <Badge
          variant="outline"
          className="gap-1.5 font-normal text-muted-foreground"
        >
          <span
            className={
              settings?.configured
                ? "size-1.5 rounded-full bg-emerald-500"
                : "size-1.5 rounded-full bg-muted-foreground/40"
            }
          />
          {settings?.configured ? "sub2api 已配置" : "sub2api 未配置"}
        </Badge>
        <Button
          size="sm"
          variant="outline"
          onClick={() => setPanel("filters")}
        >
          <SlidersHorizontal />
          筛选/评分
        </Button>
        <Button
          size="sm"
          variant="outline"
          onClick={() => setPanel("settings")}
        >
          <PlugZap />
          连接设置
        </Button>
        <Button
          size="sm"
          variant="outline"
          disabled={syncing || !settings?.configured}
          onClick={() => void syncNow()}
        >
          {syncing ? <LoaderCircle className="animate-spin" /> : <RefreshCw />}
          同步客户
        </Button>
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-3 p-4 lg:p-6">
        {error ? (
          <Alert variant="destructive">
            <CircleAlert />
            <AlertTitle>无法读取外部客户</AlertTitle>
            <AlertDescription className="break-all">{error}</AlertDescription>
          </Alert>
        ) : null}

        <Sheet
          open={panel !== null}
          onOpenChange={(open) => {
            if (!open) setPanel(null)
          }}
        >
          <SheetContent
            side="right"
            className="w-full gap-0 data-[side=right]:w-full data-[side=right]:sm:max-w-lg"
          >
            <SheetHeader>
              <SheetTitle>
                {panel === "settings" ? "连接 sub2api" : "筛选与评分"}
              </SheetTitle>
              <SheetDescription>
                {panel === "settings"
                  ? "管理员 API Key 拉取用户，本地缓存后用于筛选和导入。"
                  : "评分满分 100；条件可组合，0 表示不限制。"}
              </SheetDescription>
            </SheetHeader>
            <div className="flex-1 overflow-y-auto px-4 pb-4">
        {panel === "settings" ? (
        <Card className="border-0 shadow-none">
          <CardContent className="space-y-4 px-0">
            <div className="grid gap-3">
              <div className="grid gap-2">
                <Label htmlFor="sub2api-base">Base URL</Label>
                <Input
                  id="sub2api-base"
                  value={baseUrl}
                  onChange={(event) => setBaseUrl(event.target.value)}
                  placeholder="https://your-sub2api.example.com"
                />
              </div>
              <div className="grid gap-2">
                <Label htmlFor="sub2api-key">管理员 API Key</Label>
                <Input
                  id="sub2api-key"
                  type="password"
                  value={apiKey}
                  onChange={(event) => setApiKey(event.target.value)}
                  placeholder={
                    settings?.key_set ? "已保存，留空则不修改" : "填写管理员 API Key"
                  }
                />
              </div>
              <div className="flex items-end gap-2">
                <Button
                  variant="outline"
                  disabled={saving}
                  onClick={() => void saveSettings()}
                >
                  保存
                </Button>
                <Button
                  variant="outline"
                  disabled={testing || !settings?.configured}
                  onClick={() => void testConnection()}
                >
                  {testing ? (
                    <LoaderCircle className="animate-spin" />
                  ) : (
                    <PlugZap />
                  )}
                  测试连接
                </Button>
              </div>
            </div>
            <div className="flex flex-wrap gap-x-6 gap-y-1 text-xs text-muted-foreground">
              <span>
                本地缓存客户：
                <span className="font-medium text-foreground tabular-nums">
                  {settings?.customers ?? 0}
                </span>
              </span>
              <span>
                最近同步：
                <span className="font-medium text-foreground">
                  {formatTime(settings?.last_sync_at ?? 0)}
                </span>
              </span>
            </div>
            <p className="text-xs text-muted-foreground">
              上游已缓存：邮箱、用户名、角色、状态、余额、冻结余额、累计充值、实时并发、
              最后活跃/使用时间、注册/更新时间、备注。订阅与 API Key 用量需额外接口，当前未接入。
            </p>
          </CardContent>
        </Card>
        ) : null}

        {panel === "filters" ? (
        <Card className="border-0 shadow-none">
          <CardContent className="space-y-3 px-0">
            <p className="text-xs text-muted-foreground">
              评分满分 100：最后活跃 45 + 最后使用 30 + 注册时长 10 + 余额 5 +
              充值记录 5 + 实时并发 5。停用账号记 0 分；从未活跃/使用的客户也会计入时间筛选。
            </p>
            <div className="grid gap-3 sm:grid-cols-2">
              <div className="grid gap-2">
                <Label htmlFor="customer-query">搜索</Label>
                <div className="relative">
                  <Search className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground" />
                  <Input
                    id="customer-query"
                    value={query}
                    onChange={(event) => setQuery(event.target.value)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") applyFilters()
                    }}
                    placeholder="邮箱或用户名"
                    className="pl-7"
                  />
                </div>
              </div>
              <div className="grid gap-2">
                <Label>账号状态</Label>
                <Select value={status} onValueChange={setStatus}>
                  <SelectTrigger className="w-full">
                    <SelectValue placeholder="全部状态" />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="all">全部状态</SelectItem>
                    <SelectItem value="active">正常</SelectItem>
                    <SelectItem value="disabled">已停用</SelectItem>
                  </SelectContent>
                </Select>
              </div>
              <div className="grid gap-2">
                <Label htmlFor="customer-score">最低评分</Label>
                <Input
                  id="customer-score"
                  type="number"
                  min={0}
                  max={100}
                  value={minScore}
                  onChange={(event) => setMinScore(event.target.value)}
                  placeholder="0–100"
                />
              </div>
              <div className="grid gap-2">
                <Label htmlFor="customer-active">最后活跃早于（天前）</Label>
                <Input
                  id="customer-active"
                  type="number"
                  min={0}
                  value={inactiveDays}
                  onChange={(event) => setInactiveDays(event.target.value)}
                  placeholder="例如 30"
                />
              </div>
              <div className="grid gap-2">
                <Label htmlFor="customer-used">最后使用早于（天前）</Label>
                <Input
                  id="customer-used"
                  type="number"
                  min={0}
                  value={unusedDays}
                  onChange={(event) => setUnusedDays(event.target.value)}
                  placeholder="例如 15"
                />
              </div>
              <div className="grid gap-2">
                <Label htmlFor="customer-from">注册时间从</Label>
                <Input
                  id="customer-from"
                  type="date"
                  value={createdFrom}
                  onChange={(event) => setCreatedFrom(event.target.value)}
                />
              </div>
              <div className="grid gap-2">
                <Label htmlFor="customer-to">注册时间到</Label>
                <Input
                  id="customer-to"
                  type="date"
                  value={createdTo}
                  onChange={(event) => setCreatedTo(event.target.value)}
                />
              </div>
              <div className="flex items-end gap-2 sm:col-span-2">
                <Button onClick={applyFilters}>
                  <Search />
                  查询
                </Button>
                <Button variant="ghost" onClick={resetFilters}>
                  重置
                </Button>
              </div>
            </div>
          </CardContent>
        </Card>
        ) : null}
            </div>
          </SheetContent>
        </Sheet>

        {selected.size > 0 ? (
          <div className="flex shrink-0 flex-wrap items-center gap-2 rounded-lg border bg-muted/40 px-3 py-2">
            <span className="text-sm">
              已选{" "}
              <span className="font-semibold tabular-nums">{selected.size}</span>{" "}
              个客户
            </span>
            <div className="ml-auto flex flex-wrap items-center gap-2">
              <Select
                value={targetGroup ? String(targetGroup) : ""}
                onValueChange={(value) => setTargetGroup(Number(value))}
              >
                <SelectTrigger size="sm" className="w-44">
                  <SelectValue placeholder="选择目标分组" />
                </SelectTrigger>
                <SelectContent>
                  {groups.map((group) => (
                    <SelectItem key={group.id} value={String(group.id)}>
                      {group.name}（{group.count}）
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              <Button
                size="sm"
                disabled={importing}
                onClick={() => void importCustomers("selected")}
              >
                <Download />
                加入所选到分组
              </Button>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => setSelected(new Set())}
              >
                清除
              </Button>
            </div>
          </div>
        ) : null}

        <Card className="flex min-h-0 flex-1 flex-col">
          <CardHeader className="shrink-0">
            <div className="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
              <div className="space-y-1">
                <CardTitle className="flex items-center gap-2">
                  <UserRoundSearch className="size-4" />
                  客户列表
                  <Badge variant="secondary" className="tabular-nums">
                    {data?.total ?? 0}
                  </Badge>
                </CardTitle>
                <CardDescription>
                  点击列名切换升序/降序，默认按评分从高到低。可按当前筛选条件整体加入收件人分组。
                </CardDescription>
              </div>
              <div className="flex items-center gap-2">
                <Select
                  value={targetGroup ? String(targetGroup) : ""}
                  onValueChange={(value) => setTargetGroup(Number(value))}
                >
                  <SelectTrigger size="sm" className="w-44">
                    <SelectValue placeholder="选择目标分组" />
                  </SelectTrigger>
                  <SelectContent>
                    {groups.map((group) => (
                      <SelectItem key={group.id} value={String(group.id)}>
                        {group.name}（{group.count}）
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
                <Button
                  size="sm"
                  variant="outline"
                  disabled={importing || !data?.total}
                  onClick={() => void importCustomers("all")}
                >
                  <Users />
                  全部筛选结果入组
                </Button>
              </div>
            </div>
          </CardHeader>
          <CardContent className="flex min-h-0 flex-1 flex-col gap-3">
            {data && data.total === 0 && !loading ? (
              <div className="flex flex-1 flex-col items-center justify-center gap-3 rounded-lg border border-dashed py-16 text-center">
                <div className="flex size-12 items-center justify-center rounded-full bg-muted">
                  <UserRoundSearch className="size-6 text-muted-foreground" />
                </div>
                <div className="space-y-1">
                  <p className="font-medium">没有匹配的客户</p>
                  <p className="text-sm text-muted-foreground">
                    {settings?.customers
                      ? "试试放宽筛选条件，或先同步一次客户数据。"
                      : "先在上方填写连接信息，然后点“同步客户”。"}
                  </p>
                </div>
              </div>
            ) : (
              <>
                <div className="min-h-0 flex-1 overflow-auto rounded-md border">
                  <Table
                    containerClassName="overflow-visible"
                    className="min-w-[980px]"
                  >
                    <TableHeader className="[&_th]:sticky [&_th]:top-0 [&_th]:z-10 [&_th]:bg-card">
                      <TableRow>
                      <TableHead className="w-10">
                        <Checkbox
                          checked={selectAllState}
                          onCheckedChange={(checked) =>
                            toggleAll(checked === true)
                          }
                          aria-label="全选"
                        />
                      </TableHead>
                      {sortableHead("email", "客户")}
                      {sortableHead("score", "评分")}
                      {sortableHead("last_active_at", "最后活跃")}
                      {sortableHead("last_used_at", "最后使用")}
                      {sortableHead("created_at", "注册时间")}
                      {sortableHead("balance", "余额 / 充值", "right")}
                      {sortableHead("current_concurrency", "并发", "right")}
                      {sortableHead("status", "状态")}
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {items.map((customer: ExternalCustomer) => (
                      <TableRow key={customer.id}>
                        <TableCell>
                          <Checkbox
                            checked={selected.has(customer.id)}
                            onCheckedChange={() => toggleOne(customer.id)}
                            aria-label={`选择 ${customer.email}`}
                          />
                        </TableCell>
                        <TableCell>
                          <div className="font-medium">{customer.email}</div>
                          <div className="text-xs text-muted-foreground">
                            {customer.username || "—"}
                          </div>
                        </TableCell>
                        <TableCell>
                          <div className="flex items-center gap-2">
                            <span className="font-semibold tabular-nums">
                              {customer.score}
                            </span>
                            <Badge
                              variant="outline"
                              className={
                                SEGMENT_CLASS[customer.segment] ??
                                SEGMENT_CLASS["已停用"]
                              }
                            >
                              {customer.segment}
                            </Badge>
                          </div>
                        </TableCell>
                        <TableCell className="text-sm text-muted-foreground">
                          {formatTime(customer.last_active_at)}
                        </TableCell>
                        <TableCell className="text-sm text-muted-foreground">
                          {formatTime(customer.last_used_at)}
                        </TableCell>
                        <TableCell className="text-sm text-muted-foreground">
                          {formatTime(customer.created_at)}
                        </TableCell>
                        <TableCell className="text-right tabular-nums">
                          <div>{customer.balance.toFixed(2)}</div>
                          <div className="text-xs text-muted-foreground">
                            充值 {customer.total_recharged.toFixed(2)}
                          </div>
                        </TableCell>
                        <TableCell className="text-right tabular-nums">
                          {customer.current_concurrency}
                        </TableCell>
                        <TableCell>
                          <Badge
                            variant={
                              customer.status === "active"
                                ? "secondary"
                                : "destructive"
                            }
                          >
                            {customer.status === "active"
                              ? "正常"
                              : customer.status || "未知"}
                          </Badge>
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
                </div>
                {items.length === 0 && loading ? (
                  <div className="flex items-center justify-center gap-2 py-10 text-sm text-muted-foreground">
                    <LoaderCircle className="animate-spin" />
                    正在读取客户…
                  </div>
                ) : null}
                {items.length === 0 && !loading ? (
                  <p className="py-6 text-center text-sm text-muted-foreground">
                    没有匹配的客户
                  </p>
                ) : null}
                <div className="mt-0 flex shrink-0 items-center justify-between">
                  <p className="text-xs text-muted-foreground">
                    第 {page} / {totalPages} 页，共 {data?.total ?? 0} 个客户
                  </p>
                  <div className="flex items-center gap-2">
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={page <= 1 || loading}
                      onClick={() => setPage((current) => Math.max(1, current - 1))}
                    >
                      <ChevronLeft />
                      上一页
                    </Button>
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={page >= totalPages || loading}
                      onClick={() =>
                        setPage((current) => Math.min(totalPages, current + 1))
                      }
                    >
                      下一页
                      <ChevronRight />
                    </Button>
                  </div>
                </div>
              </>
            )}
          </CardContent>
        </Card>
      </div>
    </>
  )
}
