import { createFileRoute, redirect, useNavigate } from "@tanstack/react-router"
import { useCallback } from "react"

import { AgentChat } from "@/components/agent-chat"
import { InfoHint } from "@/components/info-hint"
import { PageHeader } from "@/components/page"
import { useT } from "@/i18n"
import { auth } from "@/lib/auth"

type Search = { agent?: string; conversation?: string }

/** `?agent=&conversation=` — qo'ng'iroqchadagi bildirishnomadan to'g'ridan-to'g'ri shu agent suhbatiga o'tish uchun */
export const Route = createFileRoute("/_app/agent")({
  validateSearch: (s: Record<string, unknown>): Search => ({
    agent: typeof s.agent === "string" ? s.agent : undefined,
    conversation: typeof s.conversation === "string" ? s.conversation : undefined,
  }),
  // O'qituvchi va o'quvchida agent yo'q: sahifa cheksiz yuklanib turmasin
  beforeLoad: () => {
    const role = auth.getUser()?.role
    if (role === "teacher" || role === "student") throw redirect({ to: "/" })
  },
  component: Agent,
})

/** AI agentlar: bitta chatda agentni almashtirib gaplashiladi (owner, admin va menejer) */
function Agent() {
  const t = useT()
  const search = Route.useSearch()
  const navigate = useNavigate({ from: "/agent" })
  const go = useCallback((s: Search) => void navigate({ search: s }), [navigate])
  return (
    <div className="flex flex-col gap-6">
      <PageHeader
        title={t.agent.title}
        description={t.agent.desc}
        actions={<InfoHint help={t.help.agentChat} side="left" />}
      />
      <AgentChat agentId={search.agent} conversationId={search.conversation} onNavigate={go} />
    </div>
  )
}
