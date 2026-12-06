import { useCallback, useEffect, useState } from "react"
import {
  ChevronRight,
  CircleAlert,
  LoaderCircle,
  Pencil,
  Plus,
  TicketPercent,
  Trash2,
} from "lucide-react"
import { toast } from "sonner"
import {
  api,
  type CouponRule,
  type CouponRuleInput,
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
import { Textarea } from "@/components/ui/textarea"

const TYPE_LABEL: Record<string, string> = {
  balance: "余额",
  concurrency: "并发额度",
  subscription: "订阅",
  invitation: "邀请额度",
}

const EMPTY_FORM: CouponRuleInput = {
  name: "",
  enabled: true,
  priority: 0,
  min_score: 0,
  max_score: 100,
  min_balance: 0,
  max_balance: 0,
  min_recharged: 0,
  max_recharged: 0,
  active_days_min: 0,
  active_days_max: 0,
  created_days_min: 0,
  created_days_max: 0,
  require_active: true,
  coupon_type: "balance",
  value: 10,
  validity_days: 0,
  group_id: null,
  expires_in_days: 30,
  message: "",
}

function conditionSummary(rule: CouponRule) {
  const parts: string[] = []
  if (rule.min_score > 0 || rule.max_score < 100) {
    parts.push(`评分 ${rule.min_score}–${rule.max_score}`)
  }
  if (rule.min_balance > 0 || rule.max_balance > 0) {
    parts.push(
      rule.max_balance > 0
        ? `余额 ${rule.min_balance}–${rule.max_balance}`
        : `余额 ≥ ${rule.min_balance}`,
    )
  }
  if (rule.min_recharged > 0 || rule.max_recharged > 0) {
    parts.push(
      rule.max_recharged > 0
        ? `充值 ${rule.min_recharged}–${rule.max_recharged}`
        : `充值 ≥ ${rule.min_recharged}`,
    )
  }
  if (rule.active_days_min > 0) {
    parts.push(`≥ ${rule.active_days_min} 天未活跃`)
  } else if (rule.active_days_max > 0) {
    parts.push(`≤ ${rule.active_days_max} 天活跃`)
  }
  if (rule.created_days_min > 0) {
    parts.push(`注册 ≥ ${rule.created_days_min} 天`)
  } else if (rule.created_days_max > 0) {
    parts.push(`注册 ≤ ${rule.created_days_max} 天`)
  }
  if (rule.require_active) parts.push("仅正常账号")
  return parts.length > 0 ? parts.join(" · ") : "全部客户"
}

function actionSummary(rule: CouponRule) {
  const base =
    rule.coupon_type === "subscription"
      ? `订阅 ${rule.validity_days} 天（分组 #${rule.group_id ?? "?"}）`
      : `${TYPE_LABEL[rule.coupon_type] ?? rule.coupon_type} ${rule.value}`
  const expires =
    rule.expires_in_days > 0
      ? ` · 兑换码 ${rule.expires_in_days} 天内有效`
      : " · 兑换码长期有效"
  return base + expires
}

export function CouponsPage() {
  const [rules, setRules] = useState<CouponRule[]>([])
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [dialogOpen, setDialogOpen] = useState(false)
  const [editing, setEditing] = useState<CouponRule | null>(null)
  const [form, setForm] = useState<CouponRuleInput>({ ...EMPTY_FORM })
  const [saving, setSaving] = useState(false)
  const [deleteTarget, setDeleteTarget] = useState<CouponRule | null>(null)
  const [deleting, setDeleting] = useState(false)

  const load = useCallback(async () => {
    setLoading(true)
    try {
      setRules(await api.couponRules())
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

  function openCreate() {
    setEditing(null)
    setForm({ ...EMPTY_FORM })
    setDialogOpen(true)
  }

  function openEdit(rule: CouponRule) {
    setEditing(rule)
    setForm({
      name: rule.name,
      enabled: rule.enabled,
      priority: rule.priority,
      min_score: rule.min_score,
      max_score: rule.max_score,
      min_balance: rule.min_balance,
      max_balance: rule.max_balance,
      min_recharged: rule.min_recharged,
      max_recharged: rule.max_recharged,
      active_days_min: rule.active_days_min,
      active_days_max: rule.active_days_max,
      created_days_min: rule.created_days_min,
      created_days_max: rule.created_days_max,
      require_active: rule.require_active,
      coupon_type: rule.coupon_type,
      value: rule.value,
      validity_days: rule.validity_days,
      group_id: rule.group_id,
      expires_in_days: rule.expires_in_days,
      message: rule.message,
    })
    setDialogOpen(true)
  }

  async function save() {
    setSaving(true)
    try {
      if (editing) {
        await api.updateCouponRule(editing.id, form)
        toast.success("规则已更新")
      } else {
        await api.createCouponRule(form)
        toast.success("规则已创建")
      }
      setDialogOpen(false)
      await load()
    } catch (err) {
      toast.error("保存规则失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setSaving(false)
    }
  }

  async function toggle(rule: CouponRule, enabled: boolean) {
    try {
      await api.updateCouponRule(rule.id, {
        name: rule.name,
        enabled,
        priority: rule.priority,
        min_score: rule.min_score,
        max_score: rule.max_score,
        min_balance: rule.min_balance,
        max_balance: rule.max_balance,
        min_recharged: rule.min_recharged,
        max_recharged: rule.max_recharged,
        active_days_min: rule.active_days_min,
        active_days_max: rule.active_days_max,
        created_days_min: rule.created_days_min,
        created_days_max: rule.created_days_max,
        require_active: rule.require_active,
        coupon_type: rule.coupon_type,
        value: rule.value,
        validity_days: rule.validity_days,
        group_id: rule.group_id,
        expires_in_days: rule.expires_in_days,
        message: rule.message,
      })
      await load()
    } catch (err) {
      toast.error("切换失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    }
  }

  async function remove() {
    if (!deleteTarget) return
    setDeleting(true)
    try {
      await api.deleteCouponRule(deleteTarget.id)
      toast.success("规则已删除")
      setDeleteTarget(null)
      await load()
    } catch (err) {
      toast.error("删除失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setDeleting(false)
    }
  }

  return (
    <>
      <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
        <div className="flex flex-1 items-center gap-1.5 text-sm">
          <span className="text-muted-foreground">账号池</span>
          <ChevronRight className="size-3.5 text-muted-foreground" />
          <span className="font-medium">优惠券规则</span>
        </div>
        <Button size="sm" onClick={openCreate}>
          <Plus />
          新建规则
        </Button>
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4 lg:p-6">
        {error ? (
          <Alert variant="destructive">
            <CircleAlert />
            <AlertTitle>无法读取优惠券规则</AlertTitle>
            <AlertDescription className="break-all">{error}</AlertDescription>
          </Alert>
        ) : null}

        <Card className="shrink-0">
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <TicketPercent className="size-4" />
              发券规则
              <Badge variant="secondary" className="tabular-nums">
                {rules.length}
              </Badge>
            </CardTitle>
            <CardDescription>
              按优先级从高到低匹配客户；命中后生成一张 sub2api 兑换码并写入邮件变量。
              真正创建发生在发信前，失败会重试且不会发送不带券的邮件。
            </CardDescription>
          </CardHeader>
          <CardContent>
            {rules.length === 0 && !loading ? (
              <div className="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed py-16 text-center">
                <div className="flex size-12 items-center justify-center rounded-full bg-muted">
                  <TicketPercent className="size-6 text-muted-foreground" />
                </div>
                <div className="space-y-1">
                  <p className="font-medium">还没有优惠券规则</p>
                  <p className="text-sm text-muted-foreground">
                    建一条「评分 ≥ 60 → 10 元余额券」的规则，然后在群发任务里勾选启用。
                  </p>
                </div>
                <Button onClick={openCreate}>
                  <Plus />
                  新建规则
                </Button>
              </div>
            ) : (
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead className="w-14">启用</TableHead>
                    <TableHead>规则</TableHead>
                    <TableHead>匹配条件</TableHead>
                    <TableHead>发券动作</TableHead>
                    <TableHead className="w-20 text-right">优先级</TableHead>
                    <TableHead className="w-24 text-right">操作</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {rules.map((rule) => (
                    <TableRow key={rule.id}>
                      <TableCell>
                        <Checkbox
                          checked={rule.enabled}
                          onCheckedChange={(checked) =>
                            void toggle(rule, checked === true)
                          }
                          aria-label={`启用 ${rule.name}`}
                        />
                      </TableCell>
                      <TableCell>
                        <div className="font-medium">{rule.name}</div>
                        <div className="text-xs text-muted-foreground">
                          {rule.message.trim() ? "自定义自动文案" : "默认自动文案"}
                        </div>
                      </TableCell>
                      <TableCell className="text-sm text-muted-foreground">
                        {conditionSummary(rule)}
                      </TableCell>
                      <TableCell className="text-sm">
                        {actionSummary(rule)}
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {rule.priority}
                      </TableCell>
                      <TableCell className="text-right">
                        <div className="flex justify-end gap-1">
                          <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label="编辑"
                            onClick={() => openEdit(rule)}
                          >
                            <Pencil />
                          </Button>
                          <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label="删除"
                            onClick={() => setDeleteTarget(rule)}
                          >
                            <Trash2 />
                          </Button>
                        </div>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            )}
          </CardContent>
        </Card>
      </div>

      <Dialog open={dialogOpen} onOpenChange={setDialogOpen}>
        <DialogContent className="sm:max-w-3xl">
          <DialogHeader>
            <DialogTitle>{editing ? "编辑优惠券规则" : "新建优惠券规则"}</DialogTitle>
            <DialogDescription>
              条件全部满足才命中；优先级高的规则先匹配。0 表示不限制。
            </DialogDescription>
          </DialogHeader>

          <div className="grid max-h-[65vh] gap-4 overflow-y-auto pr-1">
            <div className="grid gap-3 sm:grid-cols-3">
              <div className="grid gap-2 sm:col-span-2">
                <Label htmlFor="rule-name">规则名称</Label>
                <Input
                  id="rule-name"
                  value={form.name}
                  onChange={(event) =>
                    setForm({ ...form, name: event.target.value })
                  }
                  placeholder="高活跃客户回馈"
                />
              </div>
              <div className="grid gap-2">
                <Label htmlFor="rule-priority">优先级</Label>
                <Input
                  id="rule-priority"
                  type="number"
                  value={form.priority}
                  onChange={(event) =>
                    setForm({ ...form, priority: Number(event.target.value) || 0 })
                  }
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-4 rounded-lg border p-3">
              <label className="flex items-center gap-2 text-sm">
                <Checkbox
                  checked={form.enabled}
                  onCheckedChange={(checked) =>
                    setForm({ ...form, enabled: checked === true })
                  }
                />
                启用规则
              </label>
              <label className="flex items-center gap-2 text-sm">
                <Checkbox
                  checked={form.require_active}
                  onCheckedChange={(checked) =>
                    setForm({ ...form, require_active: checked === true })
                  }
                />
                仅匹配正常账号
              </label>
            </div>

            <div className="grid gap-3 sm:grid-cols-4">
              <div className="grid gap-2">
                <Label>最低评分</Label>
                <Input
                  type="number"
                  min={0}
                  max={100}
                  value={form.min_score}
                  onChange={(event) =>
                    setForm({ ...form, min_score: Number(event.target.value) || 0 })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label>最高评分</Label>
                <Input
                  type="number"
                  min={0}
                  max={100}
                  value={form.max_score}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      max_score: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label>最低余额</Label>
                <Input
                  type="number"
                  min={0}
                  step={0.01}
                  value={form.min_balance}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      min_balance: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label>最高余额（0 不限）</Label>
                <Input
                  type="number"
                  min={0}
                  step={0.01}
                  value={form.max_balance}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      max_balance: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label>最低累计充值</Label>
                <Input
                  type="number"
                  min={0}
                  step={0.01}
                  value={form.min_recharged}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      min_recharged: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label>最高累计充值（0 不限）</Label>
                <Input
                  type="number"
                  min={0}
                  step={0.01}
                  value={form.max_recharged}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      max_recharged: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label>至少 N 天未活跃</Label>
                <Input
                  type="number"
                  min={0}
                  value={form.active_days_min}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      active_days_min: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label>最多 N 天未活跃（0 不限）</Label>
                <Input
                  type="number"
                  min={0}
                  value={form.active_days_max}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      active_days_max: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label>注册至少 N 天</Label>
                <Input
                  type="number"
                  min={0}
                  value={form.created_days_min}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      created_days_min: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
              <div className="grid gap-2">
                <Label>注册最多 N 天（0 不限）</Label>
                <Input
                  type="number"
                  min={0}
                  value={form.created_days_max}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      created_days_max: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
            </div>

            <div className="grid gap-3 sm:grid-cols-4">
              <div className="grid gap-2">
                <Label>优惠券类型</Label>
                <Select
                  value={form.coupon_type}
                  onValueChange={(value) =>
                    setForm({ ...form, coupon_type: value })
                  }
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="balance">余额</SelectItem>
                    <SelectItem value="concurrency">并发额度</SelectItem>
                    <SelectItem value="subscription">订阅</SelectItem>
                    <SelectItem value="invitation">邀请额度</SelectItem>
                  </SelectContent>
                </Select>
              </div>
              {form.coupon_type === "subscription" ? (
                <>
                  <div className="grid gap-2">
                    <Label>订阅分组 ID</Label>
                    <Input
                      type="number"
                      min={1}
                      value={form.group_id ?? ""}
                      onChange={(event) =>
                        setForm({
                          ...form,
                          group_id: Number(event.target.value) || null,
                        })
                      }
                    />
                  </div>
                  <div className="grid gap-2">
                    <Label>订阅天数</Label>
                    <Input
                      type="number"
                      min={1}
                      value={form.validity_days}
                      onChange={(event) =>
                        setForm({
                          ...form,
                          validity_days: Number(event.target.value) || 0,
                        })
                      }
                    />
                  </div>
                </>
              ) : (
                <div className="grid gap-2">
                  <Label>券面额</Label>
                  <Input
                    type="number"
                    min={0}
                    step={0.01}
                    value={form.value}
                    onChange={(event) =>
                      setForm({ ...form, value: Number(event.target.value) || 0 })
                    }
                  />
                </div>
              )}
              <div className="grid gap-2">
                <Label>兑换码有效期（天）</Label>
                <Input
                  type="number"
                  min={0}
                  max={3650}
                  value={form.expires_in_days}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      expires_in_days: Number(event.target.value) || 0,
                    })
                  }
                />
              </div>
            </div>

            <div className="grid gap-2">
              <Label htmlFor="rule-message">自动文案（可选）</Label>
              <Textarea
                id="rule-message"
                rows={3}
                value={form.message}
                onChange={(event) =>
                  setForm({ ...form, message: event.target.value })
                }
                placeholder="留空则按客户分层自动生成。可用 {{name}} {{coupon_value}} {{balance}} 等变量。"
              />
              <p className="text-xs text-muted-foreground">
                这段文字会替换模板里的 {"{{auto_message}}"}；变量在生成队列时渲染，兑换码在发信前替换。
              </p>
            </div>
          </div>

          <DialogFooter>
            <Button variant="outline" onClick={() => setDialogOpen(false)}>
              取消
            </Button>
            <Button onClick={() => void save()} disabled={saving}>
              {saving ? <LoaderCircle className="animate-spin" /> : null}
              保存
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={deleteTarget !== null}
        onOpenChange={(open) => !open && setDeleteTarget(null)}
      >
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>删除规则？</DialogTitle>
            <DialogDescription>
              将删除「{deleteTarget?.name}」。已生成的队列不受影响，但之后的任务不再命中该规则。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setDeleteTarget(null)}>
              取消
            </Button>
            <Button
              variant="destructive"
              disabled={deleting}
              onClick={() => void remove()}
            >
              删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
