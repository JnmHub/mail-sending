import { useCallback, useEffect, useMemo, useState } from "react"
import {
  ChevronLeft,
  ChevronRight,
  CircleAlert,
  Inbox,
  LoaderCircle,
  Search,
  Trash2,
  UserPlus,
} from "lucide-react"
import { toast } from "sonner"
import { api, type ImportResultBase, type RecipientList } from "@/lib/api"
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

const STATES: Record<string, string> = {
  pending: "待发",
  sending: "发送中",
  sent: "已发送",
  failed: "失败",
  bounced: "退信",
  unsubscribed: "已退订",
}

const PAGE_SIZE = 50

export function RecipientsPage() {
  const [data, setData] = useState<RecipientList | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [query, setQuery] = useState("")
  const [state, setState] = useState("")
  const [page, setPage] = useState(1)
  const [importOpen, setImportOpen] = useState(false)
  const [text, setText] = useState("")
  const [tags, setTags] = useState("")
  const [asUnsubscribe, setAsUnsubscribe] = useState(false)
  const [busy, setBusy] = useState(false)
  const [importError, setImportError] = useState<string | null>(null)
  const [importResult, setImportResult] = useState<ImportResultBase | null>(null)
  const [deleteId, setDeleteId] = useState<number | null>(null)

  const load = useCallback(async () => {
    setLoading(true)
    try {
      const next = await api.recipients({
        state,
        q: query.trim(),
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
  }, [state, query, page])

  useEffect(() => {
    void load()
  }, [load])

  const counts = useMemo(() => {
    const map = new Map<string, number>()
    data?.counts.forEach((item) => map.set(item.state, item.count))
    return map
  }, [data])

  async function handleImport() {
    setBusy(true)
    setImportError(null)
    setImportResult(null)
    try {
      if (asUnsubscribe) {
        const result = await api.unsubscribe(text)
        setImportResult({
          total: result.total,
          added: result.added,
          invalid: result.invalid,
          issues: [],
        })
        toast.success("已加入退订黑名单", { description: `${result.added} 个地址` })
      } else {
        const result = await api.importRecipients(text, tags)
        setImportResult(result)
        toast.success("导入完成", {
          description: `新增 ${result.added}，跳过 ${result.skipped ?? 0}`,
        })
      }
      setPage(1)
      await load()
    } catch (err) {
      setImportError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleDelete() {
    if (deleteId === null) return
    try {
      await api.deleteRecipient(deleteId)
      toast.success("已删除")
      setDeleteId(null)
      await load()
    } catch (err) {
      toast.error("删除失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    }
  }

  const totalPages = data ? Math.max(1, Math.ceil(data.total / PAGE_SIZE)) : 1

  return (
    <>
      <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
        <div className="flex flex-1 items-center gap-1.5 text-sm">
          <span className="text-muted-foreground">账号池</span>
          <ChevronRight className="size-3.5 text-muted-foreground" />
          <span className="font-medium">收件人</span>
        </div>
        <Button size="sm" onClick={() => setImportOpen(true)}>
          <UserPlus />
          导入收件人
        </Button>
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4 lg:p-6">
        {error ? (
          <Alert variant="destructive">
            <CircleAlert />
            <AlertTitle>无法读取收件人</AlertTitle>
            <AlertDescription className="break-all">{error}</AlertDescription>
          </Alert>
        ) : null}

        <div className="flex flex-wrap items-center gap-2">
          {Object.entries(STATES).map(([key, label]) => (
            <Badge key={key} variant="outline" className="gap-1.5 font-normal">
              {label}
              <span className="tabular-nums text-muted-foreground">
                {counts.get(key) ?? 0}
              </span>
            </Badge>
          ))}
          <span className="text-xs text-muted-foreground">
            共 {data?.total ?? 0} 个地址 · 全局去重
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="relative">
            <Search className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground" />
            <Input
              value={query}
              onChange={(event) => {
                setQuery(event.target.value)
                setPage(1)
              }}
              placeholder="搜索邮箱或姓名"
              className="h-8 w-56 pl-7"
            />
          </div>
          <Select
            value={state || "all"}
            onValueChange={(value) => {
              setState(value === "all" ? "" : value)
              setPage(1)
            }}
          >
            <SelectTrigger size="sm" className="w-32">
              <SelectValue placeholder="全部状态" />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="all">全部状态</SelectItem>
              {Object.entries(STATES).map(([key, label]) => (
                <SelectItem key={key} value={key}>
                  {label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <div className="ml-auto flex items-center gap-2 text-xs text-muted-foreground">
            <Button
              variant="outline"
              size="icon-sm"
              disabled={page <= 1 || loading}
              onClick={() => setPage((value) => Math.max(1, value - 1))}
              aria-label="上一页"
            >
              <ChevronLeft />
            </Button>
            {page} / {totalPages}
            <Button
              variant="outline"
              size="icon-sm"
              disabled={page >= totalPages || loading}
              onClick={() => setPage((value) => value + 1)}
              aria-label="下一页"
            >
              <ChevronRight />
            </Button>
          </div>
        </div>

        {(data?.items.length ?? 0) === 0 && !loading ? (
          <div className="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed py-16 text-center">
            <div className="flex size-12 items-center justify-center rounded-full bg-muted">
              <Inbox className="size-6 text-muted-foreground" />
            </div>
            <div className="space-y-1">
              <p className="font-medium">还没有收件人</p>
              <p className="text-sm text-muted-foreground">
                粘贴一行一个邮箱，可带姓名和标签。
              </p>
            </div>
            <Button onClick={() => setImportOpen(true)}>
              <UserPlus />
              导入收件人
            </Button>
          </div>
        ) : (
          <div className="overflow-x-auto rounded-lg border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="min-w-60">邮箱</TableHead>
                  <TableHead>姓名</TableHead>
                  <TableHead>标签</TableHead>
                  <TableHead>状态</TableHead>
                  <TableHead className="text-right">发送次数</TableHead>
                  <TableHead className="text-right">操作</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {loading && !data ? (
                  <TableRow>
                    <TableCell colSpan={6} className="py-10 text-center">
                      <LoaderCircle className="mx-auto size-5 animate-spin text-muted-foreground" />
                    </TableCell>
                  </TableRow>
                ) : (
                  data?.items.map((recipient) => (
                    <TableRow key={recipient.id}>
                      <TableCell className="font-medium">{recipient.email}</TableCell>
                      <TableCell>{recipient.name || "—"}</TableCell>
                      <TableCell>
                        {recipient.tags ? (
                          <div className="flex flex-wrap gap-1">
                            {recipient.tags.split(",").map((tag) => (
                              <Badge key={tag} variant="secondary" className="font-normal">
                                {tag}
                              </Badge>
                            ))}
                          </div>
                        ) : (
                          "—"
                        )}
                      </TableCell>
                      <TableCell>
                        <Badge variant="outline">
                          {STATES[recipient.state] ?? recipient.state}
                        </Badge>
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {recipient.send_count}
                      </TableCell>
                      <TableCell className="text-right">
                        <Button
                          variant="ghost"
                          size="icon-sm"
                          aria-label="删除"
                          onClick={() => setDeleteId(recipient.id)}
                        >
                          <Trash2 />
                        </Button>
                      </TableCell>
                    </TableRow>
                  ))
                )}
              </TableBody>
            </Table>
          </div>
        )}
      </div>

      <Dialog open={importOpen} onOpenChange={setImportOpen}>
        <DialogContent className="sm:max-w-lg">
          <DialogHeader>
            <DialogTitle>导入收件人</DialogTitle>
            <DialogDescription>
              一行一个：<code>email</code>、<code>email,name</code> 或{" "}
              <code>email,name,tags</code>。支持逗号或 Tab 分隔，自动去重。
            </DialogDescription>
          </DialogHeader>

          <div className="grid gap-4">
            <div className="grid gap-2">
              <Label htmlFor="recipient-tags">统一标签（可选）</Label>
              <Input
                id="recipient-tags"
                value={tags}
                onChange={(event) => setTags(event.target.value)}
                placeholder="vip,newsletter"
                disabled={asUnsubscribe}
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="recipient-text">地址列表</Label>
              <Textarea
                id="recipient-text"
                value={text}
                onChange={(event) => setText(event.target.value)}
                rows={8}
                className="max-h-64 resize-none font-mono text-xs"
                placeholder={"a@example.com\nb@example.com,张三\nc@example.com,李四,vip"}
              />
            </div>
            <div className="flex items-start gap-2 rounded-lg border p-3">
              <Checkbox
                id="as-unsubscribe"
                checked={asUnsubscribe}
                onCheckedChange={(checked) => setAsUnsubscribe(checked === true)}
              />
              <div className="grid gap-1 leading-tight">
                <Label htmlFor="as-unsubscribe" className="text-sm font-medium">
                  作为退订黑名单导入
                </Label>
                <p className="text-xs text-muted-foreground">
                  已存在的地址会被标记为 unsubscribed，后续不会再进入队列。
                </p>
              </div>
            </div>

            {importError ? (
              <Alert variant="destructive">
                <CircleAlert />
                <AlertTitle>导入失败</AlertTitle>
                <AlertDescription className="break-all">{importError}</AlertDescription>
              </Alert>
            ) : null}

            {importResult ? (
              <div className="flex flex-wrap items-center gap-2 rounded-lg border p-3 text-sm">
                <Badge variant="secondary">总计 {importResult.total}</Badge>
                <Badge>新增 {importResult.added}</Badge>
                {importResult.skipped !== undefined ? (
                  <Badge variant="outline">跳过 {importResult.skipped}</Badge>
                ) : null}
                {importResult.invalid > 0 ? (
                  <Badge variant="destructive">无效 {importResult.invalid}</Badge>
                ) : null}
              </div>
            ) : null}
          </div>

          <DialogFooter>
            <Button variant="outline" onClick={() => setImportOpen(false)}>
              关闭
            </Button>
            <Button onClick={handleImport} disabled={busy || !text.trim()}>
              {busy ? <LoaderCircle className="animate-spin" /> : <UserPlus />}
              导入
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={deleteId !== null} onOpenChange={(open) => !open && setDeleteId(null)}>
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>删除收件人？</DialogTitle>
            <DialogDescription>
              只删除名单记录；如果该地址已进入发送队列，会拒绝删除。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setDeleteId(null)}>
              取消
            </Button>
            <Button variant="destructive" onClick={handleDelete}>
              删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
