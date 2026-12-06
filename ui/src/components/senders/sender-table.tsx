import {
  LoaderCircle,
  MailX,
  MoreHorizontal,
  Pencil,
  Send,
  ShieldCheck,
} from "lucide-react"
import { type Sender } from "@/lib/api"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Checkbox } from "@/components/ui/checkbox"
import { Skeleton } from "@/components/ui/skeleton"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip"

const STATE_META: Record<string, { label: string; className: string }> = {
  cold: {
    label: "冷启动",
    className: "border-sky-500/30 bg-sky-500/10 text-sky-700 dark:text-sky-300",
  },
  warming: {
    label: "预热中",
    className:
      "border-indigo-500/30 bg-indigo-500/10 text-indigo-700 dark:text-indigo-300",
  },
  ready: {
    label: "可用",
    className:
      "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300",
  },
  throttled: {
    label: "冷却中",
    className:
      "border-amber-500/30 bg-amber-500/10 text-amber-700 dark:text-amber-300",
  },
  dead: {
    label: "已失效",
    className: "border-red-500/30 bg-red-500/10 text-red-700 dark:text-red-300",
  },
  blocked: {
    label: "需人工",
    className:
      "border-orange-500/30 bg-orange-500/10 text-orange-700 dark:text-orange-300",
  },
}

function stateMeta(state: string) {
  return (
    STATE_META[state] ?? {
      label: state,
      className: "border-border text-muted-foreground",
    }
  )
}

function formatCooldown(seconds: number) {
  if (seconds <= 0) return ""
  const hours = Math.floor(seconds / 3600)
  const minutes = Math.ceil((seconds % 3600) / 60)
  return hours > 0 ? `${hours}h ${minutes}m` : `${minutes}m`
}

interface SenderTableProps {
  senders: Sender[]
  loading: boolean
  verifying: Set<number>
  onVerify: (sender: Sender) => void
  onEdit: (sender: Sender) => void
  onSend: (sender: Sender) => void
  onScanBounces: (sender: Sender) => void
  selected: Set<number>
  onToggle: (id: number) => void
  onToggleAll: (checked: boolean) => void
  allSelected: boolean | "indeterminate"
}

export function SenderTable({
  senders,
  loading,
  verifying,
  onVerify,
  onEdit,
  onSend,
  onScanBounces,
  selected,
  onToggle,
  onToggleAll,
  allSelected,
}: SenderTableProps) {
  if (loading && senders.length === 0) {
    return (
      <div className="rounded-lg border">
        <div className="grid gap-3 p-4">
          {Array.from({ length: 6 }).map((_, index) => (
            <Skeleton key={index} className="h-10 w-full" />
          ))}
        </div>
      </div>
    )
  }

  return (
    <div className="overflow-x-auto rounded-lg border">
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead className="w-10">
              <Checkbox
                checked={allSelected}
                onCheckedChange={(checked) => onToggleAll(checked === true)}
                aria-label="全选"
              />
            </TableHead>
            <TableHead className="min-w-56">账号</TableHead>
            <TableHead>状态</TableHead>
            <TableHead className="text-right">今日配额</TableHead>
            <TableHead className="text-right">累计发送</TableHead>
            <TableHead className="min-w-40">最近错误</TableHead>
            <TableHead className="text-right">操作</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {senders.map((sender) => {
            const meta = stateMeta(sender.state)
            const cooldown = formatCooldown(sender.cooldown_remaining)
            const full = sender.sent_today >= sender.day_quota
            const busy = verifying.has(sender.id)
            return (
              <TableRow key={sender.id}>
                <TableCell>
                  <Checkbox
                    checked={selected.has(sender.id)}
                    onCheckedChange={() => onToggle(sender.id)}
                    aria-label={`选择 ${sender.email}`}
                  />
                </TableCell>
                <TableCell>
                  <div className="flex flex-col gap-0.5">
                    <span className="font-medium">
                      {sender.display_name || "未设置显示名"}
                    </span>
                    <span className="text-xs text-muted-foreground">
                      {sender.email}
                    </span>
                  </div>
                </TableCell>
                <TableCell>
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Badge variant="outline" className={meta.className}>
                      {meta.label}
                    </Badge>
                    {cooldown ? (
                      <span className="text-xs text-muted-foreground">
                        剩余 {cooldown}
                      </span>
                    ) : null}
                    {!sender.has_token ? (
                      <Badge variant="destructive">无 token</Badge>
                    ) : null}
                    {!sender.enabled ? (
                      <Badge variant="outline" className="text-muted-foreground">
                        已停用
                      </Badge>
                    ) : null}
                  </div>
                </TableCell>
                <TableCell className="text-right">
                  <div className="flex items-center justify-end gap-2 tabular-nums">
                    <span>
                      {sender.sent_today} / {sender.day_quota}
                    </span>
                    {full ? <Badge variant="destructive">已满</Badge> : null}
                  </div>
                </TableCell>
                <TableCell className="text-right tabular-nums">
                  {sender.total_sent}
                </TableCell>
                <TableCell>
                  {sender.last_error ? (
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <span className="line-clamp-1 max-w-56 text-xs text-destructive">
                          {sender.last_error}
                        </span>
                      </TooltipTrigger>
                      <TooltipContent className="max-w-96 whitespace-normal">
                        {sender.last_error}
                      </TooltipContent>
                    </Tooltip>
                  ) : (
                    <span className="text-xs text-muted-foreground">—</span>
                  )}
                </TableCell>
                <TableCell className="text-right">
                  <DropdownMenu>
                    <DropdownMenuTrigger asChild>
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        disabled={busy}
                        aria-label="更多操作"
                      >
                        {busy ? (
                          <LoaderCircle className="animate-spin" />
                        ) : (
                          <MoreHorizontal />
                        )}
                      </Button>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end" className="w-40">
                      <DropdownMenuItem onSelect={() => onVerify(sender)}>
                        <ShieldCheck />
                        验证换票
                      </DropdownMenuItem>
                      <DropdownMenuItem onSelect={() => onEdit(sender)}>
                        <Pencil />
                        编辑账号
                      </DropdownMenuItem>
                      <DropdownMenuItem onSelect={() => onSend(sender)}>
                        <Send />
                        测试发信
                      </DropdownMenuItem>
                      <DropdownMenuItem onSelect={() => onScanBounces(sender)}>
                        <MailX />
                        扫描退信
                      </DropdownMenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>
                </TableCell>
              </TableRow>
            )
          })}
        </TableBody>
      </Table>
    </div>
  )
}
