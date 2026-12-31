import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { BellIcon, CheckCheckIcon, CircleHelpIcon, CircleCheckIcon, CircleXIcon, ShieldQuestionIcon } from "lucide-react"
import type { ReactNode } from "react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { HoverCard, HoverCardContent, HoverCardTrigger } from "@/components/ui/hover-card"
import { useT } from "@/i18n"
import { api, type AgentNotification, type AgentNotifications } from "@/lib/api"
import { useFmt } from "@/lib/format"

const KIND_ICON: Record<AgentNotification["kind"], ReactNode> = {
  ask: <CircleHelpIcon className="size-4 text-primary" />,
  confirm: <ShieldQuestionIcon className="size-4 text-primary" />,
  done: <CircleCheckIcon className="size-4 text-muted-foreground" />,
  failed: <CircleXIcon className="size-4 text-destructive" />,
}

/** Qo'ng'iroqcha: qaysi agent sizga nima demoqchi. Ustiga olib borilsa ro'yxat ochiladi, bosilsa o'sha agent suhbatiga o'tadi. */
export function AgentBell() {
  const t = useT()
  const { dateTime } = useFmt()
  const qc = useQueryClient()
  const navigate = useNavigate()
  const { data } = useQuery({
    queryKey: ["agent-notifications"],
    queryFn: () => api.get<AgentNotifications>("/agent/notifications").then((r) => r.data),
    refetchInterval: 60_000,
  })
  const read = useMutation({
    mutationFn: (body: { id?: number }) => api.post("/agent/notifications/read", body),
    onSuccess: () => void qc.invalidateQueries({ queryKey: ["agent-notifications"] }),
  })
  const unread = data?.unread ?? 0

  const text = (n: AgentNotification) => {
    switch (n.kind) {
      case "ask":
        return n.text
      case "confirm":
        return t.agent.bell.confirmText(t.agent.tools[n.text] ?? n.text)
      case "failed":
        return t.agent.errors[n.text] ?? t.agent.errors.internal
      default:
        return n.text
    }
  }
  const open = (n: AgentNotification) => {
    if (!n.read) read.mutate({ id: n.id })
    void navigate({ to: "/agent", search: { agent: n.agent_id, conversation: n.conversation_id } })
  }

  return (
    <HoverCard openDelay={80} closeDelay={150}>
      <HoverCardTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="relative"
          aria-label={unread > 0 ? `${t.agent.bell.title}: ${unread}` : t.agent.bell.title}
          onClick={() => void navigate({ to: "/agent", search: {} })}
        >
          <BellIcon />
          {unread > 0 && (
            <Badge className="absolute -top-1 -right-1 h-4 min-w-4 justify-center rounded-full px-1 text-[10px] tabular-nums">
              {unread > 9 ? "9+" : unread}
            </Badge>
          )}
        </Button>
      </HoverCardTrigger>
      <HoverCardContent align="end" className="w-96 p-0">
        <div className="flex items-center gap-2 border-b px-3 py-2">
          <p className="text-sm font-medium">{t.agent.bell.title}</p>
          {unread > 0 && (
            <Button type="button" variant="ghost" size="sm" className="ml-auto" onClick={() => read.mutate({})}>
              <CheckCheckIcon data-icon="inline-start" />
              {t.agent.bell.markAll}
            </Button>
          )}
        </div>
        {!data || data.items.length === 0 ? (
          <p className="px-3 py-6 text-center text-sm text-muted-foreground">{t.agent.bell.empty}</p>
        ) : (
          <ul className="flex max-h-96 flex-col overflow-y-auto">
            {data.items.map((n) => (
              <li key={n.id}>
                <button
                  type="button"
                  onClick={() => open(n)}
                  className="flex w-full items-start gap-3 px-3 py-2 text-left hover:bg-muted focus-visible:bg-muted focus-visible:outline-none"
                >
                  <span className="mt-0.5">{KIND_ICON[n.kind]}</span>
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span className="flex items-center gap-2 text-sm">
                      <span className={n.read ? "font-normal" : "font-medium"}>{n.agent_name}</span>
                      <span className="text-muted-foreground">{t.agent.bell.kind[n.kind]}</span>
                      {!n.read && <span className="ml-auto size-2 shrink-0 rounded-full bg-primary" aria-label={t.agent.bell.unread} />}
                    </span>
                    <span className="line-clamp-2 text-sm text-muted-foreground">{text(n)}</span>
                    <span className="text-xs text-muted-foreground">{dateTime(n.created_at)}</span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </HoverCardContent>
    </HoverCard>
  )
}
