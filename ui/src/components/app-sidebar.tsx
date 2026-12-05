import {
  Contact,
  LayoutTemplate,
  Mail,
  ScrollText,
  Send,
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
  SidebarSeparator,
} from "@/components/ui/sidebar"

const nav = [
  { title: "发件账号", icon: Users, implemented: true },
  { title: "收件人", icon: Contact, implemented: false },
  { title: "发件模板", icon: LayoutTemplate, implemented: false },
  { title: "群发任务", icon: Send, implemented: false },
  { title: "发送日志", icon: ScrollText, implemented: false },
] as const

export function AppSidebar({ senderCount }: { senderCount: number }) {
  return (
    <Sidebar collapsible="icon">
      <SidebarHeader>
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
      <SidebarSeparator />
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupLabel>工作台</SidebarGroupLabel>
          <SidebarGroupContent>
            <SidebarMenu>
              {nav.map((item) => (
                <SidebarMenuItem key={item.title}>
                  <SidebarMenuButton
                    isActive={item.implemented}
                    disabled={!item.implemented}
                    tooltip={item.title}
                  >
                    <item.icon />
                    <span>{item.title}</span>
                  </SidebarMenuButton>
                  {item.title === "发件账号" && senderCount > 0 ? (
                    <SidebarMenuBadge>{senderCount}</SidebarMenuBadge>
                  ) : null}
                  {!item.implemented ? (
                    <SidebarMenuBadge className="text-muted-foreground">
                      待建
                    </SidebarMenuBadge>
                  ) : null}
                </SidebarMenuItem>
              ))}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
      <SidebarFooter>
        <div className="px-2 py-1 text-xs text-muted-foreground group-data-[collapsible=icon]:hidden">
          v0.2.0 · 本地模式
        </div>
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
  )
}
