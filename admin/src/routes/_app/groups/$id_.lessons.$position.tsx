import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link, createFileRoute, useBlocker, useNavigate } from "@tanstack/react-router"
import { ArrowLeftIcon, ArrowRightIcon, BookOpenIcon, SaveIcon, SparklesIcon, UploadIcon } from "lucide-react"
import { useRef, useState } from "react"
import { toast } from "sonner"

import { LabelInfo } from "@/components/info-hint"
import { hasMarks, LessonAssist } from "@/components/lesson-assist"
import { AudioRow, useLessonAudio } from "@/components/lesson-audio"
import { LessonChat } from "@/components/lesson-chat"
import { LessonAudioPlayer } from "@/components/lesson-audio-player"
import { EmptyState, TableSkeleton } from "@/components/page"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Field, FieldGroup } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Textarea } from "@/components/ui/textarea"
import { useT } from "@/i18n"
import { api, errorMessage, type Group, type PlanExtract, type PlanItem } from "@/lib/api"

export const Route = createFileRoute("/_app/groups/$id_/lessons/$position")({ component: Page })

const ACCEPT = ".pdf,.docx,.txt,.md,application/pdf,application/vnd.openxmlformats-officedocument.wordprocessingml.document,text/plain"

type Draft = Pick<PlanItem, "title" | "content" | "source" | "file_name">
const fields = ({ title, content, source, file_name }: Draft): Draft => ({ title, content, source, file_name })

function Page() {
  const { id, position } = Route.useParams()
  const plan = useQuery({ queryKey: ["plan", id], queryFn: () => api.get<PlanItem[]>(`/groups/${id}/plan`).then((r) => r.data) })
  const group = useQuery({ queryKey: ["group", id], queryFn: () => api.get<Group>(`/groups/${id}`).then((r) => r.data) })
  const error = plan.error ?? group.error
  // Begona guruh yoki server xatosi: cheksiz yuklanish o'rniga sababi ko'rsatiladi
  if (error) return <EmptyState icon={<BookOpenIcon />} title={errorMessage(error)} />
  if (!plan.data || !group.data) return <TableSkeleton rows={4} />
  // Yangi dars — ro'yxat oxirida; noto'g'ri raqam ham shunga tushadi
  const n = Math.min(Math.max(1, Math.trunc(Number(position)) || 1), plan.data.length + 1)
  return <Editor key={`${id}-${n}`} groupId={id} groupName={group.data.name} canEdit={group.data.status !== "cancelled"} n={n} items={plan.data} />
}

function Editor({ groupId, groupName, canEdit, n, items }: { groupId: string; groupName: string; canEdit: boolean; n: number; items: PlanItem[] }) {
  const t = useT()
  const qc = useQueryClient()
  const navigate = useNavigate()
  const saved = items[n - 1]
  const [draft, setDraft] = useState<Draft>(saved ? fields(saved) : { title: "", content: "", source: "manual", file_name: null })
  const [dirty, setDirty] = useState(false)
  const fileRef = useRef<HTMLInputElement>(null)
  const { overview, generate } = useLessonAudio(groupId, !!saved)
  const [listening, setListening] = useState<string | null>(null)
  // AI yordamchi: "button" — tugmadan, {force} — audio yaratishdan oldin so'ralganda
  const [assisting, setAssisting] = useState<"button" | { force: boolean }>()
  const patch = (p: Partial<Draft>) => {
    setDraft((d) => ({ ...d, ...p }))
    setDirty(true)
  }
  const blocker = useBlocker({ shouldBlockFn: () => dirty, enableBeforeUnload: () => dirty, withResolver: true })

  const save = useMutation({
    mutationFn: async (content?: string) => {
      // Eng yangi ro'yxat olinadi: boshqa darslardagi o'zgarishlar ustidan yozilmasin
      const latest = (await api.get<PlanItem[]>(`/groups/${groupId}/plan`)).data.map(fields)
      latest[n - 1] = content === undefined ? draft : { ...draft, content }
      return (await api.put<PlanItem[]>(`/groups/${groupId}/plan`, { items: latest })).data
    },
    onSuccess: (data) => {
      setDirty(false)
      setDraft(fields(data[n - 1]))
      qc.setQueryData(["plan", groupId], data)
      void qc.invalidateQueries({ queryKey: ["plan-audio", groupId] })
      toast.success(t.plan.saved)
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const attach = useMutation({
    mutationFn: (file: File) => {
      const fd = new FormData()
      fd.append("file", file)
      return api.post<PlanExtract>(`/groups/${groupId}/plan/extract`, fd).then((r) => r.data)
    },
    // Mavjud matn o'chmaydi, ostiga qo'shiladi
    onSuccess: (r) => {
      patch({ content: draft.content.trim() ? `${draft.content.trim()}\n\n${r.text}` : r.text, source: r.source, file_name: r.file_name })
      toast.success(t.plan.attached(r.file_name))
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const go = (position: number) => navigate({ to: "/groups/$id/lessons/$position", params: { id: groupId, position: String(position) } })
  const audio = overview?.items[n - 1]

  return (
    <>
      <Button variant="ghost" size="sm" className="self-start" asChild>
        <Link to="/groups/$id" params={{ id: groupId }} search={{ tab: "plan" }}>
          <ArrowLeftIcon data-icon="inline-start" />
          {t.plan.back}
        </Link>
      </Button>
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="flex flex-col gap-1">
          <h1 className="text-2xl font-semibold tracking-tight">{t.plan.lessonNo(n)}</h1>
          <p className="text-sm text-muted-foreground">{dirty ? t.plan.unsaved : groupName}</p>
        </div>
        {canEdit && (
          <div className="flex flex-wrap items-center gap-2">
            <input
              ref={fileRef}
              type="file"
              accept={ACCEPT}
              className="hidden"
              onChange={(e) => {
                const file = e.target.files?.[0]
                if (file) attach.mutate(file)
                e.target.value = ""
              }}
            />
            <Button type="button" variant="outline" disabled={!draft.content.trim()} onClick={() => setAssisting("button")}>
              <SparklesIcon data-icon="inline-start" />
              {t.assist.button}
            </Button>
            <Button type="button" variant="outline" disabled={attach.isPending} onClick={() => fileRef.current?.click()}>
              {attach.isPending ? <Spinner data-icon="inline-start" /> : <UploadIcon data-icon="inline-start" />}
              {t.plan.attachFile}
            </Button>
            <Button type="button" disabled={!dirty || !draft.title.trim() || save.isPending} onClick={() => save.mutate(undefined)}>
              {save.isPending ? <Spinner data-icon="inline-start" /> : <SaveIcon data-icon="inline-start" />}
              {t.common.save}
            </Button>
          </div>
        )}
      </div>
      <Card>
        <CardContent>
          <FieldGroup>
            <Field>
              <LabelInfo htmlFor="lesson-title" help={t.help.planTitle}>
                {t.plan.titleLabel}
              </LabelInfo>
              <Input
                id="lesson-title"
                maxLength={120}
                placeholder={t.plan.titlePlaceholder}
                value={draft.title}
                readOnly={!canEdit}
                onChange={(e) => patch({ title: e.target.value })}
              />
            </Field>
            <Field>
              <LabelInfo htmlFor="lesson-content" help={t.help.planContent}>
                {t.plan.contentLabel}
              </LabelInfo>
              <Textarea
                id="lesson-content"
                className="min-h-[50svh] text-base leading-7"
                placeholder={t.plan.contentPlaceholder}
                value={draft.content}
                readOnly={!canEdit}
                onChange={(e) => patch({ content: e.target.value })}
              />
            </Field>
          </FieldGroup>
        </CardContent>
      </Card>
      <LessonChat
        groupId={groupId}
        position={n}
        lesson={{ title: draft.title, content: draft.content }}
        canEdit={canEdit}
        onApply={patch}
      />
      {dirty
        ? draft.content.trim() && <p className="text-sm text-muted-foreground">{t.audio.saveFirst}</p>
        : audio?.position === n && (
            <AudioRow
              state={audio}
              max={overview!.max_chars}
              canEdit={canEdit}
              pending={generate.isPending}
              onGenerate={(force) => {
                // Belgilanmagan matnda talaffuz adashishi mumkin — avval yordam taklif qilinadi
                if (canEdit && !hasMarks(draft.content)) setAssisting({ force })
                else generate.mutate({ position: n, force })
              }}
              onListen={() => setListening(audio.audio_id)}
            />
          )}
      <div className="flex flex-wrap justify-between gap-2">
        <Button variant="outline" disabled={n <= 1} onClick={() => go(n - 1)}>
          <ArrowLeftIcon data-icon="inline-start" />
          {t.plan.prev}
        </Button>
        <Button variant="outline" disabled={n >= items.length} onClick={() => go(n + 1)}>
          {t.plan.next}
          <ArrowRightIcon data-icon="inline-end" />
        </Button>
      </div>
      <LessonAudioPlayer audioId={listening} title={draft.title || t.plan.lessonNo(n)} onClose={() => setListening(null)} />

      <LessonAssist
        groupId={groupId}
        content={draft.content}
        open={!!assisting}
        onClose={() => setAssisting(undefined)}
        onSkip={typeof assisting === "object" ? () => generate.mutate({ position: n, force: assisting.force }) : undefined}
        onApply={(content) => {
          if (typeof assisting !== "object") return patch({ content })
          const { force } = assisting
          save.mutate(content, { onSuccess: () => generate.mutate({ position: n, force }) })
        }}
      />

      <AlertDialog open={blocker.status === "blocked"}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t.plan.leaveTitle}</AlertDialogTitle>
            <AlertDialogDescription>{t.plan.leaveDesc}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel onClick={() => blocker.reset?.()}>{t.plan.stay}</AlertDialogCancel>
            <AlertDialogAction onClick={() => blocker.proceed?.()}>{t.plan.leave}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
