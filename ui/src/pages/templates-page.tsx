import { useCallback, useEffect, useState } from "react"
import {
  ChevronRight,
  CircleAlert,
  Copy,
  Eye,
  FileText,
  LoaderCircle,
  Pencil,
  Plus,
  Save,
  Trash2,
  X,
} from "lucide-react"
import { toast } from "sonner"
import {
  api,
  type Template,
  type TemplateInput,
  type TemplatePreview,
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

const EMPTY: TemplateInput = {
  name: "",
  display_name: "",
  format: "text",
  subject: "",
  body: "",
}

export function TemplatesPage() {
  const [templates, setTemplates] = useState<Template[]>([])
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [editorOpen, setEditorOpen] = useState(false)
  const [editing, setEditing] = useState<Template | null>(null)
  const [form, setForm] = useState<TemplateInput>(EMPTY)
  const [saveError, setSaveError] = useState<string | null>(null)
  const [saving, setSaving] = useState(false)
  const [preview, setPreview] = useState<TemplatePreview | null>(null)
  const [previewOpen, setPreviewOpen] = useState(false)
  const [previewLoading, setPreviewLoading] = useState(false)
  const [deleteTarget, setDeleteTarget] = useState<Template | null>(null)
  const [selected, setSelected] = useState<Set<number>>(new Set())
  const [bulkDeleteOpen, setBulkDeleteOpen] = useState(false)
  const [bulkBusy, setBulkBusy] = useState(false)

  const load = useCallback(async () => {
    setLoading(true)
    try {
      setTemplates(await api.templates())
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
    setForm(EMPTY)
    setSaveError(null)
    setEditorOpen(true)
  }

  function openEdit(template: Template) {
    setEditing(template)
    setForm({
      name: template.name,
      display_name: template.display_name,
      format: template.format === "html" ? "html" : "text",
      subject: template.subject,
      body: template.body,
    })
    setSaveError(null)
    setEditorOpen(true)
  }

  async function handleSave() {
    setSaving(true)
    setSaveError(null)
    try {
      if (editing) {
        await api.updateTemplate(editing.id, form)
        toast.success("模板已更新")
      } else {
        await api.createTemplate(form)
        toast.success("模板已创建")
      }
      setEditorOpen(false)
      await load()
    } catch (err) {
      setSaveError(err instanceof Error ? err.message : String(err))
    } finally {
      setSaving(false)
    }
  }

  async function handleDuplicate(template: Template) {
    try {
      const copy = await api.duplicateTemplate(template.id)
      toast.success("已复制", { description: copy.name })
      await load()
    } catch (err) {
      toast.error("复制失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    }
  }

  async function handlePreview(template: Template) {
    setPreviewOpen(true)
    setPreview(null)
    setPreviewLoading(true)
    try {
      setPreview(await api.previewTemplate(template.id))
    } catch (err) {
      toast.error("预览失败", {
        description: err instanceof Error ? err.message : String(err),
      })
      setPreviewOpen(false)
    } finally {
      setPreviewLoading(false)
    }
  }

  async function handleDelete() {
    if (!deleteTarget) return
    try {
      await api.deleteTemplate(deleteTarget.id)
      toast.success("模板已删除")
      setDeleteTarget(null)
      await load()
    } catch (err) {
      toast.error("删除失败", {
        description: err instanceof Error ? err.message : String(err),
      })
    }
  }

  const allSelected =
    templates.length > 0 && templates.every((template) => selected.has(template.id))
  const someSelected = templates.some((template) => selected.has(template.id))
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
      if (checked) templates.forEach((template) => next.add(template.id))
      else templates.forEach((template) => next.delete(template.id))
      return next
    })
  }

  async function runBulk(action: string) {
    if (selected.size === 0) return
    setBulkBusy(true)
    try {
      const result = await api.bulkTemplates([...selected], action)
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

  return (
    <>
      <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
        <div className="flex flex-1 items-center gap-1.5 text-sm">
          <span className="text-muted-foreground">账号池</span>
          <ChevronRight className="size-3.5 text-muted-foreground" />
          <span className="font-medium">发件模板</span>
        </div>
        <Button size="sm" onClick={openCreate}>
          <Plus />
          新建模板
        </Button>
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4 lg:p-6">
        {error ? (
          <Alert variant="destructive">
            <CircleAlert />
            <AlertTitle>无法读取模板</AlertTitle>
            <AlertDescription className="break-all">{error}</AlertDescription>
          </Alert>
        ) : null}

        <div className="flex flex-wrap items-center gap-x-1 gap-y-1 text-xs text-muted-foreground">
          <FileText className="size-3.5" />
          模板固定一个发件人显示名；正文支持
          <code className="rounded bg-muted px-1">{"{{email}}"}</code>
          <code className="rounded bg-muted px-1">{"{{name}}"}</code>
          <code className="rounded bg-muted px-1">{"{{sender_name}}"}</code>
          <code className="rounded bg-muted px-1">{"{{date}}"}</code>
          <code className="rounded bg-muted px-1">{"{{coupon_code}}"}</code>
          <code className="rounded bg-muted px-1">{"{{auto_message}}"}</code>
        </div>

        {selected.size > 0 ? (
          <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-muted/40 px-3 py-2">
            <span className="text-sm">
              已选 <span className="font-semibold tabular-nums">{selected.size}</span> 个模板
            </span>
            <div className="ml-auto flex flex-wrap items-center gap-1.5">
              <Button
                size="sm"
                variant="outline"
                disabled={bulkBusy}
                onClick={() => void runBulk("duplicate")}
              >
                <Copy />
                批量复制
              </Button>
              <Button
                size="sm"
                variant="destructive"
                disabled={bulkBusy}
                onClick={() => setBulkDeleteOpen(true)}
              >
                <Trash2 />
                批量删除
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

        {templates.length === 0 && !loading ? (
          <div className="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed py-16 text-center">
            <FileText className="size-8 text-muted-foreground" />
            <p className="font-medium">还没有模板</p>
            <Button onClick={openCreate}>
              <Plus />
              新建模板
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
                  <TableHead className="min-w-56">名称</TableHead>
                  <TableHead>发件人显示名</TableHead>
                  <TableHead>格式</TableHead>
                  <TableHead className="min-w-64">主题</TableHead>
                  <TableHead className="text-right">操作</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {loading && templates.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={6} className="py-10 text-center">
                      <LoaderCircle className="mx-auto size-5 animate-spin text-muted-foreground" />
                    </TableCell>
                  </TableRow>
                ) : (
                  templates.map((template) => (
                    <TableRow key={template.id}>
                      <TableCell>
                        <Checkbox
                          checked={selected.has(template.id)}
                          onCheckedChange={() => toggleOne(template.id)}
                          aria-label={`选择 ${template.name}`}
                        />
                      </TableCell>
                      <TableCell>
                        <div className="flex flex-col gap-0.5">
                          <span className="font-medium">{template.name}</span>
                          <span className="text-xs text-muted-foreground">
                            {template.variables || "无变量"}
                          </span>
                        </div>
                      </TableCell>
                      <TableCell>{template.display_name}</TableCell>
                      <TableCell>
                        <Badge variant="outline">
                          {template.format === "html" ? "HTML" : "纯文本"}
                        </Badge>
                      </TableCell>
                      <TableCell className="max-w-72 truncate">
                        {template.subject}
                      </TableCell>
                      <TableCell className="text-right">
                        <div className="flex items-center justify-end gap-1">
                          <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label="预览"
                            onClick={() => void handlePreview(template)}
                          >
                            <Eye />
                          </Button>
                          <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label="复制"
                            onClick={() => void handleDuplicate(template)}
                          >
                            <Copy />
                          </Button>
                          <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label="编辑"
                            onClick={() => openEdit(template)}
                          >
                            <Pencil />
                          </Button>
                          <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label="删除"
                            onClick={() => setDeleteTarget(template)}
                          >
                            <Trash2 />
                          </Button>
                        </div>
                      </TableCell>
                    </TableRow>
                  ))
                )}
              </TableBody>
            </Table>
          </div>
        )}
      </div>

      <Dialog open={editorOpen} onOpenChange={setEditorOpen}>
        <DialogContent className="sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>{editing ? "编辑模板" : "新建模板"}</DialogTitle>
            <DialogDescription>
              一个模板固定一个发件人显示名；修改模板不会影响已生成的队列快照。
            </DialogDescription>
          </DialogHeader>

          <div className="grid max-h-[65vh] gap-4 overflow-y-auto pr-1">
            <div className="grid gap-4 sm:grid-cols-2">
              <div className="grid gap-2">
                <Label htmlFor="template-name">模板名称</Label>
                <Input
                  id="template-name"
                  value={form.name}
                  onChange={(event) => setForm({ ...form, name: event.target.value })}
                  placeholder="TokenAV 福利更新"
                />
              </div>
              <div className="grid gap-2">
                <Label htmlFor="template-display">发件人显示名</Label>
                <Input
                  id="template-display"
                  value={form.display_name}
                  onChange={(event) =>
                    setForm({ ...form, display_name: event.target.value })
                  }
                  placeholder="TokenAV 团队"
                />
              </div>
            </div>

            <div className="grid gap-2">
              <Label>格式</Label>
              <Select
                value={form.format}
                onValueChange={(value) =>
                  setForm({ ...form, format: value === "html" ? "html" : "text" })
                }
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="text">纯文本（推荐）</SelectItem>
                  <SelectItem value="html">HTML（自动带纯文本降级）</SelectItem>
                </SelectContent>
              </Select>
            </div>

            <div className="grid gap-2">
              <Label htmlFor="template-subject">主题</Label>
              <Input
                id="template-subject"
                value={form.subject}
                onChange={(event) =>
                  setForm({ ...form, subject: event.target.value })
                }
                maxLength={300}
              />
            </div>

            <div className="grid gap-2">
              <Label htmlFor="template-body">正文</Label>
              <Textarea
                id="template-body"
                value={form.body}
                onChange={(event) => setForm({ ...form, body: event.target.value })}
                rows={12}
                className="max-h-80 resize-none font-mono text-xs"
                placeholder={
                  form.format === "html"
                    ? "<p>你好 {{name}}，...</p>"
                    : "你好 {{name}}，\n\n..."
                }
              />
              <p className="text-xs text-muted-foreground">
                基础：{"{{email}}"} {"{{name}}"} {"{{sender_name}}"} {"{{date}}"}；
                优惠券：{"{{coupon_code}}"} {"{{coupon_value}}"} {"{{coupon_type}}"}{" "}
                {"{{coupon_expires}}"} {"{{auto_message}}"}；
                客户：{"{{score}}"} {"{{segment}}"} {"{{balance}}"} {"{{recharged}}"}{" "}
                {"{{last_active_days}}"} {"{{created_days}}"}。其他变量会保存失败。
              </p>
            </div>

            {saveError ? (
              <Alert variant="destructive">
                <CircleAlert />
                <AlertTitle>保存失败</AlertTitle>
                <AlertDescription className="break-all">{saveError}</AlertDescription>
              </Alert>
            ) : null}
          </div>

          <DialogFooter>
            <Button variant="outline" onClick={() => setEditorOpen(false)}>
              取消
            </Button>
            <Button onClick={handleSave} disabled={saving}>
              {saving ? <LoaderCircle className="animate-spin" /> : <Save />}
              保存
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={previewOpen} onOpenChange={setPreviewOpen}>
        <DialogContent className="sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>模板预览</DialogTitle>
            <DialogDescription>
              {preview
                ? `收件人：${preview.recipient.name} <${preview.recipient.email}> · 发件人：${preview.display_name}`
                : "HTML 预览在 sandbox iframe 中渲染，不执行脚本。"}
            </DialogDescription>
          </DialogHeader>

          {previewLoading || !preview ? (
            <div className="flex h-40 items-center justify-center">
              <LoaderCircle className="size-5 animate-spin text-muted-foreground" />
            </div>
          ) : (
            <div className="grid gap-3">
              <div className="rounded-lg border p-3">
                <p className="text-xs text-muted-foreground">主题</p>
                <p className="font-medium">{preview.subject}</p>
              </div>
              {preview.format === "html" ? (
                <>
                  <div className="rounded-lg border p-3">
                    <p className="mb-2 text-xs text-muted-foreground">
                      HTML（sandbox=""）
                    </p>
                    <iframe
                      title="模板预览"
                      sandbox=""
                      srcDoc={preview.body}
                      className="h-64 w-full rounded border bg-white"
                    />
                  </div>
                  <div className="rounded-lg border p-3">
                    <p className="mb-2 text-xs text-muted-foreground">
                      纯文本降级（实际发送内容）
                    </p>
                    <pre className="max-h-40 overflow-auto text-xs whitespace-pre-wrap">
                      {preview.text}
                    </pre>
                  </div>
                </>
              ) : (
                <div className="rounded-lg border p-3">
                  <p className="mb-2 text-xs text-muted-foreground">正文</p>
                  <pre className="max-h-64 overflow-auto text-sm whitespace-pre-wrap">
                    {preview.body}
                  </pre>
                </div>
              )}
            </div>
          )}
        </DialogContent>
      </Dialog>

      <Dialog
        open={deleteTarget !== null}
        onOpenChange={(open) => !open && setDeleteTarget(null)}
      >
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>删除模板？</DialogTitle>
            <DialogDescription>
              {deleteTarget?.name}。被群发任务引用的模板会被拒绝删除。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setDeleteTarget(null)}>
              取消
            </Button>
            <Button variant="destructive" onClick={handleDelete}>
              删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={bulkDeleteOpen} onOpenChange={setBulkDeleteOpen}>
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>批量删除模板？</DialogTitle>
            <DialogDescription>
              将删除选中的 {selected.size} 个模板；被群发任务引用的会被拒绝并在结果里列出。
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
