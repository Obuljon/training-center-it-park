import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { BellOffIcon, ScanSearchIcon, SendIcon, ShieldAlertIcon, SparklesIcon, XIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { InfoHint, LabelInfo } from "@/components/info-hint"
import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldGroup } from "@/components/ui/field"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useT } from "@/i18n"
import { api, errorMessage, type AgentCase, type CaseSeverity, type NotificationsStatus } from "@/lib/api"
import { useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/cases")({ component: Cases })

const STATUSES = ["pending_approval", "reply_review", "awaiting_reply", "closed", "rejected"] as const

const SEVERITY_TONE: Record<CaseSeverity, "secondary" | "outline" | "destructive"> = {
  low: "secondary",
  medium: "outline",
  high: "destructive",
}

function Cases() {
  const t = useT()
  const qc = useQueryClient()
  const [filter, setFilter] = useState("all")
  const { data, isLoading } = useQuery({
    queryKey: ["cases", filter],
    queryFn: () =>
      api.get<AgentCase[]>("/agent/cases", { params: { status: filter === "all" ? undefined : filter } }).then((r) => r.data),
    refetchInterval: 15_000,
  })
  const { data: tg } = useQuery({
    queryKey: ["notifications", "status"],
    queryFn: () => api.get<NotificationsStatus>("/notifications/status").then((r) => r.data),
    staleTime: 60_000,
  })
  const run = useMutation({
    mutationFn: () => api.post<{ opened: number }>("/agent/cases/run").then((r) => r.data),
    onSuccess: (r) => {
      toast.success(t.cases.found(r.opened))
      void qc.invalidateQueries({ queryKey: ["cases"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <>
      <PageHeader
        title={t.cases.title}
        description={t.cases.desc}
        actions={
          <div className="flex items-center gap-1">
            <Button variant="outline" onClick={() => run.mutate()} disabled={run.isPending}>
              <ScanSearchIcon data-icon="inline-start" />
              {t.cases.run}
            </Button>
            <InfoHint help={t.help.caseRun} side="bottom" />
          </div>
        }
      />
      {tg && !tg.enabled && (
        <Alert>
          <BellOffIcon />
          <AlertDescription>{t.cases.telegramOff}</AlertDescription>
        </Alert>
      )}
      <div className="flex items-center gap-1">
        <ToggleGroup type="single" variant="outline" spacing={1} className="flex-wrap" value={filter} onValueChange={(v) => v && setFilter(v)}>
          <ToggleGroupItem value="all">{t.cases.all}</ToggleGroupItem>
          {STATUSES.map((s) => (
            <ToggleGroupItem key={s} value={s}>
              {t.caseStatus[s]}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <InfoHint help={t.help.caseApproval} side="bottom" />
      </div>
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<ShieldAlertIcon />} title={t.cases.empty} description={t.cases.emptyDesc} />
      ) : (
        <div className="flex flex-col gap-4">
          {data.map((c) => (
            <CaseCard key={`${c.id}:${c.status}`} c={c} />
          ))}
        </div>
      )}
    </>
  )
}

function CaseCard({ c }: { c: AgentCase }) {
  const t = useT()
  const { dateTime, date } = useFmt()
  const qc = useQueryClient()
  const [draft, setDraft] = useState(c.draft_text)
  const [reply, setReply] = useState("")
  const [answer, setAnswer] = useState(c.suggested_reply ?? "")

  const act = (path: string, body: object, ok: string) =>
    api.post(`/agent/cases/${c.id}/${path}`, body).then(() => {
      toast.success(ok)
      void qc.invalidateQueries({ queryKey: ["cases"] })
    })
  const send = useMutation({ mutationFn: () => act("send", { text: draft }, t.cases.sent), onError: (e) => toast.error(errorMessage(e)) })
  const reject = useMutation({ mutationFn: () => act("reject", {}, t.cases.rejected), onError: (e) => toast.error(errorMessage(e)) })
  const close = useMutation({ mutationFn: () => act("close", {}, t.cases.closedToast), onError: (e) => toast.error(errorMessage(e)) })
  const saveReply = useMutation({ mutationFn: () => act("reply", { text: reply }, t.cases.replySaved), onError: (e) => toast.error(errorMessage(e)) })
  const sendAnswer = useMutation({ mutationFn: () => act("answer", { text: answer }, t.cases.sent), onError: (e) => toast.error(errorMessage(e)) })
  const busy = send.isPending || reject.isPending || close.isPending || saveReply.isPending || sendAnswer.isPending

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex flex-wrap items-center gap-2">
          {c.student_name}
          <StatusBadge status={c.status === "reply_review" ? "pending" : c.status}>{t.caseStatus[c.status]}</StatusBadge>
          {c.severity && <Badge variant={SEVERITY_TONE[c.severity]}>{t.caseSeverity[c.severity]}</Badge>}
          {(c.delivery === "failed" || c.delivery === "expired") && <Badge variant="destructive">{t.cases.notDelivered}</Badge>}
        </CardTitle>
        <CardDescription>
          {c.course_name} · {c.group_name} · {t.cases.absentRow(c.absent_count)}
        </CardDescription>
        <CardDescription>
          {t.cases.to}: {c.parent_name} ({c.parent_phone}) · {c.language.toUpperCase()} · {dateTime(c.created_at)}
        </CardDescription>
      </CardHeader>
      <CardContent>
        <FieldGroup>
          {c.status === "pending_approval" ? (
            <Field>
              <div className="flex flex-wrap items-center gap-2">
                <LabelInfo htmlFor={`d-${c.id}`} help={t.help.caseApproval}>
                  {t.cases.draft}
                </LabelInfo>
                <Badge variant="outline">
                  {c.ai_written ? <SparklesIcon data-icon="inline-start" /> : null}
                  {c.ai_written ? t.cases.aiWritten : t.cases.template}
                </Badge>
              </div>
              <Textarea id={`d-${c.id}`} rows={4} value={draft} onChange={(e) => setDraft(e.target.value)} />
            </Field>
          ) : (
            <Field>
              <div className="text-sm font-medium">{t.cases.sentText}</div>
              <p className="rounded-lg bg-muted p-3 text-sm whitespace-pre-wrap">{c.draft_text}</p>
            </Field>
          )}

          {c.status === "awaiting_reply" && (
            <Field>
              <LabelInfo htmlFor={`r-${c.id}`} help={t.help.caseReply}>
                {t.cases.replyField}
              </LabelInfo>
              <Textarea id={`r-${c.id}`} rows={3} value={reply} placeholder={t.cases.replyPlaceholder} onChange={(e) => setReply(e.target.value)} />
            </Field>
          )}

          {c.parent_reply && (
            <Field>
              <div className="text-sm font-medium">{t.cases.replyField}</div>
              <p className="rounded-lg bg-muted p-3 text-sm whitespace-pre-wrap">{c.parent_reply}</p>
              <div className="flex flex-wrap items-center gap-2 text-sm">
                {c.reason_kind && <Badge variant="outline">{t.caseReason[c.reason_kind]}</Badge>}
                {c.reason && (
                  <span className="text-muted-foreground">
                    {t.cases.reason}: {c.reason}
                  </span>
                )}
                {c.return_date && (
                  <span className="text-muted-foreground">
                    {t.cases.returnDate}: {date(c.return_date)}
                  </span>
                )}
                <InfoHint help={t.help.caseSeverity} />
              </div>
            </Field>
          )}

          {c.status === "reply_review" && (
            <Field>
              <LabelInfo htmlFor={`a-${c.id}`} help={t.help.caseApproval}>
                {t.cases.suggested}
              </LabelInfo>
              <Textarea id={`a-${c.id}`} rows={3} value={answer} onChange={(e) => setAnswer(e.target.value)} />
            </Field>
          )}

          {(c.status === "closed" || c.status === "rejected") && c.closed_note && (
            <p className="text-sm text-muted-foreground">
              {t.cases.note}: {c.closed_note}
            </p>
          )}
        </FieldGroup>
      </CardContent>
      {c.status !== "closed" && c.status !== "rejected" && (
        <CardFooter className="flex flex-wrap justify-end gap-2">
          {c.status === "pending_approval" && (
            <>
              <Button variant="outline" disabled={busy} onClick={() => reject.mutate()}>
                <XIcon data-icon="inline-start" />
                {t.cases.reject}
              </Button>
              <Button disabled={busy || !draft.trim()} onClick={() => send.mutate()}>
                <SendIcon data-icon="inline-start" />
                {t.cases.send}
              </Button>
            </>
          )}
          {c.status === "awaiting_reply" && (
            <>
              <Button variant="outline" disabled={busy} onClick={() => close.mutate()}>
                {t.cases.closeOnly}
              </Button>
              <Button disabled={busy || !reply.trim()} onClick={() => saveReply.mutate()}>
                <SparklesIcon data-icon="inline-start" />
                {t.cases.replySave}
              </Button>
            </>
          )}
          {c.status === "reply_review" && (
            <>
              <Button variant="outline" disabled={busy} onClick={() => close.mutate()}>
                {t.cases.closeOnly}
              </Button>
              <Button disabled={busy || !answer.trim()} onClick={() => sendAnswer.mutate()}>
                <SendIcon data-icon="inline-start" />
                {t.cases.answer}
              </Button>
            </>
          )}
        </CardFooter>
      )}
    </Card>
  )
}
