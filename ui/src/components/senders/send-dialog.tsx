import { useEffect, useState } from "react"
import {
  CircleAlert,
  CircleCheck,
  LoaderCircle,
  Send,
  TriangleAlert,
} from "lucide-react"
import { toast } from "sonner"
import { api, type Sender, type TestSendResult } from "@/lib/api"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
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
import { Textarea } from "@/components/ui/textarea"

const DEFAULT_BODY =
  "你好，这是一封来自账号池的通道检查邮件。收到即说明 SMTP 发信、显示名和主题编码都正常。此邮件由本地程序发出，无需回复。"

interface SenderSendDialogProps {
  sender: Sender | null
  open: boolean
  onOpenChange: (open: boolean) => void
  onSent: (result: TestSendResult) => void
}

export function SenderSendDialog({
  sender,
  open,
  onOpenChange,
  onSent,
}: SenderSendDialogProps) {
  const [to, setTo] = useState("")
  const [displayName, setDisplayName] = useState("")
  const [subject, setSubject] = useState("邮件通道检查")
  const [text, setText] = useState(DEFAULT_BODY)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [warnings, setWarnings] = useState<string[]>([])
  const [result, setResult] = useState<TestSendResult | null>(null)

  useEffect(() => {
    if (open && sender) {
      setTo(sender.email)
      setDisplayName(sender.display_name)
      setSubject("邮件通道检查")
      setText(DEFAULT_BODY)
      setBusy(false)
      setError(null)
      setWarnings([])
      setResult(null)
    }
  }, [open, sender])

  async function handleSend() {
    if (!sender) return
    setBusy(true)
    setError(null)
    setResult(null)
    setWarnings([])
    try {
      const response = await api.testSend(sender.id, {
        to: to.trim(),
        subject: subject.trim(),
        text: text.trim(),
        display_name: displayName.trim() || undefined,
      })
      if (response.ok) {
        setResult(response)
        setWarnings(response.warnings ?? [])
        toast.success("已发出", {
          description: response.message_id
            ? `Message-ID ${response.message_id}`
            : "SMTP 返回 250",
        })
        onSent(response)
      } else {
        const detail = [response.error, response.detail]
          .filter(Boolean)
          .join("：")
        setError(detail || "发送失败")
        setWarnings(response.warnings ?? [])
        toast.error("发送失败", { description: detail })
      }
    } catch (err) {
      const detail = err instanceof Error ? err.message : String(err)
      setError(detail)
      toast.error("发送请求失败", { description: detail })
    } finally {
      setBusy(false)
    }
  }

  const quotaLeft = sender
    ? Math.max(0, sender.day_quota - sender.sent_today)
    : 0

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>测试发信</DialogTitle>
          <DialogDescription className="break-all">
            从 {sender?.email} 发出一封真实邮件。默认收件人是账号自己，避免打扰他人。
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-4">
          <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-muted/40 px-3 py-2 text-xs text-muted-foreground">
            <span>今日已发 {sender?.sent_today ?? 0} / {sender?.day_quota ?? 0}</span>
            <span>·</span>
            <span>本账号剩余 {quotaLeft} 封</span>
            <span>·</span>
            <span>一封只有一个收件人（To，无 CC/BCC）</span>
          </div>

          <div className="grid gap-2 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label htmlFor="send-to">收件人</Label>
              <Input
                id="send-to"
                type="email"
                value={to}
                onChange={(event) => setTo(event.target.value)}
                placeholder="you@example.com"
                autoComplete="off"
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="send-name">发件人显示名</Label>
              <Input
                id="send-name"
                value={displayName}
                onChange={(event) => setDisplayName(event.target.value)}
                placeholder="例如：TokenAV 团队"
                maxLength={80}
                autoComplete="off"
              />
            </div>
          </div>

          <div className="grid gap-2">
            <Label htmlFor="send-subject">主题</Label>
            <Input
              id="send-subject"
              value={subject}
              onChange={(event) => setSubject(event.target.value)}
              maxLength={300}
              autoComplete="off"
            />
          </div>

          <div className="grid gap-2">
            <Label htmlFor="send-text">正文（纯文本）</Label>
            <Textarea
              id="send-text"
              value={text}
              onChange={(event) => setText(event.target.value)}
              rows={8}
              className="max-h-64 resize-none"
            />
            <p className="text-xs text-muted-foreground">
              规范 §6.1：主题和正文不要出现「测试 / test / 验证码」，否则容易被判为垃圾邮件。
            </p>
          </div>

          {warnings.length > 0 ? (
            <Alert>
              <TriangleAlert />
              <AlertTitle>内容提醒</AlertTitle>
              <AlertDescription>
                <ul className="list-inside list-disc text-xs">
                  {warnings.map((warning) => (
                    <li key={warning}>{warning}</li>
                  ))}
                </ul>
              </AlertDescription>
            </Alert>
          ) : null}

          {error ? (
            <Alert variant="destructive">
              <CircleAlert />
              <AlertTitle>发送失败</AlertTitle>
              <AlertDescription className="break-all">{error}</AlertDescription>
            </Alert>
          ) : null}

          {result?.ok ? (
            <Alert>
              <CircleCheck />
              <AlertTitle>SMTP 已接收</AlertTitle>
              <AlertDescription className="break-all text-xs">
                {result.message_id}
                {typeof result.sent_today === "number"
                  ? ` · 今日 ${result.sent_today}/${result.day_quota}`
                  : ""}
              </AlertDescription>
            </Alert>
          ) : null}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            关闭
          </Button>
          <Button
            onClick={handleSend}
            disabled={busy || !to.trim() || !subject.trim() || !text.trim()}
          >
            {busy ? <LoaderCircle className="animate-spin" /> : <Send />}
            发送
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
