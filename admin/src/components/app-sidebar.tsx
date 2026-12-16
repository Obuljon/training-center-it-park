import { Link, useNavigate } from "@tanstack/react-router"
import {
  BellRingIcon,
  BookOpenIcon,
  ClipboardCheckIcon,
  GraduationCapIcon,
  InboxIcon,
  LayoutDashboardIcon,
  LogOutIcon,
  MoonIcon,
  SettingsIcon,
  SunIcon,
  UserCogIcon,
  UsersIcon,
  UsersRoundIcon,
} from "lucide-react"

import { useTheme } from "@/components/theme-provider"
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
import { auth } from "@/lib/auth"
import { ROLE_LABEL } from "@/lib/format"

type Item = { to: string; label: string; icon: typeof UsersIcon; roles?: Role[] }

const STAFF: Role[] = ["owner", "admin", "manager"]

const MAIN: Item[] = [
  { to: "/", label: "Bosh sahifa", icon: LayoutDashboardIcon, roles: STAFF },
  { to: "/attendance", label: "Yo'qlama", icon: ClipboardCheckIcon },
  { to: "/groups", label: "Guruhlar", icon: UsersRoundIcon },
  { to: "/students", label: "O'quvchilar", icon: UsersIcon },
  { to: "/courses", label: "Kurslar", icon: BookOpenIcon, roles: STAFF },
]

const MANAGE: Item[] = [
  { to: "/leads", label: "Arizalar", icon: InboxIcon, roles: STAFF },
  { to: "/notifications", label: "Ota-ona xabarlari", icon: BellRingIcon, roles: STAFF },
  { to: "/staff", label: "Xodimlar", icon: UserCogIcon, roles: STAFF },
  { to: "/settings", label: "Sozlamalar", icon: SettingsIcon, roles: STAFF },
]

function Menu({ items, role }: { items: Item[]; role?: Role }) {
  return (
    <SidebarMenu>
      {items
        .filter((i) => !i.roles || (role && i.roles.includes(role)))
        .map((item) => (
          <SidebarMenuItem key={item.to}>
            <SidebarMenuButton asChild tooltip={item.label}>
              <Link to={item.to} activeOptions={{ exact: item.to === "/" }} activeProps={{ "data-active": true }}>
                <item.icon />
                <span>{item.label}</span>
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
  const { theme, setTheme } = useTheme()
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
                  <span className="truncate text-xs text-muted-foreground">O'quv markazi</span>
                </div>
              </Link>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupLabel>O'quv jarayoni</SidebarGroupLabel>
          <SidebarGroupContent>
            <Menu items={MAIN} role={user?.role} />
          </SidebarGroupContent>
        </SidebarGroup>
        {user && STAFF.includes(user.role) && (
          <SidebarGroup>
            <SidebarGroupLabel>Boshqaruv</SidebarGroupLabel>
            <SidebarGroupContent>
              <Menu items={MANAGE} role={user.role} />
            </SidebarGroupContent>
          </SidebarGroup>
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
                    <span className="truncate text-xs text-muted-foreground">{user && ROLE_LABEL[user.role]}</span>
                  </div>
                </SidebarMenuButton>
              </DropdownMenuTrigger>
              <DropdownMenuContent side="right" align="end" className="w-56">
                <DropdownMenuLabel>{user?.phone}</DropdownMenuLabel>
                <DropdownMenuSeparator />
                <DropdownMenuGroup>
                  <DropdownMenuItem onClick={() => setTheme(theme === "dark" ? "light" : "dark")}>
                    {theme === "dark" ? <SunIcon /> : <MoonIcon />}
                    {theme === "dark" ? "Yorug' rejim" : "Qorong'i rejim"}
                  </DropdownMenuItem>
                  <DropdownMenuItem
                    variant="destructive"
                    onClick={() => {
                      auth.logout()
                      navigate({ to: "/login" })
                    }}
                  >
                    <LogOutIcon />
                    Chiqish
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
