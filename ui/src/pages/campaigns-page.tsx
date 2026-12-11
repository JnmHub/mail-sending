import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import {
  Activity,
  ChevronRight,
  CircleAlert,
  CirclePlay,
  Copy,
  ImagePlus,
  LoaderCircle,
  MoreHorizontal,
  Paperclip,
  Pause,
  Pencil,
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
  type JobDetail,
  type Sender,
  type Template,
  type UploadedAttachment,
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
import { Textarea } from "@/components/ui/textarea"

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

const COUPON_TYPE_LABEL: Record<string, string> = {
  balance: "余额",
  concurrency: "并发额度",
  subscription: "订阅",
  invitation: "邀请额度",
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
  const [couponRuleCount, setCouponRuleCount] = useState(0)
  const [concurrency, setConcurrency] = useState(4)
  const [maxConcurrency, setMaxConcurrency] = useState(20)
  const [savingConcurrency, setSavingConcurrency] = useState(false)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [createOpen, setCreateOpen] = useState(false)
  const [uploadingAttachments, setUploadingAttachments] = useState(false)
  const [uploadingImages, setUploadingImages] = useState(false)
  const attachmentInputRef = useRef<HTMLInputElement | null>(null)
  const imageInputRef = useRef<HTMLInputElement | null>(null)
  const [form, setForm] = useState({
    name: "",
    template_id: 0,
    group_id: 0,
    per_sender_cap: 4,
    gap_seconds: 3,
    batch_size: 5,
    batch_interval: 45,
    coupon_enabled: true,
    ignore_dedupe: false,
    attachments: [] as UploadedAttachment[],
    inlineImages: [] as UploadedAttachment[],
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
  const [jobFilter, setJobFilter] = useState<
    "all" | "queued" | "sending" | "sent" | "failed" | "aborted"
  >("all")
  const [jobPage, setJobPage] = useState(0)
  const [editJob, setEditJob] = useState<JobDetail | null>(null)
  const [editSubject, setEditSubject] = useState("")
  const [editBody, setEditBody] = useState("")
  const [editSaving, setEditSaving] = useState(false)
  const [checkingSent, setCheckingSent] = useState(false)
  const [selected, setSelected] = useState<Set<number>>(new Set())
  const [bulkBusy, setBulkBusy] = useState(false)
  const [bulkAbortOpen, setBulkAbortOpen] = useState(false)
  const sourceRef = useRef<EventSource | null>(null)

  const load = useCallback(async () => {
    setLoading(true)
    try {
      const [nextCampaigns, nextSenders, nextTemplates, nextGroups, nextRules] =
        await Promise.all([
          api.campaigns(),
          api.senders(),
          api.templates(),
          api.groups(),
          api.couponRules(),
        ])
      setCampaigns(nextCampaigns)
      setSenders(nextSenders)
      setTemplates(nextTemplates)
      setGroups(nextGroups)
      setCouponRuleCount(nextRules.filter((rule) => rule.enabled).length)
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
    api
      .schedulerSettings()
      .then((settings) => {
        setConcurrency(settings.concurrency)
        setMaxConcurrency(settings.max)
      })
      .catch(() => {
        // 保留默认值
      })
  }, [])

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
      batch_size: 5,
      batch_interval: 45,
      coupon_enabled: true,
      ignore_dedupe: false,
      attachments: [],
      inlineImages: [],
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
        form.ignore_dedupe,
      )
      setEstimate(result.estimate)
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err))
    } finally {
      setEstimating(false)
    }
  }

  async function handleCreate() {
    const selectedTemplate = templates.find((item) => item.id === form.template_id)
    if (form.inlineImages.length > 0 && selectedTemplate?.format !== "html") {
      setFormError("正文内嵌图片只能用于 HTML 模板，请先选择 HTML 模板")
      return
    }
    setCreating(true)
    setFormError(null)
    try {
      const result = await api.createCampaign({
        name: form.name,
        template_id: form.template_id,
        sender_ids: form.selected,
        group_id: form.group_id,
        coupon_enabled: form.coupon_enabled,
        ignore_dedupe: form.ignore_dedupe,
        per_sender_cap: form.per_sender_cap,
        gap_seconds: form.gap_seconds,
        batch_size: form.batch_size,
        batch_interval: form.batch_interval,
        attachments: form.attachments.map((item) => item.path),
        inline_images: form.inlineImages.map((item) => ({
          path: item.path,
          cid: item.cid,
        })),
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
        setJobs(
          await api.campaignJobs(progressId, 200, jobFilter, jobPage * 200),
        )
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

  async function openEditJob(job: Job) {
    if (progressId === null) return
    try {
      const detail = await api.campaignJob(progressId, job.id)
      setEditJob(detail)
      setEditSubject(detail.subject)
      setEditBody(detail.body)
    } catch (err) {
      toast.error("读取邮件失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    }
  }

  async function saveEditJob() {
    if (progressId === null || !editJob) return
    setEditSaving(true)
    try {
      const updated = await api.patchCampaignJob(progressId, editJob.id, {
        subject: editSubject,
        body: editBody,
      })
      setJobs((current) =>
        current.map((job) =>
          job.id === updated.id ? { ...job, subject: updated.subject } : job,
        ),
      )
      toast.success("已保存，下一封发送时使用新正文", {
        description: `收件人 ${editJob.to_email}`,
      })
      setEditJob(null)
    } catch (err) {
      toast.error("保存失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setEditSaving(false)
    }
  }

  useEffect(() => {
    setJobFilter("all")
    setJobPage(0)
    if (progressId === null) {
      sourceRef.current?.close()
      sourceRef.current = null
      setStats(null)
      setJobs([])
      return
    }
    let cancelled = false
    api
      .campaignStats(progressId)
      .then((nextStats) => {
        if (!cancelled) setStats(nextStats)
      })
      .catch(() => {})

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
    return () => {
      cancelled = true
      source.close()
      sourceRef.current = null
    }
  }, [progressId])

  useEffect(() => {
    if (progressId === null) return
    let cancelled = false
    const loadJobs = async () => {
      try {
        const [nextStats, nextJobs] = await Promise.all([
          api.campaignStats(progressId),
          api.campaignJobs(progressId, 200, jobFilter, jobPage * 200),
        ])
        if (!cancelled) {
          setStats(nextStats)
          setJobs(nextJobs)
        }
      } catch {
        // 保持上一帧
      }
    }
    void loadJobs()
    const timer = window.setInterval(() => void loadJobs(), 3000)
    return () => {
      cancelled = true
      window.clearInterval(timer)
    }
  }, [progressId, jobFilter, jobPage])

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

  async function changeConcurrency(value: string) {
    const next = Number(value)
    if (!Number.isFinite(next)) return
    const previous = concurrency
    setSavingConcurrency(true)
    setConcurrency(next)
    try {
      const result = await api.saveSchedulerSettings(next)
      setConcurrency(result.concurrency)
      toast.success(`发送并发已设为 ${result.concurrency}`, {
        description: "受发件账号日配额与单账号间隔限制，实际吞吐以此为准",
      })
    } catch (err) {
      setConcurrency(previous)
      toast.error("设置并发失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setSavingConcurrency(false)
    }
  }

  function formatBytes(bytes: number) {
    if (bytes < 1024) return `${bytes} B`
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`
  }

  function fileToBase64(file: File): Promise<string> {
    return new Promise((resolve, reject) => {
      const reader = new FileReader()
      reader.onload = () => {
        const result = String(reader.result ?? "")
        resolve(result.split(",")[1] ?? "")
      }
      reader.onerror = () => reject(new Error("读取文件失败"))
      reader.readAsDataURL(file)
    })
  }

  async function handleAttachmentFiles(files: FileList | null) {
    if (!files || files.length === 0) return
    const slots = 5 - form.attachments.length
    if (slots <= 0) {
      toast.error("最多添加 5 个附件")
      return
    }
    const existing = form.attachments.reduce((sum, item) => sum + item.size, 0)
    let total = existing
    const uploaded: UploadedAttachment[] = []
    setUploadingAttachments(true)
    try {
      for (const file of Array.from(files).slice(0, slots)) {
        if (file.size > 10 * 1024 * 1024) {
          toast.error(`「${file.name}」超过 10 MB，已跳过`)
          continue
        }
        if (total + file.size > 15 * 1024 * 1024) {
          toast.error("附件总大小不能超过 15 MB，已跳过剩余文件")
          break
        }
        const data = await fileToBase64(file)
        const result = await api.uploadAttachment(file.name, data)
        uploaded.push(result)
        total += file.size
      }
      if (uploaded.length > 0) {
        setForm((current) => ({
          ...current,
          attachments: [...current.attachments, ...uploaded],
        }))
        toast.success(`已添加 ${uploaded.length} 个附件`)
      }
    } catch (err) {
      toast.error("上传附件失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setUploadingAttachments(false)
      if (attachmentInputRef.current) attachmentInputRef.current.value = ""
    }
  }

  async function handleInlineImages(files: FileList | null) {
    if (!files || files.length === 0) return
    const slots = 5 - form.inlineImages.length
    if (slots <= 0) {
      toast.error("最多添加 5 张正文图片")
      return
    }
    const existing = [...form.attachments, ...form.inlineImages].reduce(
      (sum, item) => sum + item.size,
      0,
    )
    let total = existing
    const uploaded: UploadedAttachment[] = []
    setUploadingImages(true)
    try {
      for (const file of Array.from(files).slice(0, slots)) {
        if (file.size > 10 * 1024 * 1024) {
          toast.error(`「${file.name}」超过 10 MB，已跳过`)
          continue
        }
        if (total + file.size > 15 * 1024 * 1024) {
          toast.error("附件和图片总大小不能超过 15 MB，已跳过剩余文件")
          break
        }
        const data = await fileToBase64(file)
        const result = await api.uploadAttachment(file.name, data, true)
        uploaded.push(result)
        total += file.size
      }
      if (uploaded.length > 0) {
        setForm((current) => ({
          ...current,
          inlineImages: [...current.inlineImages, ...uploaded],
        }))
        toast.success(`已添加 ${uploaded.length} 张正文图片`)
      }
    } catch (err) {
      toast.error("上传正文图片失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setUploadingImages(false)
      if (imageInputRef.current) imageInputRef.current.value = ""
    }
  }

  async function copyImageSnippet(cid: string) {
    const snippet = `<img src="cid:${cid}" style="max-width:100%" />`
    try {
      await navigator.clipboard.writeText(snippet)
      toast.success("已复制图片片段", { description: snippet })
    } catch {
      toast.error("复制失败", { description: snippet })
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
        <div className="flex items-center gap-1.5">
          <span className="text-xs text-muted-foreground">发送并发</span>
          <Select
            value={String(concurrency)}
            onValueChange={(value) => void changeConcurrency(value)}
            disabled={savingConcurrency}
          >
            <SelectTrigger size="sm" className="w-20">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {Array.from({ length: maxConcurrency }, (_, index) => index + 1).map(
                (value) => (
                  <SelectItem key={value} value={String(value)}>
                    {value}
                  </SelectItem>
                ),
              )}
            </SelectContent>
          </Select>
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
                              分组 {groups.find((group) => group.id === campaign.group_id)?.name ?? "全部"} · 模板 #{campaign.template_id} · {campaign.sender_ids.length} 个账号 · 单账号 {campaign.per_sender_cap} 封{campaign.coupon_enabled ? " · 发券" : ""}{campaign.ignore_dedupe ? " · 重发" : ""}{campaign.attachments.some((item) => !item.inline) ? ` · 附件 ${campaign.attachments.filter((item) => !item.inline).length}` : ""}{campaign.attachments.some((item) => item.inline) ? ` · 正文图 ${campaign.attachments.filter((item) => item.inline).length}` : ""}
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

            <label className="flex items-start gap-2 rounded-lg border p-3">
              <Checkbox
                checked={form.coupon_enabled}
                onCheckedChange={(checked) =>
                  setForm({ ...form, coupon_enabled: checked === true })
                }
              />
              <span className="space-y-1">
                <span className="block text-sm font-medium">
                  按优惠券规则发券（{couponRuleCount} 条启用规则）
                </span>
                <span className="block text-xs text-muted-foreground">
                  命中规则的客户会在发信前自动创建 sub2api 兑换码；可在模板里使用
                  {" {{coupon_code}}"}、{"{{coupon_value}}"}、{"{{auto_message}}"} 等变量。
                </span>
              </span>
            </label>

            <div className="grid gap-2">
              <div className="flex items-center justify-between">
                <Label>正文图片（{form.inlineImages.length}/5）</Label>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={uploadingImages || form.inlineImages.length >= 5}
                  onClick={() => imageInputRef.current?.click()}
                >
                  {uploadingImages ? (
                    <LoaderCircle className="animate-spin" />
                  ) : (
                    <ImagePlus />
                  )}
                  添加正文图片
                </Button>
              </div>
              <input
                ref={imageInputRef}
                type="file"
                multiple
                accept="image/*"
                className="hidden"
                onChange={(event) => void handleInlineImages(event.target.files)}
              />
              {form.inlineImages.length > 0 ? (
                <div className="grid gap-1 rounded-lg border p-2">
                  {form.inlineImages.map((image) => (
                    <div
                      key={image.path}
                      className="flex items-center gap-2 rounded-md px-2 py-1 text-sm"
                    >
                      <ImagePlus className="size-3.5 text-muted-foreground" />
                      <span className="min-w-0 flex-1 truncate">
                        {image.filename}
                        <code className="ml-2 rounded bg-muted px-1 text-xs text-muted-foreground">
                          {image.cid}
                        </code>
                      </span>
                      <span className="text-xs text-muted-foreground tabular-nums">
                        {formatBytes(image.size)}
                      </span>
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => void copyImageSnippet(image.cid)}
                      >
                        <Copy />
                        片段
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        aria-label={`移除 ${image.filename}`}
                        onClick={() =>
                          setForm((current) => ({
                            ...current,
                            inlineImages: current.inlineImages.filter(
                              (item) => item.path !== image.path,
                            ),
                          }))
                        }
                      >
                        <X />
                      </Button>
                    </div>
                  ))}
                </div>
              ) : (
                <p className="text-xs text-muted-foreground">
                  只支持 HTML 模板。上传后点「片段」复制 <code>{"<img src=\"cid:...\">"}</code>，粘贴到正文即可内嵌显示。
                </p>
              )}
            </div>

            <div className="grid gap-2">
              <div className="flex items-center justify-between">
                <Label>附件（{form.attachments.length}/5）</Label>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={uploadingAttachments || form.attachments.length >= 5}
                  onClick={() => attachmentInputRef.current?.click()}
                >
                  {uploadingAttachments ? (
                    <LoaderCircle className="animate-spin" />
                  ) : (
                    <Paperclip />
                  )}
                  添加附件
                </Button>
              </div>
              <input
                ref={attachmentInputRef}
                type="file"
                multiple
                className="hidden"
                onChange={(event) => void handleAttachmentFiles(event.target.files)}
              />
              {form.attachments.length > 0 ? (
                <div className="grid gap-1 rounded-lg border p-2">
                  {form.attachments.map((attachment) => (
                    <div
                      key={attachment.path}
                      className="flex items-center gap-2 rounded-md px-2 py-1 text-sm"
                    >
                      <Paperclip className="size-3.5 text-muted-foreground" />
                      <span className="flex-1 truncate">{attachment.filename}</span>
                      <span className="text-xs text-muted-foreground tabular-nums">
                        {formatBytes(attachment.size)}
                      </span>
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        aria-label={`移除 ${attachment.filename}`}
                        onClick={() =>
                          setForm((current) => ({
                            ...current,
                            attachments: current.attachments.filter(
                              (item) => item.path !== attachment.path,
                            ),
                          }))
                        }
                      >
                        <X />
                      </Button>
                    </div>
                  ))}
                </div>
              ) : (
                <p className="text-xs text-muted-foreground">
                  单文件 ≤10 MB，总计 ≤15 MB。带附件更容易进垃圾箱，营销图片建议用正文外链。
                </p>
              )}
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
              <div className="grid gap-2">
                <Label htmlFor="batch-size">批量大小（0=关闭）</Label>
                <Input
                  id="batch-size"
                  type="number"
                  min={0}
                  max={100}
                  value={form.batch_size}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      batch_size: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label htmlFor="batch-interval">批次间隔（秒）</Label>
                <Input
                  id="batch-interval"
                  type="number"
                  min={0}
                  max={3600}
                  value={form.batch_interval}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      batch_interval: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
            </div>
            <p className="text-xs text-muted-foreground">
              每累计 N 封暂停 M 秒，0 表示不做批次暂停；提高「发送并发」会同时使用多个发件账号。
            </p>

            <label className="flex items-start gap-2 rounded-lg border border-amber-300/60 bg-amber-50/50 p-3">
              <Checkbox
                checked={form.ignore_dedupe}
                onCheckedChange={(checked) =>
                  setForm({ ...form, ignore_dedupe: checked === true })
                }
              />
              <span className="space-y-1">
                <span className="block text-sm font-medium">
                  忽略 30 天去重（允许重发最近发过的收件人）
                </span>
                <span className="block text-xs text-muted-foreground">
                  会把已发送、失败且当前不在队列中的收件人重新加入；退订、退信仍会被排除。
                </span>
              </span>
            </label>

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
        <DialogContent className="sm:max-w-5xl">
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
              {(
                [
                  { key: "all", label: `全部 ${stats.total}` },
                  { key: "sent", label: `已发送 ${stats.sent}` },
                  { key: "queued", label: `排队 ${stats.queued}` },
                  { key: "sending", label: `发送中 ${stats.sending}` },
                  { key: "failed", label: `失败 ${stats.failed}` },
                  ...(stats.aborted > 0
                    ? [{ key: "aborted" as const, label: `终止 ${stats.aborted}` }]
                    : []),
                ] as Array<{
                  key: "all" | "queued" | "sending" | "sent" | "failed" | "aborted"
                  label: string
                }>
              ).map((item) => {
                const active = jobFilter === item.key
                return (
                  <button
                    key={item.key}
                    type="button"
                    onClick={() => {
                      setJobFilter(item.key)
                      setJobPage(0)
                    }}
                    className="cursor-pointer rounded-full focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  >
                    <Badge
                      variant={
                        active
                          ? item.key === "failed"
                            ? "destructive"
                            : "default"
                          : item.key === "failed" && stats.failed > 0
                            ? "destructive"
                            : "outline"
                      }
                      className={active ? "" : "opacity-80 hover:opacity-100"}
                    >
                      {item.label}
                    </Badge>
                  </button>
                )
              })}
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
                  <TableHead>优惠券</TableHead>
                  <TableHead>IMAP</TableHead>
                  <TableHead>时间</TableHead>
                  <TableHead className="min-w-40">错误</TableHead>
                  <TableHead className="w-16 text-right">操作</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {jobs.map((job) => (
                  <TableRow key={job.id}>
                    <TableCell className="text-xs">{job.to_email}</TableCell>
                    <TableCell className="text-xs">{job.sender_email}</TableCell>
                    <TableCell>
                      <Badge
                        variant={
                          job.status === "failed"
                            ? "destructive"
                            : job.status === "sending"
                              ? "default"
                              : "outline"
                        }
                        className={
                          job.status === "sent"
                            ? "border-emerald-500/40 text-emerald-700"
                            : undefined
                        }
                      >
                        {JOB_STATUS[job.status] ?? job.status}
                      </Badge>
                    </TableCell>
                    <TableCell className="max-w-40 text-xs">
                      {job.coupon_code ? (
                        <code
                          className="block truncate rounded bg-muted px-1 py-0.5"
                          title={job.coupon_code}
                        >
                          {job.coupon_code}
                        </code>
                      ) : job.coupon_status === "failed" ? (
                        <span className="text-destructive">
                          {job.coupon_error || "创建失败"}
                        </span>
                      ) : job.coupon_rule_id > 0 ? (
                        <span className="text-muted-foreground">待创建</span>
                      ) : (
                        <span className="text-muted-foreground">—</span>
                      )}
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
                    <TableCell className="text-right">
                      {job.status === "queued" ? (
                        <Button
                          variant="ghost"
                          size="icon-sm"
                          aria-label="编辑正文"
                          onClick={() => void openEditJob(job)}
                        >
                          <Pencil />
                        </Button>
                      ) : null}
                    </TableCell>
                  </TableRow>
                ))}
                {jobs.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={8} className="py-8 text-center text-sm text-muted-foreground">
                      {jobFilter === "all"
                        ? "还没有队列，点「开始」生成。"
                        : "当前筛选状态下没有记录。"}
                    </TableCell>
                  </TableRow>
                ) : null}
              </TableBody>
            </Table>
          </div>

          {(() => {
            const filteredTotal = !stats
              ? 0
              : jobFilter === "all"
                ? stats.total
                : jobFilter === "sent"
                  ? stats.sent
                  : jobFilter === "queued"
                    ? stats.queued
                    : jobFilter === "sending"
                      ? stats.sending
                      : jobFilter === "failed"
                        ? stats.failed
                        : stats.aborted
            const totalPages = Math.max(1, Math.ceil(filteredTotal / 200))
            if (totalPages <= 1 && jobPage === 0) return null
            return (
              <div className="flex items-center justify-between text-xs text-muted-foreground">
                <span>
                  第 {jobPage + 1} / {totalPages} 页 · 共 {filteredTotal} 条
                </span>
                <div className="flex items-center gap-2">
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={jobPage === 0}
                    onClick={() => setJobPage((p) => Math.max(0, p - 1))}
                  >
                    上一页
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={jobPage + 1 >= totalPages}
                    onClick={() => setJobPage((p) => p + 1)}
                  >
                    下一页
                  </Button>
                </div>
              </div>
            )
          })()}
        </DialogContent>
      </Dialog>

      <Dialog
        open={editJob !== null}
        onOpenChange={(open) => !open && setEditJob(null)}
      >
        <DialogContent className="sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>编辑这一封邮件</DialogTitle>
            <DialogDescription>
              {editJob?.to_email} · 只影响当前排队项；发送前仍会替换
              {" {{coupon_code}}"} 等券变量。
            </DialogDescription>
          </DialogHeader>
          <div className="grid gap-3">
            <div className="grid gap-2">
              <Label htmlFor="job-subject">主题</Label>
              <Input
                id="job-subject"
                value={editSubject}
                onChange={(event) => setEditSubject(event.target.value)}
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="job-body">正文</Label>
              <Textarea
                id="job-body"
                rows={12}
                value={editBody}
                onChange={(event) => setEditBody(event.target.value)}
                className="font-mono text-xs"
              />
            </div>
            {editJob?.coupon_rule_id ? (
              <p className="text-xs text-muted-foreground">
                优惠券：{editJob.coupon_code || "待创建"} · 类型{" "}
                {COUPON_TYPE_LABEL[editJob.coupon_type] ?? editJob.coupon_type} · 面额{" "}
                {editJob.coupon_value}
              </p>
            ) : null}
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setEditJob(null)}>
              取消
            </Button>
            <Button onClick={() => void saveEditJob()} disabled={editSaving}>
              {editSaving ? <LoaderCircle className="animate-spin" /> : null}
              保存
            </Button>
          </DialogFooter>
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
