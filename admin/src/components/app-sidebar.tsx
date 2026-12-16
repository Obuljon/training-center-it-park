import { Link, useNavigate } from "@tanstack/react-router"
import {
  BellRingIcon,
  BookOpenIcon,
  BotIcon,
  ClipboardCheckIcon,
  GraduationCapIcon,
  InboxIcon,
  LayoutDashboardIcon,
  LogOutIcon,
  KeyRoundIcon,
  SettingsIcon,
  UserCogIcon,
  UsersIcon,
  UsersRoundIcon,
} from "lucide-react"

import { Avatar, AvatarFallback } from "@/components/ui/avatar"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarRail,
} from "@/components/ui/sidebar"
import type { Role } from "@/lib/api"
import { useT, type Dict } from "@/i18n"
import { auth } from "@/lib/auth"

type Item = { to: string; label: keyof Dict["nav"]; icon: typeof UsersIcon; roles?: Role[] }

const STAFF: Role[] = ["owner", "admin", "manager"]

const MAIN: Item[] = [
  { to: "/", label: "dashboard", icon: LayoutDashboardIcon, roles: STAFF },
  { to: "/attendance", label: "attendance", icon: ClipboardCheckIcon },
  { to: "/groups", label: "groups", icon: UsersRoundIcon },
  { to: "/students", label: "students", icon: UsersIcon },
  { to: "/courses", label: "courses", icon: BookOpenIcon, roles: STAFF },
]

const MANAGE: Item[] = [
  { to: "/leads", label: "leads", icon: InboxIcon, roles: STAFF },
  { to: "/chatbot", label: "chatbot", icon: BotIcon, roles: STAFF },
  { to: "/notifications", label: "notifications", icon: BellRingIcon, roles: STAFF },
  { to: "/staff", label: "staff", icon: UserCogIcon, roles: STAFF },
  { to: "/settings", label: "settings", icon: SettingsIcon, roles: STAFF },
]

function Menu({ items, role }: { items: Item[]; role?: Role }) {
  const t = useT()
  return (
    <SidebarMenu>
      {items
        .filter((i) => !i.roles || (role && i.roles.includes(role)))
        .map((item) => (
          <SidebarMenuItem key={item.to}>
            <SidebarMenuButton asChild tooltip={t.nav[item.label]}>
              <Link to={item.to} activeOptions={{ exact: item.to === "/" }} activeProps={{ "data-active": true }}>
                <item.icon />
                <span>{t.nav[item.label]}</span>
              </Link>
            </SidebarMenuButton>
          </SidebarMenuItem>
        ))}
    </SidebarMenu>
  )
}

export function AppSidebar() {
  const user = auth.getUser()
  const navigate = useNavigate()
  const t = useT()
  const initials = user?.full_name
    .split(" ")
    .map((s) => s[0])
    .slice(0, 2)
    .join("")

  return (
    <Sidebar collapsible="icon">
      <SidebarHeader>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton size="lg" asChild>
              <Link to="/">
                <div className="flex aspect-square size-8 items-center justify-center rounded-lg bg-sidebar-primary text-sidebar-primary-foreground">
                  <GraduationCapIcon className="size-4" />
                </div>
                <div className="grid flex-1 text-left text-sm leading-tight">
                  <span className="truncate font-semibold">IT Park</span>
                  <span className="truncate text-xs text-muted-foreground">{t.nav.center}</span>
                </div>
              </Link>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarHeader>
      <SidebarContent>
        {!user?.must_change_password && (
          <>
            <SidebarGroup>
              <SidebarGroupLabel>{t.nav.groupLearning}</SidebarGroupLabel>
              <SidebarGroupContent>
                <Menu items={MAIN} role={user?.role} />
              </SidebarGroupContent>
            </SidebarGroup>
            {user && STAFF.includes(user.role) && (
              <SidebarGroup>
                <SidebarGroupLabel>{t.nav.groupManage}</SidebarGroupLabel>
                <SidebarGroupContent>
                  <Menu items={MANAGE} role={user.role} />
                </SidebarGroupContent>
              </SidebarGroup>
            )}
          </>
        )}
      </SidebarContent>
      <SidebarFooter>
        <SidebarMenu>
          <SidebarMenuItem>
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <SidebarMenuButton size="lg">
                  <Avatar className="size-8 rounded-lg">
                    <AvatarFallback className="rounded-lg">{initials}</AvatarFallback>
                  </Avatar>
                  <div className="grid flex-1 text-left text-sm leading-tight">
                    <span className="truncate font-medium">{user?.full_name}</span>
                    <span className="truncate text-xs text-muted-foreground">{user && t.roles[user.role]}</span>
                  </div>
                </SidebarMenuButton>
              </DropdownMenuTrigger>
              <DropdownMenuContent side="right" align="end" className="w-56">
                <DropdownMenuLabel>{user?.username ? `@${user.username}` : user?.phone}</DropdownMenuLabel>
                <DropdownMenuSeparator />
                <DropdownMenuGroup>
                  <DropdownMenuItem onClick={() => navigate({ to: "/account" })}>
                    <KeyRoundIcon />
                    {t.nav.account}
                  </DropdownMenuItem>
                  <DropdownMenuItem
                    variant="destructive"
                    onClick={() => {
                      auth.logout()
                      navigate({ to: "/login" })
                    }}
                  >
                    <LogOutIcon />
                    {t.common.logout}
                  </DropdownMenuItem>
                </DropdownMenuGroup>
              </DropdownMenuContent>
            </DropdownMenu>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
  )
}
