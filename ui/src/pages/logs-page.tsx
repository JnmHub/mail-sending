import { useCallback, useEffect, useState } from "react"
import { ChevronRight, LoaderCircle, ScrollText } from "lucide-react"
import { api, type Campaign, type Job } from "@/lib/api"
import { Badge } from "@/components/ui/badge"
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

const JOB_STATUS: Record<string, string> = {
  queued: "排队中",
  sending: "发送中",
  sent: "已发送",
  failed: "失败",
  throttled: "限流",
  aborted: "已终止",
}

function formatTime(seconds: number) {
  if (!seconds) return "—"
  return new Date(seconds * 1000).toLocaleString("zh-CN", { hour12: false })
}

export function LogsPage() {
  const [campaigns, setCampaigns] = useState<Campaign[]>([])
  const [campaignId, setCampaignId] = useState<number | null>(null)
  const [jobs, setJobs] = useState<Job[]>([])
  const [loading, setLoading] = useState(false)

  const loadCampaigns = useCallback(async () => {
    try {
      const next = await api.campaigns()
      setCampaigns(next)
      setCampaignId((current) => current ?? next[0]?.id ?? null)
    } catch {
      // 保持空列表
    }
  }, [])

  const loadJobs = useCallback(async (id: number) => {
    setLoading(true)
    try {
      setJobs(await api.campaignJobs(id, 300))
    } catch {
      setJobs([])
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    void loadCampaigns()
  }, [loadCampaigns])

  useEffect(() => {
    if (campaignId === null) return
    void loadJobs(campaignId)
    const timer = window.setInterval(() => void loadJobs(campaignId), 4000)
    return () => window.clearInterval(timer)
  }, [campaignId, loadJobs])

  return (
    <>
      <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
        <div className="flex flex-1 items-center gap-1.5 text-sm">
          <span className="text-muted-foreground">账号池</span>
          <ChevronRight className="size-3.5 text-muted-foreground" />
          <span className="font-medium">发送日志</span>
        </div>
        <Select
          value={campaignId ? String(campaignId) : ""}
          onValueChange={(value) => setCampaignId(Number(value))}
        >
          <SelectTrigger size="sm" className="w-64">
            <SelectValue placeholder="选择任务" />
          </SelectTrigger>
          <SelectContent>
            {campaigns.map((campaign) => (
              <SelectItem key={campaign.id} value={String(campaign.id)}>
                {campaign.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4 lg:p-6">
        {campaignId === null ? (
          <div className="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed py-16 text-center">
            <ScrollText className="size-8 text-muted-foreground" />
            <p className="font-medium">还没有群发任务</p>
            <p className="text-sm text-muted-foreground">
              先到「群发任务」创建并开始一个任务。
            </p>
          </div>
        ) : (
          <div className="shrink-0 overflow-x-auto rounded-lg border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>时间</TableHead>
                  <TableHead className="min-w-60">收件人</TableHead>
                  <TableHead className="min-w-56">发件账号</TableHead>
                  <TableHead>状态</TableHead>
                  <TableHead className="text-right">尝试</TableHead>
                  <TableHead className="min-w-64">错误</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {loading && jobs.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={6} className="py-10 text-center">
                      <LoaderCircle className="mx-auto size-5 animate-spin text-muted-foreground" />
                    </TableCell>
                  </TableRow>
                ) : jobs.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={6} className="py-8 text-center text-sm text-muted-foreground">
                      该任务还没有队列。
                    </TableCell>
                  </TableRow>
                ) : (
                  jobs.map((job) => (
                    <TableRow key={job.id}>
                      <TableCell className="text-xs text-muted-foreground">
                        {formatTime(job.sent_at || job.scheduled_at)}
                      </TableCell>
                      <TableCell className="text-xs">{job.to_email}</TableCell>
                      <TableCell className="text-xs">{job.sender_email}</TableCell>
                      <TableCell>
                        <Badge variant="outline">
                          {JOB_STATUS[job.status] ?? job.status}
                        </Badge>
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {job.attempts}
                      </TableCell>
                      <TableCell className="max-w-80 truncate text-xs text-destructive">
                        {job.error || (job.message_id ? job.message_id : "—")}
                      </TableCell>
                    </TableRow>
                  ))
                )}
              </TableBody>
            </Table>
          </div>
        )}
      </div>
    </>
  )
}
