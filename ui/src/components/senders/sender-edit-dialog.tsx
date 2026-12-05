import { useEffect, useState } from "react"
import { CircleAlert, LoaderCircle, Save } from "lucide-react"
import { toast } from "sonner"
import { api, type Sender } from "@/lib/api"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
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
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"

interface SenderEditDialogProps {
  sender: Sender | null
  open: boolean
  onOpenChange: (open: boolean) => void
  onSaved: (sender: Sender) => void
}

export function SenderEditDialog({
  sender,
  open,
  onOpenChange,
  onSaved,
}: SenderEditDialogProps) {
  const [displayName, setDisplayName] = useState("")
  const [quota, setQuota] = useState("4")
  const [enabled, setEnabled] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    if (open && sender) {
      setDisplayName(sender.display_name)
      setQuota(String(sender.day_quota))
      setEnabled(sender.enabled)
      setError(null)
      setBusy(false)
    }
  }, [open, sender])

  async function handleSave() {
    if (!sender) return
    const parsedQuota = Number.parseInt(quota, 10)
    if (!Number.isFinite(parsedQuota) || parsedQuota < 0 || parsedQuota > 50) {
      setError("日配额必须是 0–50 的整数")
      return
    }

    setBusy(true)
    setError(null)
    try {
      const updated = await api.patchSender(sender.id, {
        display_name: displayName.trim(),
        day_quota: parsedQuota,
        enabled,
      })
      toast.success("账号已更新", { description: updated.email })
      onSaved(updated)
      onOpenChange(false)
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>编辑发件账号</DialogTitle>
          <DialogDescription className="break-all">
            {sender?.email}
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-4">
          <div className="grid gap-2">
            <Label htmlFor="display-name">发件人显示名</Label>
            <Input
              id="display-name"
              value={displayName}
              onChange={(event) => setDisplayName(event.target.value)}
              placeholder="例如：TokenAV 团队"
              maxLength={80}
              autoComplete="off"
            />
            <p className="text-xs text-muted-foreground">
              规范 §6.1：裸地址容易进垃圾箱，发信前必须设置显示名。
            </p>
          </div>

          <div className="grid gap-2">
            <Label htmlFor="day-quota">每日配额</Label>
            <Input
              id="day-quota"
              type="number"
              min={0}
              max={50}
              value={quota}
              onChange={(event) => setQuota(event.target.value)}
            />
            <p className="text-xs text-muted-foreground">
              冷启动默认 4；实测新号第 4 封可能触发限流，按账号情况调低。
            </p>
          </div>

          <div className="flex items-start gap-2 rounded-lg border p-3">
            <Checkbox
              id="sender-enabled"
              checked={enabled}
              onCheckedChange={(checked) => setEnabled(checked === true)}
            />
            <div className="grid gap-1 leading-tight">
              <Label htmlFor="sender-enabled" className="text-sm font-medium">
                启用该账号
              </Label>
              <p className="text-xs text-muted-foreground">
                停用后不参与任何发信，也不会被健康检查修改状态。
              </p>
            </div>
          </div>

          {error ? (
            <Alert variant="destructive">
              <CircleAlert />
              <AlertTitle>保存失败</AlertTitle>
              <AlertDescription className="break-all">{error}</AlertDescription>
            </Alert>
          ) : null}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            取消
          </Button>
          <Button onClick={handleSave} disabled={busy}>
            {busy ? <LoaderCircle className="animate-spin" /> : <Save />}
            保存
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
