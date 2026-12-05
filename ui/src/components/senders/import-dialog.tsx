import { useEffect, useState } from "react"
import { CircleAlert, FileUp, LoaderCircle } from "lucide-react"
import { api, type ImportResult } from "@/lib/api"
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
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"

interface ImportDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  defaultPath: string
  onImported: (result: ImportResult) => void
}

export function ImportDialog({
  open,
  onOpenChange,
  defaultPath,
  onImported,
}: ImportDialogProps) {
  const [path, setPath] = useState(defaultPath)
  const [replace, setReplace] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [result, setResult] = useState<ImportResult | null>(null)

  useEffect(() => {
    if (open) {
      setPath(defaultPath)
      setReplace(false)
      setError(null)
      setResult(null)
    }
  }, [open, defaultPath])

  async function handleImport() {
    setBusy(true)
    setError(null)
    try {
      const imported = await api.importSenders(path.trim(), replace)
      setResult(imported)
      onImported(imported)
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>导入发件账号</DialogTitle>
          <DialogDescription>
            每行一个账号，格式为
            <code className="mx-1 rounded bg-muted px-1 py-0.5 text-xs">
              email----password----clientId----refreshToken
            </code>
            。密码不参与发信，仅保留作人工登录兜底。
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-4">
          <div className="grid gap-2">
            <Label htmlFor="credentials-path">凭据文件路径</Label>
            <Input
              id="credentials-path"
              value={path}
              onChange={(event) => setPath(event.target.value)}
              placeholder="C:\\path\\to\\outlook-mailboxes.txt"
              spellCheck={false}
              autoComplete="off"
            />
          </div>

          <div className="flex items-start gap-2 rounded-lg border p-3">
            <Checkbox
              id="replace-tokens"
              checked={replace}
              onCheckedChange={(checked) => setReplace(checked === true)}
            />
            <div className="grid gap-1 leading-tight">
              <Label htmlFor="replace-tokens" className="text-sm font-medium">
                覆盖已有 refresh_token
              </Label>
              <p className="text-xs text-muted-foreground">
                默认不覆盖：微软会轮换 refresh_token，用旧文件覆盖会让账号第二天失效。
                只有确认文件里的 token 更新时才勾选。
              </p>
            </div>
          </div>

          {error ? (
            <Alert variant="destructive">
              <CircleAlert />
              <AlertTitle>导入失败</AlertTitle>
              <AlertDescription>{error}</AlertDescription>
            </Alert>
          ) : null}

          {result ? (
            <div className="grid gap-3 rounded-lg border p-3">
              <div className="flex flex-wrap items-center gap-2 text-sm">
                <Badge variant="secondary">总计 {result.total}</Badge>
                <Badge>新增 {result.added}</Badge>
                <Badge variant="outline">跳过 {result.skipped}</Badge>
                {result.updated > 0 ? (
                  <Badge variant="destructive">覆盖 {result.updated}</Badge>
                ) : null}
                {result.invalid > 0 ? (
                  <Badge variant="destructive">格式错误 {result.invalid}</Badge>
                ) : null}
              </div>
              <p className="truncate text-xs text-muted-foreground">
                {result.path}
              </p>
              {result.issues.length > 0 ? (
                <Alert>
                  <FileUp />
                  <AlertTitle>以下行未导入</AlertTitle>
                  <AlertDescription>
                    <ul className="list-inside list-disc text-xs">
                      {result.issues.slice(0, 5).map((issue) => (
                        <li key={issue.line}>
                          第 {issue.line} 行：{issue.reason}
                        </li>
                      ))}
                    </ul>
                  </AlertDescription>
                </Alert>
              ) : null}
            </div>
          ) : null}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            关闭
          </Button>
          <Button onClick={handleImport} disabled={busy || !path.trim()}>
            {busy ? <LoaderCircle className="animate-spin" /> : <FileUp />}
            开始导入
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
