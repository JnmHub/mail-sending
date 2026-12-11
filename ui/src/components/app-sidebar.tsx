import {
  Coins,
  Contact,
  LayoutTemplate,
  Mail,
  ScrollText,
  Send,
  TicketPercent,
  UserRoundSearch,
  Users,
} from "lucide-react"
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarRail,
} from "@/components/ui/sidebar"

export const NAV_ITEMS = [
  { key: "senders", title: "发件账号", icon: Users },
  { key: "recipients", title: "收件人", icon: Contact },
  { key: "customers", title: "外部客户", icon: UserRoundSearch },
  { key: "ops", title: "利润", icon: Coins },
  { key: "templates", title: "发件模板", icon: LayoutTemplate },
  { key: "coupons", title: "优惠券", icon: TicketPercent },
  { key: "campaigns", title: "群发任务", icon: Send },
  { key: "logs", title: "发送日志", icon: ScrollText },
] as const

export type PageKey = (typeof NAV_ITEMS)[number]["key"]

export function AppSidebar({
  activePage,
  onNavigate,
  senderCount,
}: {
  activePage: PageKey
  onNavigate: (page: PageKey) => void
  senderCount: number
}) {
  return (
    <Sidebar
      collapsible="icon"
      className="top-10 h-[calc(100svh-2.5rem)]"
    >
      <SidebarHeader className="h-14 justify-center border-b px-2 py-1">
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton size="lg" className="pointer-events-none">
              <div className="flex aspect-square size-8 items-center justify-center rounded-lg bg-primary text-primary-foreground">
                <Mail className="size-4" />
              </div>
              <div className="grid flex-1 text-left text-sm leading-tight">
                <span className="truncate font-semibold">邮件群发</span>
                <span className="truncate text-xs text-muted-foreground">
                  Outlook / Hotmail
                </span>
              </div>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupLabel>工作台</SidebarGroupLabel>
          <SidebarGroupContent>
            <SidebarMenu>
              {NAV_ITEMS.map((item) => (
                <SidebarMenuItem key={item.key}>
                  <SidebarMenuButton
                    isActive={activePage === item.key}
                    tooltip={item.title}
                    onClick={() => onNavigate(item.key)}
                  >
                    <item.icon />
                    <span>{item.title}</span>
                  </SidebarMenuButton>
                  {item.key === "senders" && senderCount > 0 ? (
                    <SidebarMenuBadge>{senderCount}</SidebarMenuBadge>
                  ) : null}
                </SidebarMenuItem>
              ))}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
      <SidebarFooter>
        <div className="px-2 py-1 text-xs text-muted-foreground group-data-[collapsible=icon]:hidden">
          v{__APP_VERSION__} · 本地模式
        </div>
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
  )
}
