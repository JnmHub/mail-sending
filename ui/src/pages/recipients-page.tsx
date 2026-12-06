import { useCallback, useEffect, useMemo, useState } from "react"
import {
  ChevronLeft,
  ChevronRight,
  CircleAlert,
  Copy,
  FolderPlus,
  Inbox,
  LoaderCircle,
  Pencil,
  Search,
  Trash2,
  UserPlus,
  X,
} from "lucide-react"
import { toast } from "sonner"
import {
  api,
  type Group,
  type ImportResultBase,
  type RecipientList,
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
  const [groups, setGroups] = useState<Group[]>([])
  const [activeGroup, setActiveGroup] = useState(0)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [query, setQuery] = useState("")
  const [state, setState] = useState("")
  const [page, setPage] = useState(1)
  const [importOpen, setImportOpen] = useState(false)
  const [text, setText] = useState("")
  const [path, setPath] = useState("")
  const [tags, setTags] = useState("")
  const [groupTarget, setGroupTarget] = useState(0)
  const [asUnsubscribe, setAsUnsubscribe] = useState(false)
  const [busy, setBusy] = useState(false)
  const [importError, setImportError] = useState<string | null>(null)
  const [importResult, setImportResult] = useState<ImportResultBase | null>(null)
  const [deleteId, setDeleteId] = useState<number | null>(null)
  const [groupDialog, setGroupDialog] = useState<"create" | "rename" | null>(null)
  const [groupName, setGroupName] = useState("")
  const [deleteGroupTarget, setDeleteGroupTarget] = useState<Group | null>(null)
  const [selected, setSelected] = useState<Set<number>>(new Set())
  const [bulkGroupOpen, setBulkGroupOpen] = useState(false)
  const [bulkGroupTarget, setBulkGroupTarget] = useState(0)
  const [bulkDeleteOpen, setBulkDeleteOpen] = useState(false)
  const [bulkBusy, setBulkBusy] = useState(false)

  const loadGroups = useCallback(async () => {
    try {
      setGroups(await api.groups())
    } catch {
      // 保留旧分组
    }
  }, [])

  useEffect(() => {
    void loadGroups()
  }, [loadGroups])

  const load = useCallback(async () => {
    setLoading(true)
    try {
      const next = await api.recipients({
        group_id: activeGroup || undefined,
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
  }, [activeGroup, state, query, page])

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
        const result = await api.importRecipients({
          path: path.trim() || undefined,
          text: (path.trim() ? "" : text) || undefined,
          tags,
          group_id: groupTarget || activeGroup || undefined,
        })
        setImportResult(result)
        toast.success("导入完成", {
          description: `新增 ${result.added}，已存在 ${result.skipped ?? 0}，分组新增 ${result.group_added ?? 0}`,
        })
        await loadGroups()
      }
      setPage(1)
      await load()
    } catch (err) {
      setImportError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  function openImport() {
    setText("")
    setPath("")
    setTags("")
    setAsUnsubscribe(false)
    setImportError(null)
    setImportResult(null)
    setGroupTarget(activeGroup || groups[0]?.id || 0)
    setImportOpen(true)
  }

  function openCreateGroup() {
    setGroupName("")
    setGroupDialog("create")
  }

  function openRenameGroup() {
    const current = groups.find((group) => group.id === activeGroup)
    setGroupName(current?.name ?? "")
    setGroupDialog("rename")
  }

  async function saveGroup() {
    const name = groupName.trim()
    if (!name) return
    try {
      if (groupDialog === "create") {
        const group = await api.createGroup(name)
        setActiveGroup(group.id)
        toast.success("分组已创建", { description: name })
      } else {
        await api.renameGroup(activeGroup, name)
        toast.success("分组已重命名")
      }
      setGroupDialog(null)
      await loadGroups()
      setPage(1)
    } catch (err) {
      toast.error("保存分组失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    }
  }

  async function duplicateActiveGroup() {
    if (!activeGroup) return
    try {
      const group = await api.duplicateGroup(activeGroup)
      setActiveGroup(group.id)
      toast.success("分组已复制", {
        description: `${group.name} · ${group.count} 个收件人`,
      })
      await loadGroups()
      setPage(1)
    } catch (err) {
      toast.error("复制分组失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    }
  }

  async function handleDeleteGroup() {
    if (!deleteGroupTarget) return
    try {
      await api.deleteGroup(deleteGroupTarget.id)
      toast.success("分组已删除")
      if (activeGroup === deleteGroupTarget.id) setActiveGroup(0)
      setDeleteGroupTarget(null)
      await loadGroups()
      await load()
    } catch (err) {
      toast.error("删除分组失败", {
        description: err instanceof Error ? err.message : String(err),
      })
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

  const visibleItems = data?.items ?? []
  const allSelected =
    visibleItems.length > 0 &&
    visibleItems.every((recipient) => selected.has(recipient.id))
  const someSelected = visibleItems.some((recipient) => selected.has(recipient.id))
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
      if (checked) visibleItems.forEach((item) => next.add(item.id))
      else visibleItems.forEach((item) => next.delete(item.id))
      return next
    })
  }

  async function runBulk(action: string, groupId?: number) {
    if (selected.size === 0) return
    setBulkBusy(true)
    try {
      const result = await api.bulkRecipients(
        [...selected],
        action,
        groupId,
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
      setSelected(new Set())
      await load()
      await loadGroups()
    } catch (err) {
      toast.error("批量操作失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    } finally {
      setBulkBusy(false)
    }
  }

  async function copySelectedEmails() {
    const emails = visibleItems
      .filter((item) => selected.has(item.id))
      .map((item) => item.email)
    if (emails.length === 0) return
    try {
      await navigator.clipboard.writeText(emails.join("\n"))
      toast.success(`已复制 ${emails.length} 个邮箱`)
    } catch {
      toast.error("复制失败")
    }
  }

  return (
    <>
      <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
        <div className="flex flex-1 items-center gap-1.5 text-sm">
          <span className="text-muted-foreground">账号池</span>
          <ChevronRight className="size-3.5 text-muted-foreground" />
          <span className="font-medium">收件人</span>
        </div>
        <Button size="sm" onClick={openImport}>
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
          <Select
            value={String(activeGroup)}
            onValueChange={(value) => {
              setActiveGroup(Number(value))
              setPage(1)
            }}
          >
            <SelectTrigger size="sm" className="w-64">
              <SelectValue placeholder="选择分组" />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="0">全部收件人</SelectItem>
              {groups.map((group) => (
                <SelectItem key={group.id} value={String(group.id)}>
                  {group.name}（{group.count}）
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Button variant="outline" size="sm" onClick={openCreateGroup}>
            <FolderPlus />
            新建分组
          </Button>
          {activeGroup > 0 ? (
            <>
              <Button
                variant="outline"
                size="sm"
                onClick={() => void duplicateActiveGroup()}
              >
                <Copy />
                复制分组
              </Button>
              <Button variant="outline" size="sm" onClick={openRenameGroup}>
                <Pencil />
                重命名
              </Button>
              <Button
                variant="outline"
                size="sm"
                onClick={() =>
                  setDeleteGroupTarget(
                    groups.find((group) => group.id === activeGroup) ?? null,
                  )
                }
              >
                <Trash2 />
                删除分组
              </Button>
            </>
          ) : null}
        </div>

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

        {selected.size > 0 ? (
          <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-muted/40 px-3 py-2">
            <span className="text-sm">
              已选 <span className="font-semibold tabular-nums">{selected.size}</span> 个收件人
            </span>
            <div className="ml-auto flex flex-wrap items-center gap-1.5">
              <Button
                size="sm"
                variant="outline"
                disabled={bulkBusy || groups.length === 0}
                onClick={() => {
                  setBulkGroupTarget(groups[0]?.id ?? 0)
                  setBulkGroupOpen(true)
                }}
              >
                <FolderPlus />
                加入分组
              </Button>
              {activeGroup > 0 ? (
                <Button
                  size="sm"
                  variant="outline"
                  disabled={bulkBusy}
                  onClick={() => void runBulk("remove_group", activeGroup)}
                >
                  移出当前分组
                </Button>
              ) : null}
              <Button
                size="sm"
                variant="outline"
                disabled={bulkBusy}
                onClick={() => void runBulk("unsubscribe")}
              >
                退订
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
                variant="destructive"
                disabled={bulkBusy}
                onClick={() => setBulkDeleteOpen(true)}
              >
                <Trash2 />
                删除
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
            <Button onClick={openImport}>
              <UserPlus />
              导入收件人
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
                    <TableCell colSpan={7} className="py-10 text-center">
                      <LoaderCircle className="mx-auto size-5 animate-spin text-muted-foreground" />
                    </TableCell>
                  </TableRow>
                ) : (
                  data?.items.map((recipient) => (
                    <TableRow key={recipient.id}>
                      <TableCell>
                        <Checkbox
                          checked={selected.has(recipient.id)}
                          onCheckedChange={() => toggleOne(recipient.id)}
                          aria-label={`选择 ${recipient.email}`}
                        />
                      </TableCell>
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
        <DialogContent className="sm:max-w-xl">
          <DialogHeader>
            <DialogTitle>导入收件人</DialogTitle>
            <DialogDescription>
              支持 Excel（.xlsx/.xls）、CSV/TXT 文件，或直接粘贴。文本一行一个：
              <code>email</code>、<code>email,name</code> 或{" "}
              <code>email,name,tags</code>。自动去重。
            </DialogDescription>
          </DialogHeader>

          <div className="grid gap-4">
            <div className="grid gap-2">
              <Label>导入到分组</Label>
              <Select
                value={String(groupTarget || groups[0]?.id || 0)}
                onValueChange={(value) => setGroupTarget(Number(value))}
                disabled={asUnsubscribe}
              >
                <SelectTrigger>
                  <SelectValue placeholder="选择分组" />
                </SelectTrigger>
                <SelectContent>
                  {groups.map((group) => (
                    <SelectItem key={group.id} value={String(group.id)}>
                      {group.name}（{group.count}）
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              {groups.length === 0 ? (
                <p className="text-xs text-destructive">请先创建一个分组</p>
              ) : null}
            </div>

            <div className="grid gap-2">
              <Label htmlFor="recipient-path">文件路径（.xlsx / .csv / .txt）</Label>
              <Input
                id="recipient-path"
                value={path}
                onChange={(event) => setPath(event.target.value)}
                placeholder="C:\Users\...\主站用户7天活跃统计.xlsx"
                spellCheck={false}
                autoComplete="off"
                disabled={asUnsubscribe}
              />
              <p className="text-xs text-muted-foreground">
                Excel 会自动找「邮箱」列；找不到表头时选有效邮箱最多的列。填了路径就忽略下面的粘贴内容。
              </p>
            </div>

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
              <Label htmlFor="recipient-text">或粘贴地址列表</Label>
              <Textarea
                id="recipient-text"
                value={text}
                onChange={(event) => setText(event.target.value)}
                rows={7}
                className="max-h-56 resize-none font-mono text-xs"
                placeholder={"a@example.com\nb@example.com,张三\nc@example.com,李四,vip"}
                disabled={!asUnsubscribe && path.trim().length > 0}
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
                  <Badge variant="outline">已存在 {importResult.skipped}</Badge>
                ) : null}
                {importResult.group_added !== undefined ? (
                  <Badge variant="outline">入组 {importResult.group_added}</Badge>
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
            <Button
              onClick={handleImport}
              disabled={
                busy ||
                (asUnsubscribe ? !text.trim() : !text.trim() && !path.trim()) ||
                (!asUnsubscribe && groups.length === 0)
              }
            >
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

      <Dialog
        open={groupDialog !== null}
        onOpenChange={(open) => !open && setGroupDialog(null)}
      >
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>
              {groupDialog === "create" ? "新建分组" : "重命名分组"}
            </DialogTitle>
            <DialogDescription>
              分组只保存成员关系，同一个收件人可以属于多个分组。
            </DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="group-name">分组名称</Label>
            <Input
              id="group-name"
              value={groupName}
              onChange={(event) => setGroupName(event.target.value)}
              placeholder="例如：主站活跃用户"
              maxLength={40}
              autoFocus
            />
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setGroupDialog(null)}>
              取消
            </Button>
            <Button onClick={() => void saveGroup()} disabled={!groupName.trim()}>
              {groupDialog === "create" ? "创建" : "保存"}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={deleteGroupTarget !== null}
        onOpenChange={(open) => !open && setDeleteGroupTarget(null)}
      >
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>删除分组？</DialogTitle>
            <DialogDescription>
              {deleteGroupTarget?.name}：只删除分组和成员关系，不删除收件人本身。
              被群发任务引用的分组会被拒绝删除。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setDeleteGroupTarget(null)}>
              取消
            </Button>
            <Button variant="destructive" onClick={() => void handleDeleteGroup()}>
              删除分组
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
      <Dialog open={bulkGroupOpen} onOpenChange={setBulkGroupOpen}>
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>加入分组</DialogTitle>
            <DialogDescription>
              把选中的 {selected.size} 个收件人加入目标分组；已存在的成员会跳过。
            </DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label>目标分组</Label>
            <Select
              value={bulkGroupTarget ? String(bulkGroupTarget) : ""}
              onValueChange={(value) => setBulkGroupTarget(Number(value))}
            >
              <SelectTrigger>
                <SelectValue placeholder="选择分组" />
              </SelectTrigger>
              <SelectContent>
                {groups.map((group) => (
                  <SelectItem key={group.id} value={String(group.id)}>
                    {group.name}（{group.count}）
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setBulkGroupOpen(false)}>
              取消
            </Button>
            <Button
              disabled={bulkBusy || !bulkGroupTarget}
              onClick={async () => {
                await runBulk("add_group", bulkGroupTarget)
                setBulkGroupOpen(false)
              }}
            >
              加入
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={bulkDeleteOpen} onOpenChange={setBulkDeleteOpen}>
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>批量删除收件人？</DialogTitle>
            <DialogDescription>
              将删除选中的 {selected.size} 个收件人；已在发送队列中的会被拒绝，并在结果里列出。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setBulkDeleteOpen(false)}>
              取消
            </Button>
            <Button
              variant="destructive"
              disabled={bulkBusy}
              onClick={async () => {
                await runBulk("delete")
                setBulkDeleteOpen(false)
              }}
            >
              删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
