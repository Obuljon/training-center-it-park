import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute, Link } from "@tanstack/react-router"
import { ArrowRightIcon, BotIcon, InboxIcon, MessageSquareIcon, PencilIcon, PlusIcon, Trash2Icon } from "lucide-react"
import { useState, type FormEvent, type ReactNode } from "react"
import { toast } from "sonner"

import { ChatInterestsTab } from "@/components/chat-interests"
import { InfoHint, LabelInfo, TitleInfo, type Help } from "@/components/info-hint"
import { EmptyState, PageHeader, TableSkeleton } from "@/components/page"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldContent, FieldDescription, FieldGroup, FieldLabel, FieldSet } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Progress } from "@/components/ui/progress"
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from "@/components/ui/sheet"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { PROVIDER_NAMES } from "@/components/key-chat"
import { useT } from "@/i18n"
import {
  api,
  errorMessage,
  type ChatMessageRow,
  type ChatOverview,
  type ChatSession,
  type FaqInput,
  type FaqItem,
  type Lead,
} from "@/lib/api"
import { useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/chatbot")({ component: Chatbot })

function Chatbot() {
  const t = useT()
  return (
    <>
      <PageHeader title={t.chatbot.title} description={t.chatbot.desc} />
      <Tabs defaultValue="overview">
        <TabsList>
          <TabsTrigger value="overview">{t.chatbot.tabOverview}</TabsTrigger>
          <TabsTrigger value="sessions">{t.chatbot.tabSessions}</TabsTrigger>
          <TabsTrigger value="interests">{t.chatbot.tabInterests}</TabsTrigger>
          <TabsTrigger value="leads">{t.chatbot.tabLeads}</TabsTrigger>
          <TabsTrigger value="faq">{t.chatbot.tabFaq}</TabsTrigger>
        </TabsList>
        <TabsContent value="overview" className="flex flex-col gap-4 pt-2">
          <Overview />
        </TabsContent>
        <TabsContent value="sessions" className="pt-2">
          <Sessions />
        </TabsContent>
        <TabsContent value="interests" className="pt-2">
          <ChatInterestsTab />
        </TabsContent>
        <TabsContent value="leads" className="pt-2">
          <ChatLeads />
        </TabsContent>
        <TabsContent value="faq" className="pt-2">
          <Faq />
        </TabsContent>
      </Tabs>
    </>
  )
}

// ── Umumiy ──

function Stat({ label, value }: { label: string; value: number }) {
  return (
    <Card>
      <CardHeader>
        <CardDescription>{label}</CardDescription>
        <CardTitle className="text-2xl tabular-nums">{value}</CardTitle>
      </CardHeader>
    </Card>
  )
}

function ConfigRow({ label, help, children }: { label: string; help: Help; children: ReactNode }) {
  return (
    <TableRow>
      <TableCell className="pl-4">
        <div className="flex items-center gap-1 text-muted-foreground">
          {label}
          <InfoHint help={help} side="right" />
        </div>
      </TableCell>
      <TableCell className="pr-4 text-right font-medium">{children}</TableCell>
    </TableRow>
  )
}

function Overview() {
  const t = useT()
  const c = t.chatbot
  const { data: o, isLoading } = useQuery({
    queryKey: ["chat", "overview"],
    queryFn: () => api.get<ChatOverview>("/chat/overview").then((r) => r.data),
    refetchInterval: 30_000,
  })
  if (isLoading || !o) return <TableSkeleton rows={4} />

  const llm = o.provider !== "faq"
  const providerName = llm ? (PROVIDER_NAMES[o.provider as keyof typeof PROVIDER_NAMES] ?? o.provider) : c.providerFaq
  const used = o.today.llm_requests
  const exhausted = llm && used >= o.daily_limit
  const misconfigured = o.provider_configured === "anthropic" && !o.api_key_set

  return (
    <>
      <Card>
        <CardHeader>
          <CardTitle>
            <TitleInfo help={t.help.chatUsage}>{c.usageTitle}</TitleInfo>
          </CardTitle>
          <CardDescription>{llm ? c.usageOf(used, o.daily_limit) : c.usageOff}</CardDescription>
          <CardAction>
            <Badge variant={llm ? "default" : "secondary"}>{providerName}</Badge>
          </CardAction>
        </CardHeader>
        {llm && (
          <CardContent className="flex flex-col gap-2">
            <Progress value={Math.min(100, (used / Math.max(1, o.daily_limit)) * 100)} aria-label={c.usageTitle} />
            {exhausted && <p className="text-sm text-muted-foreground">{c.usageExhausted}</p>}
          </CardContent>
        )}
      </Card>

      {!llm && !misconfigured && (
        <Alert>
          <BotIcon />
          <AlertDescription>{c.pickKeyHint}</AlertDescription>
        </Alert>
      )}

      {misconfigured && (
        <Alert>
          <BotIcon />
          <AlertDescription>{c.providerMisconfigured}</AlertDescription>
        </Alert>
      )}

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-5">
        <Stat label={c.faqReplies} value={o.today.faq_replies} />
        <Stat label={c.llmErrors} value={o.today.llm_errors} />
        <Stat label={c.sessionsToday} value={o.sessions_today} />
        <Stat label={c.sessions30d} value={o.sessions_30d} />
        <Stat label={c.leads30d} value={o.chatbot_leads_30d} />
      </div>

      <Card className="pb-0">
        <CardHeader>
          <CardTitle>{c.configTitle}</CardTitle>
          <CardDescription>{c.configDesc}</CardDescription>
        </CardHeader>
        <CardContent className="px-0">
          <Table>
            <TableBody>
              <ConfigRow label={c.provider} help={t.help.chatProvider}>
                {providerName}
              </ConfigRow>
              <ConfigRow label={c.keyUsed} help={t.help.chatKey}>
                {o.chat_key ? o.chat_key.label : c.keyNone}
              </ConfigRow>
              <ConfigRow label={c.model} help={t.help.chatModel}>
                <code className="text-sm">{o.model}</code>
              </ConfigRow>
              <ConfigRow label={c.dailyLimit} help={t.help.chatDailyLimit}>
                {c.perDay(o.daily_limit)}
              </ConfigRow>
              <ConfigRow label={c.rateLimit} help={t.help.chatRateLimit}>
                {c.perMinute(o.rate_limit_per_minute)}
              </ConfigRow>
              <ConfigRow label={c.limitsBackend} help={t.help.chatLimitsBackend}>
                {o.limits_backend === "redis" ? c.backendRedis : c.backendMemory}
              </ConfigRow>
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </>
  )
}

// ── Suhbatlar ──

function Sessions() {
  const t = useT()
  const c = t.chatbot
  const { dateTime } = useFmt()
  const [open, setOpen] = useState<ChatSession | null>(null)
  const { data, isLoading } = useQuery({
    queryKey: ["chat", "sessions"],
    queryFn: () => api.get<ChatSession[]>("/chat/sessions").then((r) => r.data),
  })
  if (isLoading) return <TableSkeleton />
  if (!data?.length) return <EmptyState icon={<MessageSquareIcon />} title={c.emptySessions} description={c.emptySessionsDesc} />

  return (
    <>
      <Card className="py-0">
        <CardContent className="px-0">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead className="pl-4">
                  <TitleInfo help={t.help.chatSessions}>{c.firstQuestion}</TitleInfo>
                </TableHead>
                <TableHead>{c.lang}</TableHead>
                <TableHead>{c.messages}</TableHead>
                <TableHead>{c.lead}</TableHead>
                <TableHead>{c.lastActivity}</TableHead>
                <TableHead className="pr-4" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {data.map((s) => (
                <TableRow key={s.id}>
                  <TableCell className="max-w-80 truncate pl-4">{s.first_message ?? "—"}</TableCell>
                  <TableCell>
                    <Badge variant="outline">{s.lang.toUpperCase()}</Badge>
                  </TableCell>
                  <TableCell className="tabular-nums">{s.message_count}</TableCell>
                  <TableCell>{s.lead_name ? <Badge>{s.lead_name}</Badge> : "—"}</TableCell>
                  <TableCell className="text-muted-foreground">{dateTime(s.last_at)}</TableCell>
                  <TableCell className="pr-4 text-right">
                    <Button size="sm" variant="outline" onClick={() => setOpen(s)}>
                      {c.open}
                    </Button>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
      {open && <Transcript session={open} onClose={() => setOpen(null)} />}
    </>
  )
}

function Transcript({ session, onClose }: { session: ChatSession; onClose: () => void }) {
  const t = useT()
  const c = t.chatbot
  const { dateTime } = useFmt()
  const { data, isLoading } = useQuery({
    queryKey: ["chat", "session", session.id],
    queryFn: () => api.get<ChatMessageRow[]>(`/chat/sessions/${session.id}`).then((r) => r.data),
  })
  return (
    <Sheet open onOpenChange={(o) => !o && onClose()}>
      <SheetContent className="w-full overflow-y-auto sm:max-w-lg">
        <SheetHeader>
          <SheetTitle>{c.transcript}</SheetTitle>
          <SheetDescription>
            {c.started}: {dateTime(session.created_at)}. {c.transcriptDesc}
          </SheetDescription>
        </SheetHeader>
        <div className="flex flex-col gap-3 px-4 pb-4">
          {isLoading ? (
            <TableSkeleton rows={4} />
          ) : (
            data?.map((m) => (
              <div key={m.id} className={m.role === "user" ? "flex flex-col items-end gap-1" : "flex flex-col items-start gap-1"}>
                <div
                  className={
                    m.role === "user"
                      ? "max-w-[85%] rounded-lg bg-primary px-3 py-2 text-sm whitespace-pre-line text-primary-foreground"
                      : "max-w-[85%] rounded-lg bg-muted px-3 py-2 text-sm whitespace-pre-line"
                  }
                >
                  {m.content}
                </div>
                <span className="text-xs text-muted-foreground">
                  {m.role === "user" ? c.user : c.bot}
                  {m.provider && ` · ${m.provider === "faq" ? c.viaFaq : c.viaLlm}`} · {dateTime(m.created_at)}
                </span>
              </div>
            ))
          )}
        </div>
      </SheetContent>
    </Sheet>
  )
}

// ── Chat orqali arizalar ──

function ChatLeads() {
  const t = useT()
  const c = t.chatbot
  const { dateTime } = useFmt()
  const { data, isLoading } = useQuery({
    queryKey: ["leads", "chatbot"],
    queryFn: () => api.get<Lead[]>("/leads", { params: { source: "chatbot" } }).then((r) => r.data),
  })
  if (isLoading) return <TableSkeleton />

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between gap-2">
        <TitleInfo help={t.help.chatLeads}>
          <span className="text-sm text-muted-foreground">{t.help.chatLeads.title}</span>
        </TitleInfo>
        <Button variant="outline" size="sm" asChild>
          <Link to="/leads">
            {c.allLeads}
            <ArrowRightIcon data-icon="inline-end" />
          </Link>
        </Button>
      </div>
      {!data?.length ? (
        <EmptyState icon={<InboxIcon />} title={c.emptyLeads} />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">{t.leads.name}</TableHead>
                  <TableHead>{t.leads.phone}</TableHead>
                  <TableHead>{t.leads.time}</TableHead>
                  <TableHead className="pr-4">{t.leads.status}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.map((l) => (
                  <TableRow key={l.id}>
                    <TableCell className="pl-4 font-medium">{l.full_name}</TableCell>
                    <TableCell>
                      <a href={`tel:${l.phone}`} className="hover:underline">
                        {l.phone}
                      </a>
                    </TableCell>
                    <TableCell className="text-muted-foreground">{dateTime(l.created_at)}</TableCell>
                    <TableCell className="pr-4">
                      <Badge variant={l.status === "new" ? "default" : "secondary"}>{t.leadStatus[l.status]}</Badge>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      )}
    </div>
  )
}

// ── FAQ ──

const LANGS = ["uz", "ru", "en"] as const
type L = (typeof LANGS)[number]

function Faq() {
  const t = useT()
  const c = t.chatbot
  const [editing, setEditing] = useState<FaqItem | "new" | null>(null)
  const { data, isLoading } = useQuery({
    queryKey: ["faq"],
    queryFn: () => api.get<FaqItem[]>("/faq").then((r) => r.data),
  })

  return (
    <div className="flex flex-col gap-4">
      <div className="flex justify-end">
        <Button onClick={() => setEditing("new")}>
          <PlusIcon data-icon="inline-start" />
          {c.faqAdd}
        </Button>
      </div>
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<MessageSquareIcon />} title={c.faqEmpty} description={c.faqEmptyDesc} />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="w-12 pl-4">#</TableHead>
                  <TableHead>{c.question}</TableHead>
                  <TableHead>{c.published}</TableHead>
                  <TableHead className="pr-4" />
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.map((f) => (
                  <TableRow key={f.id}>
                    <TableCell className="pl-4 text-muted-foreground tabular-nums">{f.position}</TableCell>
                    <TableCell className="max-w-md">
                      <div className="flex flex-col gap-0.5">
                        <span className="truncate font-medium">{f.question_uz}</span>
                        <span className="truncate text-sm text-muted-foreground">{f.answer_uz}</span>
                      </div>
                    </TableCell>
                    <TableCell>
                      <div className="flex flex-wrap gap-1">
                        <Badge variant={f.is_published ? "default" : "outline"}>{f.is_published ? c.published : c.draft}</Badge>
                        {/TODO/.test(`${f.answer_uz}${f.answer_ru}${f.answer_en}`) && <Badge variant="destructive">{c.todoBadge}</Badge>}
                      </div>
                    </TableCell>
                    <TableCell className="pr-4 text-right">
                      <Button size="sm" variant="outline" onClick={() => setEditing(f)}>
                        <PencilIcon data-icon="inline-start" />
                        {t.common.edit}
                      </Button>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      )}
      {editing && (
        <FaqSheet
          item={editing === "new" ? null : editing}
          nextPosition={(data?.reduce((m, f) => Math.max(m, f.position), 0) ?? 0) + 10}
          onClose={() => setEditing(null)}
        />
      )}
    </div>
  )
}

function FaqSheet({ item, nextPosition, onClose }: { item: FaqItem | null; nextPosition: number; onClose: () => void }) {
  const t = useT()
  const c = t.chatbot
  const qc = useQueryClient()
  const [lang, setLang] = useState<L>("uz")
  const [f, setF] = useState<FaqInput>(
    item ?? {
      position: nextPosition,
      question_uz: "",
      question_ru: "",
      question_en: "",
      answer_uz: "",
      answer_ru: "",
      answer_en: "",
      keywords: "",
      is_published: false,
    },
  )
  const set = <K extends keyof FaqInput>(k: K, v: FaqInput[K]) => setF((s) => ({ ...s, [k]: v }))
  const done = (msg: string) => {
    toast.success(msg)
    qc.invalidateQueries({ queryKey: ["faq"] })
    onClose()
  }
  const save = useMutation({
    mutationFn: () => (item ? api.put(`/faq/${item.id}`, f) : api.post("/faq", f)),
    onSuccess: () => done(c.saved),
    onError: (e) => toast.error(errorMessage(e)),
  })
  const remove = useMutation({
    mutationFn: () => api.delete(`/faq/${item!.id}`),
    onSuccess: () => done(c.deleted),
    onError: (e) => toast.error(errorMessage(e)),
  })
  const onSubmit = (e: FormEvent) => {
    e.preventDefault()
    // Bo'sh tilni ko'rsatamiz — server baribir rad etadi
    const missing = LANGS.find((l) => !f[`question_${l}`].trim() || !f[`answer_${l}`].trim())
    if (missing) {
      setLang(missing)
      return
    }
    save.mutate()
  }
  const q = `question_${lang}` as const
  const a = `answer_${lang}` as const

  return (
    <Sheet open onOpenChange={(o) => !o && onClose()}>
      <SheetContent className="w-full overflow-y-auto sm:max-w-xl">
        <SheetHeader>
          <SheetTitle>{item ? c.faqEdit : c.faqNew}</SheetTitle>
          <SheetDescription>{c.faqSheetDesc}</SheetDescription>
        </SheetHeader>
        <form onSubmit={onSubmit} className="flex flex-col gap-6 px-4">
          <ToggleGroup type="single" variant="outline" value={lang} onValueChange={(v) => v && setLang(v as L)}>
            {LANGS.map((l) => (
              <ToggleGroupItem key={l} value={l}>
                {t.lang[l]}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <FieldGroup>
            <Field>
              <LabelInfo htmlFor="faq-q" help={t.help.faqQuestion}>
                {c.question} ({lang.toUpperCase()})
              </LabelInfo>
              <Input id="faq-q" value={f[q]} onChange={(e) => set(q, e.target.value)} required minLength={2} maxLength={300} />
            </Field>
            <Field>
              <LabelInfo htmlFor="faq-a" help={t.help.faqAnswer}>
                {c.answer} ({lang.toUpperCase()})
              </LabelInfo>
              <Textarea id="faq-a" rows={6} value={f[a]} onChange={(e) => set(a, e.target.value)} required minLength={2} maxLength={3000} />
            </Field>
            <Field>
              <LabelInfo htmlFor="faq-k" help={t.help.faqKeywords}>
                {c.keywords}
              </LabelInfo>
              <Input
                id="faq-k"
                value={f.keywords}
                placeholder={c.keywordsPlaceholder}
                maxLength={1000}
                onChange={(e) => set("keywords", e.target.value)}
              />
            </Field>
            <Field>
              <LabelInfo htmlFor="faq-p" help={t.help.faqPosition}>
                {c.position}
              </LabelInfo>
              <Input
                id="faq-p"
                type="number"
                min={0}
                max={100000}
                className="w-32"
                value={f.position}
                onChange={(e) => set("position", Number(e.target.value))}
              />
            </Field>
            <FieldSet>
              <Field orientation="horizontal">
                <Switch id="faq-pub" checked={f.is_published} onCheckedChange={(v) => set("is_published", v)} />
                <FieldContent>
                  <div className="flex items-center gap-1">
                    <FieldLabel htmlFor="faq-pub">{c.publishedLabel}</FieldLabel>
                    <InfoHint help={t.help.faqPublished} />
                  </div>
                  <FieldDescription>{f.is_published ? c.published : c.draft}</FieldDescription>
                </FieldContent>
              </Field>
            </FieldSet>
          </FieldGroup>
          <SheetFooter className="flex-row justify-between px-0">
            {item ? (
              <AlertDialog>
                <AlertDialogTrigger asChild>
                  <Button type="button" variant="outline">
                    <Trash2Icon data-icon="inline-start" />
                    {t.common.delete}
                  </Button>
                </AlertDialogTrigger>
                <AlertDialogContent>
                  <AlertDialogHeader>
                    <AlertDialogTitle>{c.deleteConfirm}</AlertDialogTitle>
                    <AlertDialogDescription>{c.deleteConfirmDesc}</AlertDialogDescription>
                  </AlertDialogHeader>
                  <AlertDialogFooter>
                    <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                    <AlertDialogAction variant="destructive" onClick={() => remove.mutate()}>
                      {t.common.delete}
                    </AlertDialogAction>
                  </AlertDialogFooter>
                </AlertDialogContent>
              </AlertDialog>
            ) : (
              <span />
            )}
            <Button type="submit" disabled={save.isPending}>
              {save.isPending && <Spinner data-icon="inline-start" />}
              {t.common.save}
            </Button>
          </SheetFooter>
        </form>
      </SheetContent>
    </Sheet>
  )
}
