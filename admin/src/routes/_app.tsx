import { Outlet, createFileRoute, redirect } from "@tanstack/react-router"

import { AppSidebar } from "@/components/app-sidebar"
import { DeletionBanner } from "@/components/deletion"
import { AgentBell } from "@/components/agent-bell"
import { AppearanceMenu } from "@/components/appearance-menu"
import { Separator } from "@/components/ui/separator"
import { SidebarInset, SidebarProvider, SidebarTrigger } from "@/components/ui/sidebar"
import { useT } from "@/i18n"
import { AgentLinkProvider } from "@/lib/agent-link"
import { auth, canOpen } from "@/lib/auth"

export const Route = createFileRoute("/_app")({
  beforeLoad: ({ location }) => {
    if (!auth.getToken()) throw redirect({ to: "/login" })
    // Default owner: login va parol yangilanmaguncha faqat profil sahifasi ochiq
    if (auth.getUser()?.must_change_password && location.pathname !== "/account") throw redirect({ to: "/account" })
    if (!canOpen(location.pathname, auth.getUser()?.role)) throw redirect({ to: "/" })
  },
  component: AppLayout,
})

function AppLayout() {
  const t = useT()
  // AI agentlar owner, admin va menejer uchun: ularning ulanishi va qo'ng'iroqchasi butun panelda ishlaydi
  const role = auth.getUser()?.role
  const agents = role === "owner" || role === "admin" || role === "manager"
  return (
    <AgentLinkProvider enabled={agents}>
    <SidebarProvider>
      <AppSidebar />
      <SidebarInset>
        <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4">
          <SidebarTrigger className="-ml-1" />
          <Separator orientation="vertical" className="mr-2 data-[orientation=vertical]:h-4" />
          <span className="text-sm text-muted-foreground">{t.login.title}</span>
          <div className="ml-auto flex items-center gap-1">
            {agents && <AgentBell />}
            <AppearanceMenu />
          </div>
        </header>
        <main className="flex flex-1 flex-col gap-6 p-4 md:p-6">
          <DeletionBanner />
          <Outlet />
        </main>
      </SidebarInset>
    </SidebarProvider>
    </AgentLinkProvider>
  )
}
