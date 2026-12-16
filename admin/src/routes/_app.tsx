import { Outlet, createFileRoute, redirect } from "@tanstack/react-router"

import { AppSidebar } from "@/components/app-sidebar"
import { AppearanceMenu } from "@/components/appearance-menu"
import { Separator } from "@/components/ui/separator"
import { SidebarInset, SidebarProvider, SidebarTrigger } from "@/components/ui/sidebar"
import { useT } from "@/i18n"
import { auth } from "@/lib/auth"

export const Route = createFileRoute("/_app")({
  beforeLoad: ({ location }) => {
    if (!auth.getToken()) throw redirect({ to: "/login" })
    // Default owner: login va parol yangilanmaguncha faqat profil sahifasi ochiq
    if (auth.getUser()?.must_change_password && location.pathname !== "/account") throw redirect({ to: "/account" })
    // O'qituvchi uchun bosh sahifa — yo'qlama
    if (auth.getUser()?.role === "teacher" && location.pathname === "/") throw redirect({ to: "/attendance" })
  },
  component: AppLayout,
})

function AppLayout() {
  const t = useT()
  return (
    <SidebarProvider>
      <AppSidebar />
      <SidebarInset>
        <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
          <SidebarTrigger className="-ml-1" />
          <Separator orientation="vertical" className="mr-2 data-[orientation=vertical]:h-4" />
          <span className="text-sm text-muted-foreground">{t.login.title}</span>
          <div className="ml-auto">
            <AppearanceMenu />
          </div>
        </header>
        <main className="flex flex-1 flex-col gap-6 p-4 md:p-6">
          <Outlet />
        </main>
      </SidebarInset>
    </SidebarProvider>
  )
}
