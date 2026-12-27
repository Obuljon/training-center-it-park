import { useQuery, useQueryClient } from "@tanstack/react-query"
import { CheckIcon, PlusIcon, SendIcon, SparklesIcon, SquareIcon, WrenchIcon, XIcon } from "lucide-react"
import { useCallback, useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react"

import { AgentsManager } from "@/components/agents-manager"
import { CredentialsDialog } from "@/components/credentials-dialog"
import { InfoHint } from "@/components/info-hint"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardHeader } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useT } from "@/i18n"
import { useAgentLink, type AgentEvent } from "@/lib/agent-link"
import { api, type AgentInfo, type AgentNotifications } from "@/lib/api"
import { useFmt } from "@/lib/format"

type ConversationRow = { id: string; title: string; updated_at: string }

type Item =
  | { kind: "user"; text: string }
  | { kind: "assistant"; text: string }
  | { kind: "tool"; id: string; name: string; state: "running" | "ok" | "error" }
  | { kind: "ask"; id: string; question: string; choices: string[]; answer?: string }
  | { kind: "confirm"; id: string; tool: string; args: Record<string, unknown>; labels: Record<string, unknown>; decision?: boolean }
  | { kind: "error"; code: string; detail?: string | null }
  | { kind: "note"; text: string }

/** Bazada saqlangan qadam (backend `step_to_json`) */
type StoredStep =
  | { t: "user"; text: string }
  | { t: "assistant"; text: string | null; calls: { id: string; name: string; args: Record<string, unknown> }[] }
  | { t: "tool"; call_id: string; content: string }

/** Saqlangan qadamlardan suhbat ko'rinishini tiklaydi. Natijasi yo'q savol — hali javob kutayotgani (kartasi `pending` dan to'ldiriladi) */
function itemsFromSteps(steps: StoredStep[]): Item[] {
  const items: Item[] = []
  const toolItems = new Map<string, Extract<Item, { kind: "tool" | "ask" }>>()
  for (const s of steps) {
    if (s.t === "user") items.push({ kind: "user", text: s.text })
    else if (s.t === "assistant") {
      if (s.text) items.push({ kind: "assistant", text: s.text })
      for (const c of s.calls) {
        const it: Item =
          c.name === "ask_user"
            ? { kind: "ask", id: c.id, question: String(c.args.question ?? ""), choices: [] }
            : { kind: "tool", id: c.id, name: c.name, state: "ok" }
        items.push(it)
        toolItems.set(c.id, it)
      }
    } else {
      const it = toolItems.get(s.call_id)
      if (it?.kind === "ask") it.answer = s.content
      else if (it?.kind === "tool" && s.content.startsWith('{"error"')) it.state = "error"
    }
  }
  return items
}

type Props = { agentId?: string; conversationId?: string; onNavigate: (s: { agent?: string; conversation?: string }) => void }

export function AgentChat({ agentId, conversationId, onNavigate }: Props) {
  const t = useT()
  const { money } = useFmt()
  const qc = useQueryClient()
  const link = useAgentLink()
  // Agent yaratgan o'quvchining login-paroli: faqat shu oynada, bir marta
  const [creds, setCreds] = useState<{ login: string; password: string } | null>(null)
  const agents = useQuery({ queryKey: ["agents"], queryFn: () => api.get<AgentInfo[]>("/agents").then((r) => r.data) })
  const notes = useQuery({
    queryKey: ["agent-notifications"],
    queryFn: () => api.get<AgentNotifications>("/agent/notifications").then((r) => r.data),
  })
  const agent = agents.data?.find((a) => a.id === agentId) ?? agents.data?.[0]
  const history = useQuery({
    queryKey: ["agent-conversations", agent?.id],
    queryFn: () => api.get<ConversationRow[]>("/agent/conversations", { params: { agent: agent?.id } }).then((r) => r.data),
    enabled: !!agent,
  })
  const [items, setItems] = useState<Item[]>([])
  const [busy, setBusy] = useState(false)
  const [text, setText] = useState("")
  const endRef = useRef<HTMLDivElement>(null)
  // Jonli hodisalar ochiq suhbatga tegishli bo'lishi uchun (closure eskirmasin)
  const convRef = useRef<string | undefined>(conversationId)
  const agentRef = useRef<string | undefined>(agent?.id)
  const newRef = useRef(false)
  agentRef.current = agent?.id

  const patch = (match: (i: Item) => boolean, change: (i: Item) => Item) => setItems((cur) => cur.map((i) => (match(i) ? change(i) : i)))

  /** Suhbatni bazadan yuklaydi: tarix, ishlayaptimi va kutayotgan savol/tasdiq */
  const load = useCallback(async (id: string) => {
    const st = await api
      .get<{ steps: StoredStep[]; busy: boolean; pending: (Extract<AgentEvent, { type: "ask" | "confirm" }>) | null }>(`/agent/conversations/${id}`)
      .then((r) => r.data)
      .catch(() => null)
    if (!st || convRef.current !== id) return
    const list = itemsFromSteps(st.steps)
    if (st.pending?.type === "ask") {
      const p = st.pending
      const ix = list.findIndex((i) => i.kind === "ask" && i.id === p.id)
      if (ix >= 0) list[ix] = { kind: "ask", id: p.id, question: p.question, choices: p.choices }
    } else if (st.pending?.type === "confirm") {
      const p = st.pending
      list.push({ kind: "confirm", id: p.id, tool: p.tool, args: p.args, labels: p.labels })
    }
    setItems(list)
    setBusy(st.busy)
  }, [])

  // Boshqa suhbatga/agentga o'tilganda ochilganini yuklash
  useEffect(() => {
    if (conversationId === convRef.current && newRef.current) return // o'zimiz ochgan yangi suhbat: jonli hodisalar to'ldiradi
    convRef.current = conversationId
    newRef.current = false
    setText("")
    if (conversationId) void load(conversationId)
    else {
      setItems([])
      setBusy(false)
    }
  }, [conversationId, agent?.id, load])

  // Ochiq suhbatning bildirishnomalari o'qilgan hisoblanadi
  const unreadHere = notes.data?.items.some((n) => !n.read && n.conversation_id === conversationId)
  useEffect(() => {
    if (!conversationId || !unreadHere) return
    void api.post("/agent/notifications/read", { conversation: conversationId }).then(() => qc.invalidateQueries({ queryKey: ["agent-notifications"] }))
  }, [conversationId, unreadHere, qc, notes.data])

  useEffect(
    () =>
      link.subscribe((ev) => {
        if (ev.type === "sync") {
          // Qayta ulangach ochiq suhbat holatini qaytadan olamiz
          if (convRef.current) void load(convRef.current)
          return
        }
        if (ev.type === "notification") return
        if (ev.type === "conversation") {
          if (newRef.current && ev.agent === agentRef.current && !convRef.current) {
            convRef.current = ev.id
            onNavigate({ agent: ev.agent ?? undefined, conversation: ev.id })
          }
          void qc.invalidateQueries({ queryKey: ["agent-conversations"] })
          return
        }
        // Suhbati yo'q xato (masalan, kalit yo'q) faqat ochiq agentga ko'rsatiladi
        const mine = ev.conversation ? ev.conversation === convRef.current : ev.type === "error" && ev.agent === agentRef.current
        if (!mine) return
        switch (ev.type) {
          case "credentials":
            setCreds({ login: ev.login, password: ev.password })
            break
          case "assistant":
            setItems((c) => [...c, { kind: "assistant", text: ev.text }])
            break
          case "tool":
            setItems((c) => [...c, { kind: "tool", id: ev.id, name: ev.name, state: "running" }])
            break
          case "tool_result":
            patch((i) => i.kind === "tool" && i.id === ev.id, (i) => ({ ...i, state: ev.ok ? "ok" : "error" }) as Item)
            break
          case "ask":
            setItems((c) => [...c, { kind: "ask", id: ev.id, question: ev.question, choices: ev.choices }])
            break
          case "confirm":
            setItems((c) => [...c, { kind: "confirm", id: ev.id, tool: ev.tool, args: ev.args, labels: ev.labels }])
            break
          case "done":
            setBusy(false)
            newRef.current = false
            if (ev.cancelled) setItems((c) => [...c, { kind: "note", text: t.agent.cancelled }])
            break
          case "error":
            setBusy(false)
            setItems((c) => [...c, { kind: "error", code: ev.code, detail: ev.detail }])
            break
        }
      }),
    [link, load, qc, onNavigate, t],
  )

  useEffect(() => {
    endRef.current?.scrollIntoView({ block: "nearest", behavior: "smooth" })
  }, [items.length, busy])

  const submit = (content: string) => {
    const c = content.trim()
    if (!c || busy || link.conn !== "open" || !agent) return
    setItems((cur) => [...cur, { kind: "user", text: c }])
    setText("")
    setBusy(true)
    newRef.current = !convRef.current
    link.send({ type: "message", agent: agent.id, conversation: convRef.current, text: c })
  }
  const onSubmit = (e: FormEvent) => {
    e.preventDefault()
    submit(text)
  }
  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault()
      submit(text)
    }
  }
  const answer = (id: string, a: string) => {
    const v = a.trim()
    if (!v) return
    patch((i) => i.kind === "ask" && i.id === id, (i) => ({ ...i, answer: v }) as Item)
    link.send({ type: "answer", conversation: convRef.current, id, text: v })
  }
  const decide = (id: string, ok: boolean) => {
    patch((i) => i.kind === "confirm" && i.id === id, (i) => ({ ...i, decision: ok }) as Item)
    link.send({ type: "approve", conversation: convRef.current, id, ok })
  }
  const unreadOf = (id: string) => notes.data?.items.some((n) => !n.read && n.agent_id === id) ?? false

  if (agents.isLoading) return <Spinner />
  if (!agent) return null

  const methodLabel = (m: unknown) => t.agent.methods[String(m)] ?? String(m)
  const confirmText = (i: Extract<Item, { kind: "confirm" }>) => {
    if (i.tool === "record_payment")
      return t.agent.confirm.pay(String(i.labels.student ?? ""), money(Number(i.args.amount ?? 0)), methodLabel(i.args.method))
    if (i.tool === "enroll_students")
      return t.agent.confirm.enroll(((i.labels.students as string[] | undefined) ?? []).join(", "), String(i.labels.group ?? ""))
    if (i.tool === "update_lead")
      return t.agent.confirm.updateLead(
        String(i.labels.lead ?? ""),
        [t.agent.leadStatus[String(i.labels.status)], i.labels.note].filter(Boolean).join(" · "),
      )
    if (i.tool === "convert_lead") return t.agent.confirm.convertLead(String(i.labels.lead ?? ""))
    if (i.tool === "send_debt_reminders")
      return t.agent.confirm.remind(Number(i.labels.students ?? 0), Number(i.labels.messages ?? 0), String(i.labels.sample ?? ""))
    if (i.tool === "send_case_message")
      return t.agent.confirm.sendCase(String(i.labels.student ?? ""), String(i.labels.parent ?? ""), String(i.labels.text ?? ""))
    return t.agent.confirm.generic
  }

  return (
    <Card>
      <CardHeader className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            spacing={2}
            value={agent.id}
            onValueChange={(v) => v && onNavigate({ agent: v })}
            aria-label={t.agent.switcher}
            className="flex-wrap"
          >
            {agents.data?.map((a) => (
              <ToggleGroupItem key={a.id} value={a.id} className="relative">
                {a.name}
                {unreadOf(a.id) && <span className="absolute -top-1 -right-1 size-2 rounded-full bg-primary" aria-label={t.agent.bell.unread} />}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <div className="ml-auto flex items-center gap-1">
            <AgentsManager agents={agents.data ?? []} onCreated={(id) => onNavigate({ agent: id })} />
            <InfoHint help={t.help.agentSwitcher} side="left" />
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Select value={conversationId ?? ""} onValueChange={(v) => onNavigate({ agent: agent.id, conversation: v })}>
            <SelectTrigger className="w-full max-w-xs" aria-label={t.agent.history}>
              <SelectValue placeholder={t.agent.historyPlaceholder} />
            </SelectTrigger>
            <SelectContent>
              <SelectGroup>
                {history.data?.map((c) => (
                  <SelectItem key={c.id} value={c.id}>
                    {c.title || "…"}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
          <Button type="button" variant="outline" size="sm" onClick={() => onNavigate({ agent: agent.id })} disabled={!conversationId && items.length === 0}>
            <PlusIcon data-icon="inline-start" />
            {t.agent.newChat}
          </Button>
          <span className="ml-auto text-xs text-muted-foreground">
            {link.conn === "connecting" ? t.agent.connecting : agent.key_count > 1 ? t.agent.keysInTurn(agent.key_count) : (agent.key_label ?? "")}
          </span>
        </div>
        {!agent.ready && (
          <Alert>
            <AlertDescription>{agent.unsupported ? t.agent.unsupported : t.agent.notReady}</AlertDescription>
          </Alert>
        )}
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <div className="flex min-h-72 max-h-[60vh] flex-col gap-3 overflow-y-auto rounded-lg border bg-muted/30 p-3" role="log" aria-live="polite">
          {items.length === 0 && (
            <div className="m-auto flex max-w-md flex-col items-center gap-3 text-center">
              <SparklesIcon className="size-6 text-muted-foreground" />
              <p className="text-sm text-muted-foreground">{t.agent.empty}</p>
              <div className="flex flex-wrap justify-center gap-2">
                {t.agent.suggestions.map((s) => (
                  <Button key={s} type="button" variant="outline" size="sm" disabled={link.conn !== "open" || !agent.ready} onClick={() => submit(s)}>
                    {s}
                  </Button>
                ))}
              </div>
            </div>
          )}
          {items.map((i, n) => {
            switch (i.kind) {
              case "user":
                return (
                  <div key={n} className="ml-auto max-w-[85%] rounded-2xl rounded-br-sm bg-primary px-3 py-2 text-sm text-primary-foreground">
                    <p className="whitespace-pre-wrap">{i.text}</p>
                  </div>
                )
              case "assistant":
                return (
                  <div key={n} className="max-w-[85%] rounded-2xl rounded-bl-sm border bg-card px-3 py-2 text-sm">
                    <p className="whitespace-pre-wrap">{i.text}</p>
                  </div>
                )
              case "tool":
                return (
                  <div key={n} className="flex items-center gap-2 text-xs text-muted-foreground">
                    <WrenchIcon className="size-3.5" />
                    <span>{t.agent.tools[i.name] ?? i.name}</span>
                    <Badge variant={i.state === "error" ? "destructive" : "secondary"}>
                      {i.state === "running" && <Spinner data-icon="inline-start" />}
                      {t.agent.toolState[i.state]}
                    </Badge>
                  </div>
                )
              case "ask":
                return <AskCard key={n} item={i} onAnswer={answer} />
              case "confirm":
                return (
                  <Alert key={n} className="max-w-[90%]">
                    <AlertTitle className="flex items-center gap-1">
                      {t.agent.confirm.title}
                      <InfoHint help={t.help.agentConfirm} />
                    </AlertTitle>
                    <AlertDescription className="flex flex-col gap-3">
                      <span className="whitespace-pre-wrap">{confirmText(i)}</span>
                      {i.decision === undefined ? (
                        <div className="flex gap-2">
                          <Button type="button" size="sm" onClick={() => decide(i.id, true)}>
                            <CheckIcon data-icon="inline-start" />
                            {t.agent.confirm.approve}
                          </Button>
                          <Button type="button" size="sm" variant="outline" onClick={() => decide(i.id, false)}>
                            <XIcon data-icon="inline-start" />
                            {t.agent.confirm.decline}
                          </Button>
                        </div>
                      ) : (
                        <Badge variant={i.decision ? "default" : "secondary"} className="w-fit">
                          {i.decision ? t.agent.confirm.approved : t.agent.confirm.declined}
                        </Badge>
                      )}
                    </AlertDescription>
                  </Alert>
                )
              case "error":
                return (
                  <Alert key={n} variant="destructive" className="max-w-[90%]">
                    <AlertDescription className="flex flex-col gap-1">
                      <span>{t.agent.errors[i.code] ?? t.agent.errors.internal}</span>
                      {i.detail && <span className="text-xs break-words opacity-80">{t.agent.errorDetail(i.detail)}</span>}
                    </AlertDescription>
                  </Alert>
                )
              case "note":
                return (
                  <p key={n} className="text-center text-xs text-muted-foreground">
                    {i.text}
                  </p>
                )
            }
          })}
          {busy && (
            <div className="flex items-center gap-2 text-xs text-muted-foreground">
              <Spinner />
              {t.agent.working}
            </div>
          )}
          <div ref={endRef} />
        </div>

        {link.conn === "closed" && (
          <Alert variant="destructive">
            <AlertDescription className="flex flex-wrap items-center gap-2">
              <span className="mr-auto">{t.agent.disconnected}</span>
            </AlertDescription>
          </Alert>
        )}

        <form onSubmit={onSubmit} className="flex items-end gap-2">
          <Textarea
            value={text}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={onKey}
            rows={2}
            maxLength={4000}
            placeholder={t.agent.placeholder}
            disabled={link.conn !== "open" || !agent.ready}
            aria-label={t.agent.placeholder}
            className="min-h-0 flex-1 resize-none"
          />
          {busy ? (
            <Button type="button" variant="outline" onClick={() => link.send({ type: "cancel", conversation: convRef.current })}>
              <SquareIcon data-icon="inline-start" />
              {t.agent.stop}
            </Button>
          ) : (
            <Button type="submit" disabled={link.conn !== "open" || !agent.ready || !text.trim()}>
              <SendIcon data-icon="inline-start" />
              {t.agent.send}
            </Button>
          )}
        </form>
        <p className="text-xs text-muted-foreground">{t.agent.privacy}</p>
        <CredentialsDialog creds={creds} onClose={() => setCreds(null)} />
      </CardContent>
    </Card>
  )
}

/** Yordamchining savoli: tayyor tanlovlar va erkin javob */
function AskCard({ item, onAnswer }: { item: Extract<Item, { kind: "ask" }>; onAnswer: (id: string, a: string) => void }) {
  const t = useT()
  const [v, setV] = useState("")
  return (
    <Alert className="max-w-[90%]">
      <AlertTitle>{t.agent.ask.title}</AlertTitle>
      <AlertDescription className="flex flex-col gap-3">
        <span>{item.question}</span>
        {item.answer !== undefined ? (
          <Badge variant="secondary" className="w-fit">
            {t.agent.ask.answered(item.answer)}
          </Badge>
        ) : (
          <>
            {item.choices.length > 0 && (
              <div className="flex flex-wrap gap-2">
                {item.choices.map((c) => (
                  <Button key={c} type="button" size="sm" variant="outline" onClick={() => onAnswer(item.id, c)}>
                    {c}
                  </Button>
                ))}
              </div>
            )}
            <form
              className="flex gap-2"
              onSubmit={(e) => {
                e.preventDefault()
                onAnswer(item.id, v)
              }}
            >
              <Input value={v} onChange={(e) => setV(e.target.value)} maxLength={1000} aria-label={t.agent.ask.answer} placeholder={t.agent.ask.answer} />
              <Button type="submit" size="sm" disabled={!v.trim()}>
                {t.agent.ask.submit}
              </Button>
            </form>
          </>
        )}
      </AlertDescription>
    </Alert>
  )
}
