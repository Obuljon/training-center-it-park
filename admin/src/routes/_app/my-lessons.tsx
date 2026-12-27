import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { BookOpenIcon, Volume2Icon } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"

import { InfoHint } from "@/components/info-hint"
import { useLessonAudio } from "@/components/lesson-audio"
import { LessonAudioPlayer } from "@/components/lesson-audio-player"
import { EmptyState, PageHeader, TableSkeleton } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { useT } from "@/i18n"
import { api, errorMessage, type AudioItem, type MyGroup, type MyLesson } from "@/lib/api"
import { useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/my-lessons")({ component: MyLessons })

function MyLessons() {
  const t = useT()
  const { data, isPending } = useQuery({
    queryKey: ["my-lessons"],
    queryFn: () => api.get<MyGroup[]>("/my/lessons").then((r) => r.data),
  })
  return (
    <>
      <PageHeader title={t.myLessons.title} description={t.myLessons.desc} />
      {isPending ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<BookOpenIcon />} title={t.myLessons.empty} description={t.myLessons.emptyDesc} />
      ) : (
        data.map((g) => <Group key={g.id} group={g} />)
      )}
    </>
  )
}

function Group({ group }: { group: MyGroup }) {
  const t = useT()
  const [reading, setReading] = useState<MyLesson | null>(null)
  const [listening, setListening] = useState<{ id: string; title: string } | null>(null)
  const title = (l: MyLesson) => `${t.studentAudio.lesson(l.lesson_no)}${l.title ? `. ${l.title}` : ""}`
  return (
    <Card>
      <CardHeader>
        <CardTitle>
          {group.name} · {group.course_name}
        </CardTitle>
        <CardDescription className="flex flex-wrap items-center gap-2">
          {group.teacher_name}
          <Badge variant={group.missed > 0 ? "destructive" : "secondary"}>{t.myLessons.missed(group.missed)}</Badge>
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col">
        {group.lessons.length === 0 && <p className="text-sm text-muted-foreground">{t.myLessons.noLessons}</p>}
        {group.lessons.map((l) => (
          <Lesson key={l.lesson_no} lesson={l} title={title(l)} onOpen={() => setReading(l)} />
        ))}
        <Reader
          group={group}
          lesson={reading}
          title={reading ? title(reading) : ""}
          onClose={() => setReading(null)}
          onPlay={(id) => {
            setListening({ id, title: `${title(reading!)} — ${group.name}` })
            setReading(null)
          }}
        />
        <LessonAudioPlayer autoPlay audioId={listening?.id ?? null} title={listening?.title ?? ""} onClose={() => setListening(null)} />
      </CardContent>
    </Card>
  )
}

function Lesson({ lesson: l, title, onOpen }: { lesson: MyLesson; title: string; onOpen: () => void }) {
  const t = useT()
  const { date } = useFmt()
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 border-b py-3 last:border-0">
      <div className="min-w-0 text-sm">
        <p className="font-medium">{title}</p>
        <p className="text-xs text-muted-foreground tabular-nums">
          {date(l.date)} · {l.start_time.slice(0, 5)}–{l.end_time.slice(0, 5)}
        </p>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {l.status === "cancelled" ? (
          <Badge variant="outline">{t.myLessons.cancelled}</Badge>
        ) : (
          l.attendance && (
            <Badge variant={l.attendance === "absent" ? "destructive" : "secondary"}>{t.myLessons.attendance[l.attendance]}</Badge>
          )
        )}
        {l.content && (
          <Button size="sm" variant="outline" onClick={onOpen}>
            <BookOpenIcon data-icon="inline-start" />
            {t.myLessons.open}
          </Button>
        )}
      </div>
    </div>
  )
}

/** Dars matnini o'qish oynasi: «O'qib ber» audio tayyor bo'lmasa yaratadi va tayyor bo'lishi bilan o'ynatadi */
function Reader({
  group,
  lesson,
  title,
  onClose,
  onPlay,
}: {
  group: MyGroup
  lesson: MyLesson | null
  title: string
  onClose: () => void
  onPlay: (audioId: string) => void
}) {
  const t = useT()
  const qc = useQueryClient()
  // Audio faqat faol o'quvchiga ochiq
  const active = group.enrollment_status === "active"
  const { overview } = useLessonAudio(group.id, active && !!lesson)
  const item = overview?.items.find((i) => i.position === lesson?.lesson_no)
  const [waiting, setWaiting] = useState<number | null>(null)
  const request = useMutation({
    mutationFn: (no: number) => api.post<AudioItem>(`/my/groups/${group.id}/lessons/${no}/audio`).then((r) => r.data),
    onSuccess: (r) => {
      if (r.status === "ready" && r.audio_id) onPlay(r.audio_id)
      else if (r.status === "failed") toast.error(t.myLessons.readFailed)
      else {
        setWaiting(r.position)
        void qc.invalidateQueries({ queryKey: ["plan-audio", group.id] })
      }
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const preparing = waiting !== null && waiting === lesson?.lesson_no
  useEffect(() => {
    if (!preparing) return
    if (item?.status === "ready" && item.audio_id) {
      setWaiting(null)
      onPlay(item.audio_id)
    } else if (item?.status === "failed") {
      setWaiting(null)
      toast.error(t.myLessons.readFailed)
    }
  }, [preparing, item?.status, item?.audio_id, onPlay, t])
  const read = () => {
    if (item?.status === "ready" && item.audio_id) onPlay(item.audio_id)
    else if (lesson) request.mutate(lesson.lesson_no)
  }
  return (
    <Dialog
      open={!!lesson}
      onOpenChange={(v) => {
        if (!v) {
          setWaiting(null)
          onClose()
        }
      }}
    >
      <DialogContent className="flex max-h-[90vh] flex-col gap-4 sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-1">
            {title}
            <InfoHint help={t.help.studentRead} />
          </DialogTitle>
          <DialogDescription>
            {group.name} · {group.course_name}
          </DialogDescription>
        </DialogHeader>
        <div className="min-h-0 flex-1 overflow-y-auto rounded-lg border p-4 text-base leading-8 whitespace-pre-wrap">{lesson?.content}</div>
        {active && (
          <DialogFooter>
            <Button onClick={read} disabled={request.isPending || preparing}>
              {request.isPending || preparing ? <Spinner data-icon="inline-start" /> : <Volume2Icon data-icon="inline-start" />}
              {preparing ? t.myLessons.preparing : t.myLessons.read}
            </Button>
          </DialogFooter>
        )}
      </DialogContent>
    </Dialog>
  )
}
