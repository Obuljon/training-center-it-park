import { Link, useLocation, useNavigate } from "@tanstack/react-router"
import {
  SparklesIcon,
  BanknoteIcon,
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
  ShieldAlertIcon,
  ShieldCheckIcon,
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
import { api } from "@/lib/api"
import { auth } from "@/lib/auth"

type Item = {
  to: string
  label: keyof Dict["nav"]
  icon: typeof UsersIcon
  roles?: Role[]
  search?: Record<string, string>
}

const STAFF: Role[] = ["owner", "admin", "manager"]
/** Ish bo'limlari (yo'qlama, guruhlar, o'quvchilar): o'quvchi faqat o'z bosh sahifasini ko'radi */
const WORK: Role[] = ["owner", "admin", "manager", "teacher"]

const MAIN: Item[] = [
  { to: "/", label: "dashboard", icon: LayoutDashboardIcon },
  { to: "/my-lessons", label: "myLessons", icon: BookOpenIcon, roles: ["student"] },
  { to: "/attendance", label: "attendance", icon: ClipboardCheckIcon, roles: WORK },
  { to: "/groups", label: "groups", icon: UsersRoundIcon, roles: WORK },
  { to: "/students", label: "students", icon: UsersIcon, roles: WORK },
  { to: "/teachers", label: "teachers", icon: GraduationCapIcon, roles: STAFF },
  { to: "/courses", label: "courses", icon: BookOpenIcon, roles: STAFF },
]

const MANAGE: Item[] = [
  { to: "/leads", label: "leads", icon: InboxIcon, roles: STAFF },
  { to: "/agent", label: "agent", icon: SparklesIcon, roles: ["owner", "admin"] },
  { to: "/chatbot", label: "chatbot", icon: BotIcon, roles: STAFF },
  { to: "/debtors", label: "debtors", icon: BanknoteIcon, roles: STAFF },
  { to: "/cases", label: "cases", icon: ShieldAlertIcon, roles: STAFF },
  { to: "/notifications", label: "notifications", icon: BellRingIcon, roles: STAFF },
  // Faqat owner: adminlar alohida band bo'lib ko'rinadi
  { to: "/admins", label: "admins", icon: ShieldCheckIcon, roles: ["owner"] },
  // Menejerlarni faqat owner (ko'rish) va admin boshqaradi; o'qituvchilar — alohida "O'qituvchilar" bandida
  { to: "/staff", label: "staff", icon: UserCogIcon, roles: ["owner", "admin"] },
  { to: "/settings", label: "settings", icon: SettingsIcon, roles: STAFF },
]

function Menu({ items, role }: { items: Item[]; role?: Role }) {
  const t = useT()
  const loc = useLocation()
  // "Adminlar" va "Xodimlar" bir sahifaga olib boradi — qaysi biri yonishini ochiq tab hal qiladi
  const onStaff = loc.pathname === "/staff" || loc.pathname.startsWith("/staff/")
  const staffActive: Partial<Record<keyof Dict["nav"], boolean>> = { staff: onStaff }
  return (
    <SidebarMenu>
      {items
        .filter((i) => !i.roles || (role && i.roles.includes(role)))
        .map((item) => {
          const manual = item.label in staffActive
          return (
            <SidebarMenuItem key={item.label}>
              <SidebarMenuButton asChild tooltip={t.nav[item.label]} isActive={manual ? staffActive[item.label] : undefined}>
                <Link
                  to={item.to}
                  search={item.search}
                  activeOptions={{ exact: item.to === "/" }}
                  activeProps={manual ? undefined : { "data-active": true }}
                >
                  <item.icon />
                  <span>{t.nav[item.label]}</span>
                </Link>
              </SidebarMenuButton>
            </SidebarMenuItem>
          )
        })}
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
                      // Avval serverda sessiyani yopamiz (token o'chirilishidan oldin)
                      void api
                        .post("/auth/logout")
                        .catch(() => {})
                        .finally(() => {
                          auth.logout()
                          navigate({ to: "/login" })
                        })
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
