import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import {
  Activity,
  ChevronRight,
  CircleAlert,
  CirclePlay,
  LoaderCircle,
  MoreHorizontal,
  Pause,
  Plus,
  ShieldCheck,
  Square,
  TriangleAlert,
  X,
} from "lucide-react"
import { toast } from "sonner"
import {
  api,
  apiUrl,
  type Campaign,
  type CampaignStats,
  type Estimate,
  type Group,
  type Job,
  type Sender,
  type Template,
} from "@/lib/api"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { ScrollArea } from "@/components/ui/scroll-area"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"

const STATUS: Record<string, { label: string; className: string }> = {
  draft: { label: "草稿", className: "text-muted-foreground" },
  running: { label: "运行中", className: "border-emerald-500/40 text-emerald-700" },
  paused: { label: "已暂停", className: "border-amber-500/40 text-amber-700" },
  done: { label: "已完成", className: "border-sky-500/40 text-sky-700" },
  aborted: { label: "已终止", className: "border-red-500/40 text-red-700" },
}

const JOB_STATUS: Record<string, string> = {
  queued: "排队中",
  sending: "发送中",
  sent: "已发送",
  failed: "失败",
  throttled: "限流",
  aborted: "已终止",
}

function formatTime(seconds: number) {
  if (!seconds) return "—"
  return new Date(seconds * 1000).toLocaleString("zh-CN", { hour12: false })
}

export function CampaignsPage() {
  const [campaigns, setCampaigns] = useState<Campaign[]>([])
  const [senders, setSenders] = useState<Sender[]>([])
  const [templates, setTemplates] = useState<Template[]>([])
  const [groups, setGroups] = useState<Group[]>([])
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [createOpen, setCreateOpen] = useState(false)
  const [form, setForm] = useState({
    name: "",
    template_id: 0,
    group_id: 0,
    per_sender_cap: 4,
    gap_seconds: 3,
    selected: [] as number[],
  })
  const [estimate, setEstimate] = useState<Estimate | null>(null)
  const [estimating, setEstimating] = useState(false)
  const [creating, setCreating] = useState(false)
  const [formError, setFormError] = useState<string | null>(null)
  const [busyId, setBusyId] = useState<number | null>(null)
  const [progressId, setProgressId] = useState<number | null>(null)
  const [stats, setStats] = useState<CampaignStats | null>(null)
  const [jobs, setJobs] = useState<Job[]>([])
  const [checkingSent, setCheckingSent] = useState(false)
  const [selected, setSelected] = useState<Set<number>>(new Set())
  const [bulkBusy, setBulkBusy] = useState(false)
  const [bulkAbortOpen, setBulkAbortOpen] = useState(false)
  const sourceRef = useRef<EventSource | null>(null)

  const load = useCallback(async () => {
    setLoading(true)
    try {
      const [nextCampaigns, nextSenders, nextTemplates, nextGroups] =
        await Promise.all([
          api.campaigns(),
          api.senders(),
          api.templates(),
          api.groups(),
        ])
      setCampaigns(nextCampaigns)
      setSenders(nextSenders)
      setTemplates(nextTemplates)
      setGroups(nextGroups)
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

  useEffect(() => {
    const timer = window.setInterval(() => void load(), 4000)
    return () => window.clearInterval(timer)
  }, [load])

  const usableSenders = useMemo(
    () =>
      senders.filter(
        (sender) =>
          sender.enabled &&
          !["dead", "blocked", "throttled"].includes(sender.state) &&
          sender.cooldown_remaining <= 0,
      ),
    [senders],
  )

  function openCreate() {
    setForm({
      name: "",
      template_id: templates[0]?.id ?? 0,
      group_id: groups[0]?.id ?? 0,
      per_sender_cap: 4,
      gap_seconds: 3,
      selected: usableSenders.map((sender) => sender.id),
    })
    setEstimate(null)
    setFormError(null)
    setCreateOpen(true)
  }

  async function handleEstimate() {
    setEstimating(true)
    setFormError(null)
    try {
      const result = await api.estimateCampaign(
        form.selected,
        form.per_sender_cap,
        form.group_id,
      )
      setEstimate(result.estimate)
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err))
    } finally {
      setEstimating(false)
    }
  }

  async function handleCreate() {
    setCreating(true)
    setFormError(null)
    try {
      const result = await api.createCampaign({
        name: form.name,
        template_id: form.template_id,
        sender_ids: form.selected,
        group_id: form.group_id,
        per_sender_cap: form.per_sender_cap,
        gap_seconds: form.gap_seconds,
        batch_size: 5,
        batch_interval: 45,
      })
      setEstimate(result.estimate)
      toast.success("任务已创建", {
        description: `今天可发 ${result.estimate.capacity_today} 封，预计 ${result.estimate.days_needed} 天；确认后点「开始」生成队列`,
      })
      setCreateOpen(false)
      await load()
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err))
    } finally {
      setCreating(false)
    }
  }

  async function act(id: number, action: "start" | "pause" | "resume" | "abort") {
    setBusyId(id)
    try {
      if (action === "start") await api.startCampaign(id)
      if (action === "pause") await api.pauseCampaign(id)
      if (action === "resume") await api.resumeCampaign(id)
      if (action === "abort") await api.abortCampaign(id)
      toast.success("操作成功")
      await load()
    } catch (err) {
      toast.error("操作失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setBusyId(null)
    }
  }

  async function handleCheckSent() {
    if (progressId === null) return
    setCheckingSent(true)
    try {
      const result = await api.checkCampaignSent(progressId)
      if (result.ok) {
        toast.success(
          `Sent 核对：${result.verified ?? 0}/${result.checked ?? 0} 封已确认`,
          {
            description:
              result.errors && result.errors.length > 0
                ? `${result.errors.length} 封未找到或读取异常`
                : undefined,
          },
        )
        setJobs(await api.campaignJobs(progressId, 200))
      } else {
        toast.error("核对失败", {
          description: result.detail ?? result.error,
        })
      }
    } catch (err) {
      toast.error("核对失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setCheckingSent(false)
    }
  }

  useEffect(() => {
    if (progressId === null) {
      sourceRef.current?.close()
      sourceRef.current = null
      setStats(null)
      setJobs([])
      return
    }
    let cancelled = false
    const loadOnce = async () => {
      try {
        const [nextStats, nextJobs] = await Promise.all([
          api.campaignStats(progressId),
          api.campaignJobs(progressId, 200),
        ])
        if (!cancelled) {
          setStats(nextStats)
          setJobs(nextJobs)
        }
      } catch {
        // 保持上一帧
      }
    }
    void loadOnce()

    const source = new EventSource(apiUrl(`/campaigns/${progressId}/stats/stream`))
    source.addEventListener("stats", (event) => {
      try {
        const next = JSON.parse((event as MessageEvent).data) as CampaignStats
        setStats(next)
        if (next.status === "done" || next.status === "aborted") {
          source.close()
        }
      } catch {
        // 忽略坏帧
      }
    })
    sourceRef.current = source
    const timer = window.setInterval(() => void loadOnce(), 3000)
    return () => {
      cancelled = true
      source.close()
      sourceRef.current = null
      window.clearInterval(timer)
    }
  }, [progressId])

  const allSelected =
    campaigns.length > 0 && campaigns.every((campaign) => selected.has(campaign.id))
  const someSelected = campaigns.some((campaign) => selected.has(campaign.id))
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
      if (checked) campaigns.forEach((campaign) => next.add(campaign.id))
      else campaigns.forEach((campaign) => next.delete(campaign.id))
      return next
    })
  }

  async function runBulk(action: string) {
    if (selected.size === 0) return
    setBulkBusy(true)
    try {
      const result = await api.bulkCampaigns([...selected], action)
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
      setSelected(new Set())
      await load()
    } catch (err) {
      toast.error("批量操作失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setBulkBusy(false)
    }
  }

  const selectedCount = form.selected.length

  return (
    <>
      <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
        <div className="flex flex-1 items-center gap-1.5 text-sm">
          <span className="text-muted-foreground">账号池</span>
          <ChevronRight className="size-3.5 text-muted-foreground" />
          <span className="font-medium">群发任务</span>
        </div>
        <Button size="sm" onClick={openCreate}>
          <Plus />
          新建任务
        </Button>
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4 lg:p-6">
        {error ? (
          <Alert variant="destructive">
            <CircleAlert />
            <AlertTitle>无法读取任务</AlertTitle>
            <AlertDescription className="break-all">{error}</AlertDescription>
          </Alert>
        ) : null}

        <p className="text-xs text-muted-foreground">
          队列使用任务所选分组里「待发 / 失败且 30 天内未发送」的收件人；开始后由单
          worker 按账号配额轮转发送。
        </p>

        {selected.size > 0 ? (
          <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-muted/40 px-3 py-2">
            <span className="text-sm">
              已选 <span className="font-semibold tabular-nums">{selected.size}</span> 个任务
            </span>
            <div className="ml-auto flex flex-wrap items-center gap-1.5">
              <Button
                size="sm"
                variant="outline"
                disabled={bulkBusy}
                onClick={() => void runBulk("start")}
              >
                <CirclePlay />
                开始/继续
              </Button>
              <Button
                size="sm"
                variant="outline"
                disabled={bulkBusy}
                onClick={() => void runBulk("pause")}
              >
                <Pause />
                暂停
              </Button>
              <Button
                size="sm"
                variant="destructive"
                disabled={bulkBusy}
                onClick={() => setBulkAbortOpen(true)}
              >
                <Square />
                终止
              </Button>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => setSelected(new Set())}
              >
                <X />
                清除
              </Button>
            </div>
          </div>
        ) : null}

        {campaigns.length === 0 && !loading ? (
          <div className="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed py-16 text-center">
            <Activity className="size-8 text-muted-foreground" />
            <p className="font-medium">还没有群发任务</p>
            <Button onClick={openCreate}>
              <Plus />
              新建任务
            </Button>
          </div>
        ) : (
          <div className="shrink-0 overflow-x-auto rounded-lg border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="w-10">
                    <Checkbox
                      checked={selectAllState}
                      onCheckedChange={(checked) => toggleAll(checked === true)}
                      aria-label="全选"
                    />
                  </TableHead>
                  <TableHead className="min-w-48">任务</TableHead>
                  <TableHead>状态</TableHead>
                  <TableHead className="text-right">进度</TableHead>
                  <TableHead className="text-right">失败</TableHead>
                  <TableHead>开始时间</TableHead>
                  <TableHead className="text-right">操作</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {loading && campaigns.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={7} className="py-10 text-center">
                      <LoaderCircle className="mx-auto size-5 animate-spin text-muted-foreground" />
                    </TableCell>
                  </TableRow>
                ) : (
                  campaigns.map((campaign) => {
                    const meta = STATUS[campaign.status] ?? {
                      label: campaign.status,
                      className: "",
                    }
                    const done = campaign.sent + campaign.failed
                    return (
                      <TableRow key={campaign.id}>
                        <TableCell>
                          <Checkbox
                            checked={selected.has(campaign.id)}
                            onCheckedChange={() => toggleOne(campaign.id)}
                            aria-label={`选择 ${campaign.name}`}
                          />
                        </TableCell>
                        <TableCell>
                          <div className="flex flex-col gap-0.5">
                            <span className="font-medium">{campaign.name}</span>
                            <span className="text-xs text-muted-foreground">
                              分组 {groups.find((group) => group.id === campaign.group_id)?.name ?? "全部"} · 模板 #{campaign.template_id} · {campaign.sender_ids.length} 个账号 · 单账号 {campaign.per_sender_cap} 封
                            </span>
                          </div>
                        </TableCell>
                        <TableCell>
                          <Badge variant="outline" className={meta.className}>
                            {meta.label}
                          </Badge>
                        </TableCell>
                        <TableCell className="text-right tabular-nums">
                          {done} / {campaign.total || "—"}
                        </TableCell>
                        <TableCell className="text-right tabular-nums">
                          {campaign.failed}
                        </TableCell>
                        <TableCell className="text-xs text-muted-foreground">
                          {formatTime(campaign.started_at)}
                        </TableCell>
                        <TableCell className="text-right">
                          <div className="flex items-center justify-end gap-1">
                            <Button
                              variant="ghost"
                              size="icon-sm"
                              aria-label="进度"
                              onClick={() => setProgressId(campaign.id)}
                            >
                              <Activity />
                            </Button>
                            <DropdownMenu>
                              <DropdownMenuTrigger asChild>
                                <Button
                                  variant="ghost"
                                  size="icon-sm"
                                  disabled={busyId === campaign.id}
                                  aria-label="更多操作"
                                >
                                  {busyId === campaign.id ? (
                                    <LoaderCircle className="animate-spin" />
                                  ) : (
                                    <MoreHorizontal />
                                  )}
                                </Button>
                              </DropdownMenuTrigger>
                              <DropdownMenuContent align="end" className="w-40">
                                <DropdownMenuItem
                                  onSelect={() => setProgressId(campaign.id)}
                                >
                                  <Activity />
                                  查看进度
                                </DropdownMenuItem>
                                {["draft", "paused"].includes(campaign.status) ? (
                                  <DropdownMenuItem
                                    onSelect={() =>
                                      void act(
                                        campaign.id,
                                        campaign.status === "paused"
                                          ? "resume"
                                          : "start",
                                      )
                                    }
                                  >
                                    <CirclePlay />
                                    {campaign.status === "paused" ? "继续" : "开始"}
                                  </DropdownMenuItem>
                                ) : null}
                                {campaign.status === "running" ? (
                                  <DropdownMenuItem
                                    onSelect={() => void act(campaign.id, "pause")}
                                  >
                                    <Pause />
                                    暂停
                                  </DropdownMenuItem>
                                ) : null}
                                {!["done", "aborted"].includes(campaign.status) ? (
                                  <DropdownMenuItem
                                    variant="destructive"
                                    onSelect={() => void act(campaign.id, "abort")}
                                  >
                                    <Square />
                                    终止
                                  </DropdownMenuItem>
                                ) : null}
                              </DropdownMenuContent>
                            </DropdownMenu>
                          </div>
                        </TableCell>
                      </TableRow>
                    )
                  })
                )}
              </TableBody>
            </Table>
          </div>
        )}
      </div>

      <Dialog open={createOpen} onOpenChange={setCreateOpen}>
        <DialogContent className="sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>新建群发任务</DialogTitle>
            <DialogDescription>
              第一步先创建草稿；确认容量后点「开始」才会生成队列并真实发信。
            </DialogDescription>
          </DialogHeader>

          <div className="grid max-h-[65vh] gap-4 overflow-y-auto pr-1">
            <div className="grid gap-2">
              <Label htmlFor="campaign-name">任务名称</Label>
              <Input
                id="campaign-name"
                value={form.name}
                onChange={(event) => setForm({ ...form, name: event.target.value })}
                placeholder="12 月产品更新"
              />
            </div>

            <div className="grid gap-2">
              <Label>收件人分组</Label>
              <Select
                value={form.group_id ? String(form.group_id) : ""}
                onValueChange={(value) =>
                  setForm({ ...form, group_id: Number(value) })
                }
              >
                <SelectTrigger>
                  <SelectValue placeholder="选择收件人分组" />
                </SelectTrigger>
                <SelectContent>
                  {groups.map((group) => (
                    <SelectItem key={group.id} value={String(group.id)}>
                      {group.name}（{group.count} 人）
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              {groups.length === 0 ? (
                <p className="text-xs text-destructive">
                  请先到「收件人」创建一个分组
                </p>
              ) : null}
            </div>

            <div className="grid gap-2">
              <Label>模板</Label>
              <Select
                value={form.template_id ? String(form.template_id) : ""}
                onValueChange={(value) =>
                  setForm({ ...form, template_id: Number(value) })
                }
              >
                <SelectTrigger>
                  <SelectValue placeholder="选择模板" />
                </SelectTrigger>
                <SelectContent>
                  {templates.map((template) => (
                    <SelectItem key={template.id} value={String(template.id)}>
                      {template.name} · {template.display_name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="grid gap-2">
              <div className="flex items-center justify-between">
                <Label>发件账号（{selectedCount}）</Label>
                <div className="flex gap-1">
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() =>
                      setForm({
                        ...form,
                        selected: usableSenders.map((sender) => sender.id),
                      })
                    }
                  >
                    全选可用
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => setForm({ ...form, selected: [] })}
                  >
                    清空
                  </Button>
                </div>
              </div>
              <ScrollArea className="h-40 rounded-lg border p-2">
                <div className="grid gap-1">
                  {usableSenders.map((sender) => (
                    <label
                      key={sender.id}
                      className="flex items-center gap-2 rounded-md px-2 py-1.5 hover:bg-muted"
                    >
                      <Checkbox
                        checked={form.selected.includes(sender.id)}
                        onCheckedChange={(checked) =>
                          setForm({
                            ...form,
                            selected: checked
                              ? [...form.selected, sender.id]
                              : form.selected.filter((id) => id !== sender.id),
                          })
                        }
                      />
                      <span className="flex-1 truncate text-sm">{sender.email}</span>
                      <span className="text-xs text-muted-foreground tabular-nums">
                        {sender.sent_today}/{sender.day_quota}
                      </span>
                    </label>
                  ))}
                  {usableSenders.length === 0 ? (
                    <p className="p-2 text-sm text-muted-foreground">
                      没有可用账号：检查状态、冷却和启用开关。
                    </p>
                  ) : null}
                </div>
              </ScrollArea>
            </div>

            <div className="grid gap-4 sm:grid-cols-2">
              <div className="grid gap-2">
                <Label htmlFor="per-cap">单个账号本次最多发</Label>
                <Input
                  id="per-cap"
                  type="number"
                  min={1}
                  max={50}
                  value={form.per_sender_cap}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      per_sender_cap: Number(event.target.value) || 1,
                    })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label htmlFor="gap">同账号间隔（秒）</Label>
                <Input
                  id="gap"
                  type="number"
                  min={0.5}
                  max={600}
                  step={0.5}
                  value={form.gap_seconds}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      gap_seconds: Number(event.target.value) || 3,
                    })
                  }
                />
              </div>
            </div>

            <div className="flex items-center gap-2">
              <Button
                variant="outline"
                onClick={handleEstimate}
                disabled={estimating || form.selected.length === 0}
              >
                {estimating ? <LoaderCircle className="animate-spin" /> : null}
                计算今天的容量
              </Button>
              {estimate ? (
                <span className="text-sm text-muted-foreground">
                  {estimate.capacity_today} 封/天 · 预计 {estimate.days_needed} 天
                </span>
              ) : null}
            </div>

            {estimate?.warnings.length ? (
              <Alert>
                <TriangleAlert />
                <AlertTitle>容量提醒</AlertTitle>
                <AlertDescription>
                  <ul className="list-inside list-disc text-xs">
                    {estimate.warnings.map((warning) => (
                      <li key={warning}>{warning}</li>
                    ))}
                  </ul>
                </AlertDescription>
              </Alert>
            ) : null}

            {formError ? (
              <Alert variant="destructive">
                <CircleAlert />
                <AlertTitle>创建失败</AlertTitle>
                <AlertDescription className="break-all">{formError}</AlertDescription>
              </Alert>
            ) : null}
          </div>

          <DialogFooter>
            <Button variant="outline" onClick={() => setCreateOpen(false)}>
              取消
            </Button>
            <Button
              onClick={handleCreate}
              disabled={
                creating ||
                !form.name.trim() ||
                !form.template_id ||
                !form.group_id ||
                form.selected.length === 0
              }
            >
              {creating ? <LoaderCircle className="animate-spin" /> : <Plus />}
              创建草稿
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={progressId !== null}
        onOpenChange={(open) => !open && setProgressId(null)}
      >
        <DialogContent className="sm:max-w-4xl">
          <DialogHeader>
            <DialogTitle>{stats?.name ?? "任务进度"}</DialogTitle>
            <DialogDescription>
              {stats
                ? `${STATUS[stats.status]?.label ?? stats.status} · 已发 ${stats.sent} / ${stats.total} · 失败 ${stats.failed}`
                : "通过 SSE 实时刷新"}
            </DialogDescription>
          </DialogHeader>

          {stats ? (
            <div className="flex flex-wrap items-center gap-2 text-sm">
              <Badge variant="secondary">排队 {stats.queued}</Badge>
              <Badge variant="outline">发送中 {stats.sending}</Badge>
              <Badge>已发送 {stats.sent}</Badge>
              <Badge variant="destructive">失败 {stats.failed}</Badge>
              {stats.aborted > 0 ? (
                <Badge variant="outline">终止 {stats.aborted}</Badge>
              ) : null}
              {stats.sent > 0 ? (
                <Button
                  variant="outline"
                  size="sm"
                  className="ml-auto"
                  onClick={() => void handleCheckSent()}
                  disabled={checkingSent}
                >
                  {checkingSent ? (
                    <LoaderCircle className="animate-spin" />
                  ) : (
                    <ShieldCheck />
                  )}
                  核对 Sent
                </Button>
              ) : null}
            </div>
          ) : null}

          <div className="max-h-[55vh] overflow-auto rounded-lg border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>收件人</TableHead>
                  <TableHead>发件账号</TableHead>
                  <TableHead>状态</TableHead>
                  <TableHead>IMAP</TableHead>
                  <TableHead>时间</TableHead>
                  <TableHead className="min-w-48">错误</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {jobs.slice(0, 100).map((job) => (
                  <TableRow key={job.id}>
                    <TableCell className="text-xs">{job.to_email}</TableCell>
                    <TableCell className="text-xs">{job.sender_email}</TableCell>
                    <TableCell>
                      <Badge variant="outline">
                        {JOB_STATUS[job.status] ?? job.status}
                      </Badge>
                    </TableCell>
                    <TableCell>
                      {job.imap_verified ? (
                        <Badge
                          variant="outline"
                          className="border-emerald-500/40 text-emerald-700"
                        >
                          已核对
                        </Badge>
                      ) : (
                        <span className="text-xs text-muted-foreground">—</span>
                      )}
                    </TableCell>
                    <TableCell className="text-xs text-muted-foreground">
                      {formatTime(job.sent_at)}
                    </TableCell>
                    <TableCell className="max-w-72 truncate text-xs text-destructive">
                      {job.error || "—"}
                    </TableCell>
                  </TableRow>
                ))}
                {jobs.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={6} className="py-8 text-center text-sm text-muted-foreground">
                      还没有队列，点「开始」生成。
                    </TableCell>
                  </TableRow>
                ) : null}
              </TableBody>
            </Table>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={bulkAbortOpen} onOpenChange={setBulkAbortOpen}>
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>批量终止任务？</DialogTitle>
            <DialogDescription>
              将终止选中的 {selected.size} 个未结束任务，剩余排队 job 标记为 aborted，不可恢复。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setBulkAbortOpen(false)}>
              取消
            </Button>
            <Button
              variant="destructive"
              disabled={bulkBusy}
              onClick={async () => {
                await runBulk("abort")
                setBulkAbortOpen(false)
              }}
            >
              终止
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
