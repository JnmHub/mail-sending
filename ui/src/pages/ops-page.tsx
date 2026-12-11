import { useCallback, useEffect, useMemo, useState } from "react"
import {
  Calculator,
  ChevronRight,
  CircleAlert,
  Coins,
  LoaderCircle,
  Pencil,
  RefreshCw,
  Settings2,
  TrendingDown,
  TrendingUp,
  Wallet,
} from "lucide-react"
import { toast } from "sonner"
import {
  api,
  type OpsAccountView,
  type OpsReport,
  type OpsRow,
  type OpsSettings,
  type OpsTotals,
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
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"

function localDate(offsetDays = 0) {
  const date = new Date()
  date.setDate(date.getDate() + offsetDays)
  const year = date.getFullYear()
  const month = String(date.getMonth() + 1).padStart(2, "0")
  const day = String(date.getDate()).padStart(2, "0")
  return `${year}-${month}-${day}`
}

function formatTime(seconds: number) {
  if (!seconds) return "从未"
  return new Date(seconds * 1000).toLocaleString("zh-CN", { hour12: false })
}

function formatMoney(value: number | null | undefined) {
  if (value === null || value === undefined) return "—"
  return value.toFixed(2)
}

function formatPct(value: number | null | undefined) {
  if (value === null || value === undefined) return "—"
  return `${value.toFixed(2)}%`
}

function sourceLabel(source: string) {
  if (source === "manual") return "手动"
  if (source === "balance") return "余额"
  if (source === "balance_partial") return "余额(部分)"
  return "未知"
}

function Stat({
  label,
  value,
  hint,
  tone,
  icon: Icon,
}: {
  label: string
  value: string
  hint?: string
  tone?: "good" | "bad"
  icon: typeof Coins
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
        <div
          className={
            tone === "good"
              ? "text-2xl font-semibold tabular-nums text-emerald-600"
              : tone === "bad"
                ? "text-2xl font-semibold tabular-nums text-destructive"
                : "text-2xl font-semibold tabular-nums"
          }
        >
          {value}
        </div>
        {hint ? <p className="mt-1 text-xs text-muted-foreground">{hint}</p> : null}
      </CardContent>
    </Card>
  )
}

function compareProfit(totals: OpsTotals, previous: OpsTotals | null) {
  if (!previous || previous.known_rows === 0) return null
  const delta = totals.profit - previous.profit
  if (Math.abs(previous.profit) < 0.000001) return { delta, percent: null }
  return {
    delta,
    percent: (delta / Math.abs(previous.profit)) * 100,
  }
}

export function OpsPage() {
  const [settings, setSettings] = useState<OpsSettings | null>(null)
  const [connection, setConnection] = useState<Sub2ApiSettings | null>(null)
  const [report, setReport] = useState<OpsReport | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [sampling, setSampling] = useState(false)

  const [from, setFrom] = useState(localDate())
  const [to, setTo] = useState(localDate())
  const [platform, setPlatform] = useState("")
  const [accountId, setAccountId] = useState(0)
  const [includeUnknown, setIncludeUnknown] = useState(true)

  const [settingsOpen, setSettingsOpen] = useState(false)
  const [interval, setInterval] = useState("5")
  const [forceInterval, setForceInterval] = useState("15")
  const [savingSettings, setSavingSettings] = useState(false)
  const [baseUrl, setBaseUrl] = useState("")
  const [apiKey, setApiKey] = useState("")
  const [savingConnection, setSavingConnection] = useState(false)

  const [manualRow, setManualRow] = useState<OpsRow | null>(null)
  const [manualCost, setManualCost] = useState("")
  const [manualNote, setManualNote] = useState("")
  const [savingManual, setSavingManual] = useState(false)

  const [walletOpen, setWalletOpen] = useState(false)
  const [mergeTargets, setMergeTargets] = useState<Record<string, string>>({})
  const [walletBusy, setWalletBusy] = useState("")

  const loadSettings = useCallback(async () => {
    try {
      const [next, nextConnection] = await Promise.all([
        api.opsSettings(),
        api.sub2apiSettings(),
      ])
      setSettings(next)
      setConnection(nextConnection)
      setInterval(String(next.sample_interval_minutes))
      setForceInterval(String(next.force_probe_minutes ?? 15))
      setBaseUrl((current) => current || nextConnection.base_url)
    } catch {
      // 保留当前值
    }
  }, [])

  const loadReport = useCallback(async () => {
    setLoading(true)
    try {
      const next = await api.opsReport({
        from,
        to,
        platform: platform || undefined,
        account_id: accountId || undefined,
        include_unknown: includeUnknown,
      })
      setReport(next)
      setError(null)
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setLoading(false)
    }
  }, [from, to, platform, accountId, includeUnknown])

  useEffect(() => {
    void loadSettings()
  }, [loadSettings])

  useEffect(() => {
    void loadReport()
  }, [loadReport])

  const platformOptions = useMemo(() => {
    const values = new Set<string>()
    report?.accounts.forEach((account) => {
      if (account.platform) values.add(account.platform)
    })
    return [...values].sort()
  }, [report])

  const accountOptions = useMemo<OpsAccountView[]>(() => {
    if (!report) return []
    return report.accounts
      .filter((account) => !platform || account.platform === platform)
      .sort((a, b) => a.name.localeCompare(b.name))
  }, [report, platform])

  async function sampleNow() {
    setSampling(true)
    try {
      const result = await api.sampleOps()
      toast.success("采样完成", {
        description: `账号 ${result.accounts} · 钱包 ${result.wallets} · 余额 ${result.balances}/${result.unknown_balances} 未知`,
      })
      if (result.warnings.length) {
        toast.warning("部分账号需要处理", {
          description: result.warnings.slice(0, 3).join("；"),
        })
      }
      await loadSettings()
      await loadReport()
    } catch (err) {
      toast.error("采样失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setSampling(false)
    }
  }

  async function saveOpsSettings() {
    const value = Number.parseInt(interval, 10)
    if (!Number.isFinite(value) || value < 1 || value > 1440) {
      toast.error("采样间隔必须是 1–1440 分钟")
      return
    }
    const force = Number.parseInt(forceInterval, 10)
    if (!Number.isFinite(force) || force < 0 || force > 1440) {
      toast.error("主动刷新间隔必须是 0–1440 分钟")
      return
    }
    setSavingSettings(true)
    try {
      await api.saveOpsSettings({
        sample_interval_minutes: value,
        force_probe_minutes: force,
      })
      toast.success("运维设置已保存")
      await loadSettings()
    } catch (err) {
      toast.error("保存失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setSavingSettings(false)
    }
  }

  async function saveConnection() {
    if (!baseUrl.trim()) {
      toast.error("请填写 sub2api Base URL")
      return
    }
    setSavingConnection(true)
    try {
      await api.saveSub2apiSettings({
        base_url: baseUrl.trim(),
        api_key: apiKey.trim() || undefined,
      })
      setApiKey("")
      toast.success("sub2api 连接已保存")
      await loadSettings()
    } catch (err) {
      toast.error("保存连接失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setSavingConnection(false)
    }
  }

  function openManual(row: OpsRow) {
    setManualRow(row)
    setManualCost(row.upstream_cost === null ? "" : row.upstream_cost.toFixed(2))
    setManualNote(row.manual_note ?? "")
  }

  async function saveManual() {
    if (!manualRow) return
    const cost = Number.parseFloat(manualCost)
    if (!Number.isFinite(cost) || cost < 0) {
      toast.error("成本必须是大于等于 0 的数字")
      return
    }
    setSavingManual(true)
    try {
      await api.setOpsManualCost({
        account_id: manualRow.account_id,
        date: manualRow.date,
        cost,
        note: manualNote,
      })
      toast.success("成本已保存")
      setManualRow(null)
      await loadReport()
    } catch (err) {
      toast.error("保存成本失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setSavingManual(false)
    }
  }

  async function deleteManual() {
    if (!manualRow) return
    setSavingManual(true)
    try {
      await api.deleteOpsManualCost(manualRow.account_id, manualRow.date)
      toast.success("已恢复系统计算成本")
      setManualRow(null)
      await loadReport()
    } catch (err) {
      toast.error("删除失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setSavingManual(false)
    }
  }

  async function mergeWallet(source: string) {
    const target = mergeTargets[source]
    if (!target || target === source) {
      toast.error("请选择要合并到的钱包")
      return
    }
    setWalletBusy(source)
    try {
      await api.mergeOpsWallets(target, source)
      toast.success("钱包已合并")
      setMergeTargets((current) => {
        const next = { ...current }
        delete next[source]
        return next
      })
      await loadReport()
    } catch (err) {
      toast.error("合并失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setWalletBusy("")
    }
  }

  async function splitWallet(accountIdToSplit: number) {
    setWalletBusy(`a-${accountIdToSplit}`)
    try {
      await api.splitOpsWallet(accountIdToSplit)
      toast.success("已拆分为独立钱包")
      await loadReport()
    } catch (err) {
      toast.error("拆分失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setWalletBusy("")
    }
  }

  const totals = report?.totals ?? {
    user_charge: 0,
    upstream_cost: 0,
    profit: 0,
    margin: 0,
    unknown_accounts: 0,
    unknown_user_charge: 0,
    known_rows: 0,
    partial_cost: 0,
    partial_rows: 0,
  }
  const comparison = compareProfit(totals, report?.previous ?? null)
  const profitTone = totals.profit >= 0 ? "good" : "bad"
  const unsupportedCount =
    report?.rows.filter(
      (row) => row.balance === null && row.balance_status === "unsupported",
    ).length ?? 0

  return (
    <>
      <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
        <div className="flex flex-1 items-center gap-1.5 text-sm">
          <span className="text-muted-foreground">运维</span>
          <ChevronRight className="size-3.5 text-muted-foreground" />
          <span className="font-medium">利润</span>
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
          onClick={() => setSettingsOpen(true)}
        >
          <Settings2 />
          设置
        </Button>
        <Button
          size="sm"
          variant="outline"
          onClick={() => setWalletOpen(true)}
        >
          <Wallet />
          钱包
        </Button>
        <Button size="sm" onClick={() => void sampleNow()} disabled={sampling}>
          {sampling ? <LoaderCircle className="animate-spin" /> : <RefreshCw />}
          立即采样
        </Button>
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4 lg:p-6">
        {error ? (
          <Alert variant="destructive">
            <CircleAlert />
            <AlertTitle>无法读取利润数据</AlertTitle>
            <AlertDescription className="break-all">{error}</AlertDescription>
          </Alert>
        ) : null}

        {totals.unknown_user_charge > 0 ? (
          <Alert>
            <CircleAlert />
            <AlertTitle>
              还有 {totals.unknown_accounts} 个账号成本未结算
            </AlertTitle>
            <AlertDescription>
              这些账号当天扣费 {formatMoney(totals.unknown_user_charge)} 暂未计入利润。
              余额成本要等同一钱包至少两次探针（通常 5–15 分钟），等不及可以手动补录。
              {unsupportedCount > 0
                ? ` 其中 ${unsupportedCount} 个账号的上游接口不支持余额探测（余额列显示「不支持」），只能手动补录。`
                : ""}
            </AlertDescription>
          </Alert>
        ) : null}

        <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
          <Stat
            label="用户扣费"
            value={formatMoney(totals.user_charge)}
            hint={
              totals.unknown_user_charge > 0
                ? `已结算 ${totals.known_rows} 行 · 未结算 ${formatMoney(totals.unknown_user_charge)}`
                : `已结算 ${totals.known_rows} 行`
            }
            icon={Coins}
          />
          <Stat
            label="上游余额消耗"
            value={formatMoney(totals.upstream_cost)}
            hint="余额下降部分，充值不计入"
            icon={Wallet}
          />
          <Stat
            label="利润"
            value={formatMoney(totals.profit)}
            hint={
              (comparison
                ? `${comparison.delta >= 0 ? "较昨日改善" : "较昨日恶化"} ${formatMoney(Math.abs(comparison.delta))}${
                    comparison.percent === null
                      ? ""
                      : `（${comparison.percent >= 0 ? "+" : ""}${comparison.percent.toFixed(1)}%）`
                  }`
                : "暂无昨日对比") +
              (totals.unknown_user_charge > 0
                ? ` · 未含 ${totals.unknown_accounts} 个未结算账号`
                : "")
            }
            tone={profitTone}
            icon={totals.profit >= 0 ? TrendingUp : TrendingDown}
          />
          <Stat
            label="毛利率"
            value={formatPct(totals.margin)}
            hint={
              totals.unknown_accounts > 0
                ? "未结算账号不计入毛利率"
                : totals.partial_rows > 0
                  ? `其中 ${formatMoney(totals.partial_cost)} 为今日部分成本（自首次采样起）`
                  : "全部账号成本已知"
            }
            tone={totals.margin >= 0 ? "good" : "bad"}
            icon={Calculator}
          />
        </div>

        <Card className="shrink-0">
          <CardHeader>
            <div className="flex flex-col gap-3 lg:flex-row lg:items-end lg:justify-between">
              <div className="space-y-1">
                <CardTitle>筛选</CardTitle>
                <CardDescription>
                  成本来自上游余额采样；同一 site_url + 余额的账号合并为一个钱包，避免重复计算。
                </CardDescription>
              </div>
              <div className="flex flex-wrap items-end gap-2">
                <div className="grid gap-1">
                  <Label className="text-xs">从</Label>
                  <Input
                    type="date"
                    value={from}
                    onChange={(event) => setFrom(event.target.value)}
                    className="h-8 w-36"
                  />
                </div>
                <div className="grid gap-1">
                  <Label className="text-xs">到</Label>
                  <Input
                    type="date"
                    value={to}
                    onChange={(event) => setTo(event.target.value)}
                    className="h-8 w-36"
                  />
                </div>
                <div className="grid gap-1">
                  <Label className="text-xs">平台</Label>
                  <Select
                    value={platform || "all"}
                    onValueChange={(value) => {
                      setPlatform(value === "all" ? "" : value)
                      setAccountId(0)
                    }}
                  >
                    <SelectTrigger size="sm" className="w-36">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="all">全部平台</SelectItem>
                      {platformOptions.map((value) => (
                        <SelectItem key={value} value={value}>
                          {value}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="grid gap-1">
                  <Label className="text-xs">账号</Label>
                  <Select
                    value={accountId ? String(accountId) : "all"}
                    onValueChange={(value) =>
                      setAccountId(value === "all" ? 0 : Number(value))
                    }
                  >
                    <SelectTrigger size="sm" className="w-44">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="all">全部账号</SelectItem>
                      {accountOptions.map((account) => (
                        <SelectItem
                          key={account.account_id}
                          value={String(account.account_id)}
                        >
                          {account.name || `#${account.account_id}`}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <label className="flex h-8 items-center gap-2 text-xs">
                  <Checkbox
                    checked={includeUnknown}
                    onCheckedChange={(checked) =>
                      setIncludeUnknown(checked === true)
                    }
                  />
                  显示未知成本
                </label>
              </div>
            </div>
          </CardHeader>
        </Card>

        <Card className="flex min-h-0 flex-1 flex-col">
          <CardHeader className="shrink-0">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="space-y-1">
                <CardTitle className="flex items-center gap-2">
                  <Coins className="size-4" />
                  账号日利润
                  <Badge variant="secondary" className="tabular-nums">
                    {report?.rows.length ?? 0}
                  </Badge>
                </CardTitle>
                <CardDescription>
                  余额消耗按钱包汇总，再按用户扣费比例分摊到账号；手动成本优先。
                </CardDescription>
              </div>
              <p className="text-xs text-muted-foreground">
                最近采样：{formatTime(settings?.last_sample_at ?? 0)}
                {settings?.last_error ? ` · ${settings.last_error}` : ""}
              </p>
            </div>
          </CardHeader>
          <CardContent className="flex min-h-0 flex-1 flex-col gap-2">
            <div className="min-h-0 flex-1 overflow-auto rounded-md border">
              <Table containerClassName="overflow-visible" className="min-w-[1180px]">
                <TableHeader className="[&_th]:sticky [&_th]:top-0 [&_th]:z-10 [&_th]:bg-card">
                  <TableRow>
                    <TableHead>日期</TableHead>
                    <TableHead>账号</TableHead>
                    <TableHead>平台</TableHead>
                    <TableHead>钱包</TableHead>
                    <TableHead className="text-right">倍率</TableHead>
                    <TableHead className="text-right">余额</TableHead>
                    <TableHead className="text-right">用户扣费</TableHead>
                    <TableHead className="text-right">上游成本</TableHead>
                    <TableHead className="text-right">利润</TableHead>
                    <TableHead className="text-right">毛利率</TableHead>
                    <TableHead>来源</TableHead>
                    <TableHead className="w-16 text-right">操作</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {report?.rows.map((row) => (
                    <TableRow key={`${row.date}-${row.account_id}`}>
                      <TableCell className="text-xs tabular-nums">
                        {row.date}
                      </TableCell>
                      <TableCell>
                        <div className="font-medium">
                          {row.account_name || `#${row.account_id}`}
                        </div>
                        <div className="text-xs text-muted-foreground">
                          #{row.account_id}
                        </div>
                      </TableCell>
                      <TableCell>
                        <Badge variant="outline">{row.platform || "—"}</Badge>
                      </TableCell>
                      <TableCell className="max-w-44 truncate text-xs text-muted-foreground">
                        {row.wallet_label || row.wallet_key}
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {row.multiplier || "—"}
                      </TableCell>
                      <TableCell className="text-right tabular-nums text-xs">
                        {row.balance !== null
                          ? `${row.currency || ""} ${row.balance.toFixed(2)}`
                          : row.balance_status === "unsupported"
                            ? "不支持"
                            : "待采样"}
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {formatMoney(row.user_charge)}
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {row.upstream_cost === null
                          ? "待基线"
                          : formatMoney(row.upstream_cost)}
                      </TableCell>
                      <TableCell
                        className={
                          row.profit === null
                            ? "text-right tabular-nums text-muted-foreground"
                            : row.profit >= 0
                              ? "text-right tabular-nums text-emerald-600"
                              : "text-right tabular-nums text-destructive"
                        }
                      >
                        {formatMoney(row.profit)}
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {formatPct(row.margin)}
                      </TableCell>
                      <TableCell>
                        <Badge
                          variant={
                            row.cost_source === "unknown"
                              ? "destructive"
                              : row.cost_source === "manual"
                                ? "secondary"
                                : "outline"
                          }
                        >
                          {sourceLabel(row.cost_source)}
                        </Badge>
                      </TableCell>
                      <TableCell className="text-right">
                        <Button
                          variant="ghost"
                          size="icon-sm"
                          aria-label="补成本"
                          onClick={() => openManual(row)}
                        >
                          <Pencil />
                        </Button>
                      </TableCell>
                    </TableRow>
                  ))}
                  {loading && (!report || report.rows.length === 0) ? (
                    <TableRow>
                      <TableCell colSpan={12} className="py-10 text-center">
                        <LoaderCircle className="mx-auto size-5 animate-spin text-muted-foreground" />
                      </TableCell>
                    </TableRow>
                  ) : null}
                  {!loading && (!report || report.rows.length === 0) ? (
                    <TableRow>
                      <TableCell
                        colSpan={12}
                        className="py-10 text-center text-sm text-muted-foreground"
                      >
                        还没有数据。先点「立即采样」；成本要等第二次采样后才能计算。
                      </TableCell>
                    </TableRow>
                  ) : null}
                </TableBody>
              </Table>
            </div>
          </CardContent>
        </Card>
      </div>

      <Dialog open={settingsOpen} onOpenChange={setSettingsOpen}>
        <DialogContent className="sm:max-w-lg">
          <DialogHeader>
            <DialogTitle>运维设置</DialogTitle>
            <DialogDescription>
              默认每 5 分钟采样余额和倍率；同一次采样会同时更新今日用户扣费。
            </DialogDescription>
          </DialogHeader>
          <div className="grid gap-4">
            <div className="grid gap-2">
              <Label htmlFor="ops-interval">采样间隔（分钟）</Label>
              <Input
                id="ops-interval"
                type="number"
                min={1}
                max={1440}
                value={interval}
                onChange={(event) => setInterval(event.target.value)}
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="ops-force">主动刷新余额间隔（分钟）</Label>
              <Input
                id="ops-force"
                type="number"
                min={0}
                max={1440}
                value={forceInterval}
                onChange={(event) => setForceInterval(event.target.value)}
              />
              <p className="text-xs text-muted-foreground">
                sub2api 的余额探针可能几小时才更新一次。这里会主动触发过期账号的探针，
                让成本更快出来；填 0 则只读缓存。
              </p>
            </div>
            <div className="grid gap-2">
              <Label htmlFor="ops-base">sub2api Base URL</Label>
              <Input
                id="ops-base"
                value={baseUrl}
                onChange={(event) => setBaseUrl(event.target.value)}
                placeholder="https://your-sub2api.example.com"
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="ops-key">管理员 API Key</Label>
              <Input
                id="ops-key"
                type="password"
                value={apiKey}
                onChange={(event) => setApiKey(event.target.value)}
                placeholder={connection?.key_set ? "已保存，留空则不修改" : "填写管理员 API Key"}
              />
            </div>
            <p className="text-xs text-muted-foreground">
              账号 {settings?.accounts ?? 0} 个 · 钱包 {settings?.wallets ?? 0} 个 ·
              最近采样 {formatTime(settings?.last_sample_at ?? 0)}
            </p>
          </div>
          <DialogFooter className="gap-2">
            <Button variant="outline" onClick={() => void saveConnection()} disabled={savingConnection}>
              {savingConnection ? <LoaderCircle className="animate-spin" /> : null}
              保存连接
            </Button>
            <Button onClick={() => void saveOpsSettings()} disabled={savingSettings}>
              {savingSettings ? <LoaderCircle className="animate-spin" /> : null}
              保存设置
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={manualRow !== null}
        onOpenChange={(open) => !open && setManualRow(null)}
      >
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>补录上游成本</DialogTitle>
            <DialogDescription>
              {manualRow?.account_name} · {manualRow?.date}
            </DialogDescription>
          </DialogHeader>
          <div className="grid gap-3">
            <div className="grid gap-2">
              <Label htmlFor="manual-cost">当日成本（元）</Label>
              <Input
                id="manual-cost"
                type="number"
                min={0}
                step={0.01}
                value={manualCost}
                onChange={(event) => setManualCost(event.target.value)}
                placeholder="例如 40.00"
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="manual-note">备注（可选）</Label>
              <Input
                id="manual-note"
                value={manualNote}
                onChange={(event) => setManualNote(event.target.value)}
                placeholder="例如 上游余额接口不可用"
              />
            </div>
            <p className="text-xs text-muted-foreground">
              手动成本会覆盖该账号当天的系统计算成本；留空不会自动参与合计。
            </p>
          </div>
          <DialogFooter className="gap-2">
            {manualRow?.cost_source === "manual" ? (
              <Button
                variant="outline"
                onClick={() => void deleteManual()}
                disabled={savingManual}
              >
                删除手动成本
              </Button>
            ) : null}
            <Button onClick={() => void saveManual()} disabled={savingManual}>
              {savingManual ? <LoaderCircle className="animate-spin" /> : null}
              保存
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
      <Dialog open={walletOpen} onOpenChange={setWalletOpen}>
        <DialogContent className="sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>上游钱包</DialogTitle>
            <DialogDescription>
              同一站点、余额接近的账号会自动归为同一钱包，成本只计一次。判断不准时可以手动合并或拆分。
            </DialogDescription>
          </DialogHeader>
          <div className="max-h-[60vh] space-y-3 overflow-y-auto pr-1">
            {report?.wallets.map((wallet) => {
              const members = report.accounts.filter(
                (account) => account.wallet_key === wallet.wallet_key,
              )
              const others = report.wallets.filter(
                (item) => item.wallet_key !== wallet.wallet_key,
              )
              return (
                <div key={wallet.wallet_key} className="rounded-md border p-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <div className="font-medium">
                        {wallet.label || wallet.site_url || wallet.wallet_key}
                      </div>
                      <div className="text-xs text-muted-foreground">
                        {wallet.accounts} 个账号
                      </div>
                    </div>
                    <div className="flex items-center gap-2">
                      <Select
                        value={mergeTargets[wallet.wallet_key] ?? ""}
                        onValueChange={(value) =>
                          setMergeTargets((current) => ({
                            ...current,
                            [wallet.wallet_key]: value,
                          }))
                        }
                      >
                        <SelectTrigger size="sm" className="w-40">
                          <SelectValue placeholder="合并到…" />
                        </SelectTrigger>
                        <SelectContent>
                          {others.map((item) => (
                            <SelectItem key={item.wallet_key} value={item.wallet_key}>
                              {item.label || item.site_url}
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={walletBusy === wallet.wallet_key}
                        onClick={() => void mergeWallet(wallet.wallet_key)}
                      >
                        合并
                      </Button>
                    </div>
                  </div>
                  <div className="mt-2 space-y-1">
                    {members.map((account) => (
                      <div
                        key={account.account_id}
                        className="flex items-center justify-between gap-2 text-sm"
                      >
                        <span className="truncate">
                          {account.name || `#${account.account_id}`}
                          <span className="ml-2 text-xs text-muted-foreground">
                            #{account.account_id} · {account.currency || "—"} ·{" "}
                            {account.balance ?? "—"}
                          </span>
                        </span>
                        <Button
                          size="sm"
                          variant="ghost"
                          disabled={walletBusy === `a-${account.account_id}`}
                          onClick={() => void splitWallet(account.account_id)}
                        >
                          拆分
                        </Button>
                      </div>
                    ))}
                  </div>
                </div>
              )
            })}
            {!report?.wallets.length ? (
              <p className="text-sm text-muted-foreground">先采样一次。</p>
            ) : null}
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setWalletOpen(false)}>
              关闭
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
