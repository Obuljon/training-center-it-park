import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  ArrowDownIcon,
  ArrowUpIcon,
  PlusIcon,
  SaveIcon,
  Trash2Icon,
  UploadIcon,
  Volume2Icon,
} from "lucide-react"
import { Link } from "@tanstack/react-router"
import { useEffect, useRef, useState } from "react"
import { toast } from "sonner"

import { InfoHint } from "@/components/info-hint"
import { AudioSummary, useLessonAudio } from "@/components/lesson-audio"
import { TableSkeleton } from "@/components/page"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage, type PlanExtract, type PlanItem } from "@/lib/api"

type Draft = { key: string; title: string; content: string; source: PlanItem["source"]; file_name: string | null }

let seq = 0
const newKey = () => `d${++seq}`
const toDraft = (i: Pick<PlanItem, "title" | "content" | "source" | "file_name">): Draft => ({
  key: newKey(),
  title: i.title,
  content: i.content,
  source: i.source,
  file_name: i.file_name,
})

const ACCEPT = ".pdf,.docx,.txt,.md,application/pdf,application/vnd.openxmlformats-officedocument.wordprocessingml.document,text/plain"

/** Guruhning dars rejasi: darslar ketma-ketligi, har birining nomi va konteksti (qo'lda yoki PDF/Word/matn fayldan). */
export function LessonPlan({ groupId, totalLessons, canEdit }: { groupId: string; totalLessons: number; canEdit: boolean }) {
  const t = useT()
  const qc = useQueryClient()
  const { data, isLoading } = useQuery({
    queryKey: ["plan", groupId],
    queryFn: () => api.get<PlanItem[]>(`/groups/${groupId}/plan`).then((r) => r.data),
  })
  const [items, setItems] = useState<Draft[]>([])
  const [dirty, setDirty] = useState(false)
  const importRef = useRef<HTMLInputElement>(null)
  const { overview, generateAll } = useLessonAudio(groupId, true)

  useEffect(() => {
    if (data && !dirty) setItems(data.map(toDraft))
  }, [data, dirty])

  const change = (fn: (cur: Draft[]) => Draft[]) => {
    setItems(fn)
    setDirty(true)
  }
  const move = (i: number, dir: -1 | 1) =>
    change((cur) => {
      const next = [...cur]
      ;[next[i], next[i + dir]] = [next[i + dir], next[i]]
      return next
    })

  const save = useMutation({
    mutationFn: () =>
      api.put<PlanItem[]>(`/groups/${groupId}/plan`, {
        items: items.map(({ title, content, source, file_name }) => ({ title, content, source, file_name })),
      }),
    onSuccess: (r) => {
      setDirty(false)
      setItems(r.data.map(toDraft))
      qc.setQueryData(["plan", groupId], r.data)
      toast.success(t.plan.saved)
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const extract = useMutation({
    mutationFn: (file: File) => {
      const fd = new FormData()
      fd.append("file", file)
      return api.post<PlanExtract>(`/groups/${groupId}/plan/extract`, fd).then((r) => r.data)
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  /** Butun reja fayli: darslarga bo'linib, ro'yxat oxiriga qo'shiladi */
  const onImport = async (file?: File) => {
    if (!file) return
    const r = await extract.mutateAsync(file).catch(() => null)
    if (!r) return
    change((cur) => [
      ...cur,
      ...r.lessons.map((l) => toDraft({ title: l.title, content: l.content, source: r.source, file_name: r.file_name })),
    ])
    toast.success(t.plan.imported(r.lessons.length))
  }

  if (isLoading) return <TableSkeleton rows={3} />

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-1">
          {t.plan.title}
          <InfoHint help={t.help.planOverview} />
        </CardTitle>
        <CardDescription>{t.plan.desc}</CardDescription>
        {canEdit && (
          <CardAction className="flex flex-wrap items-center gap-2">
            <input
              ref={importRef}
              type="file"
              accept={ACCEPT}
              className="hidden"
              onChange={(e) => {
                onImport(e.target.files?.[0])
                e.target.value = ""
              }}
            />
            <Button type="button" variant="outline" disabled={extract.isPending} onClick={() => importRef.current?.click()}>
              {extract.isPending ? <Spinner data-icon="inline-start" /> : <UploadIcon data-icon="inline-start" />}
              {t.plan.importFile}
            </Button>
            <InfoHint help={t.help.planImport} />
            {dirty ? (
              <Button type="button" variant="outline" disabled>
                <PlusIcon data-icon="inline-start" />
                {t.plan.add}
              </Button>
            ) : (
              <Button variant="outline" asChild>
                <Link to="/groups/$id/lessons/$position" params={{ id: groupId, position: String(items.length + 1) }}>
                  <PlusIcon data-icon="inline-start" />
                  {t.plan.add}
                </Link>
              </Button>
            )}
            <Button type="button" disabled={!dirty || save.isPending} onClick={() => save.mutate()}>
              {save.isPending ? <Spinner data-icon="inline-start" /> : <SaveIcon data-icon="inline-start" />}
              {t.plan.save}
            </Button>
          </CardAction>
        )}
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {dirty && <p className="text-sm text-muted-foreground">{t.plan.unsaved}</p>}
        {items.length > totalLessons && (
          <Alert>
            <AlertDescription>{t.plan.tooMany(items.length, totalLessons)}</AlertDescription>
          </Alert>
        )}
        {items.length === 0 && <p className="text-sm text-muted-foreground">{t.plan.empty}</p>}
        {items.length > 0 && overview && !dirty && (
          <AudioSummary
            overview={overview}
            canEdit={canEdit}
            busy={generateAll.isPending}
            onGenerateAll={() => generateAll.mutate()}
          />
        )}
        {items.map((d, i) => (
          <div key={d.key} className="flex flex-wrap items-center gap-2 rounded-lg border p-3">
            <Badge variant="secondary">{t.plan.lessonNo(i + 1)}</Badge>
            <div className="min-w-40 flex-1">
              <p className="text-sm font-medium">{d.title}</p>
              <p className="text-xs text-muted-foreground">
                {t.plan.chars(d.content.length)}
                {d.file_name && ` · ${d.file_name}`}
              </p>
            </div>
            {!dirty && overview?.items[i]?.position === i + 1 && (
              <Badge variant="outline">
                <Volume2Icon data-icon="inline-start" />
                {t.audio.status[overview.items[i].status]}
              </Badge>
            )}
            {dirty ? (
              <Button type="button" variant="outline" size="sm" disabled>
                {t.plan.open}
              </Button>
            ) : (
              <Button variant="outline" size="sm" asChild>
                <Link to="/groups/$id/lessons/$position" params={{ id: groupId, position: String(i + 1) }}>
                  {t.plan.open}
                </Link>
              </Button>
            )}
            {canEdit && (
              <div className="flex items-center gap-1">
                <Button type="button" variant="ghost" size="icon" aria-label={t.plan.moveUp} disabled={i === 0} onClick={() => move(i, -1)}>
                  <ArrowUpIcon />
                </Button>
                <Button type="button" variant="ghost" size="icon" aria-label={t.plan.moveDown} disabled={i === items.length - 1} onClick={() => move(i, 1)}>
                  <ArrowDownIcon />
                </Button>
                <Button type="button" variant="ghost" size="icon" aria-label={t.plan.remove} onClick={() => change((cur) => cur.filter((x) => x.key !== d.key))}>
                  <Trash2Icon />
                </Button>
              </div>
            )}
          </div>
        ))}
      </CardContent>
    </Card>
  )
}
