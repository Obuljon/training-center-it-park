import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { ArrowLeftIcon, ArrowRightIcon, BookOpenIcon, Volume2Icon } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"

import { InfoHint } from "@/components/info-hint"
import { useLessonAudio } from "@/components/lesson-audio"
import { LessonAudioInline } from "@/components/lesson-audio-player"
import { EmptyState, TableSkeleton } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage, type AudioItem, type MyGroup, type MyLesson } from "@/lib/api"
import { useFmt } from "@/lib/format"
import { lessonTitle, myLessonsQuery } from "@/lib/my-lessons"

export const Route = createFileRoute("/_app/my-lessons/$groupId/$lesson")({ component: LessonPage })

function LessonPage() {
  const t = useT()
  const { groupId, lesson } = Route.useParams()
  const { data, isPending } = useQuery(myLessonsQuery)
  const group = data?.find((g) => g.id === groupId)
  const readable = group?.lessons.filter((l) => l.content) ?? []
  const index = readable.findIndex((l) => String(l.lesson_no) === lesson)
  if (isPending) return <TableSkeleton />
  return (
    <>
      <Button variant="ghost" size="sm" className="self-start" asChild>
        <Link to="/my-lessons">
          <ArrowLeftIcon data-icon="inline-start" />
          {t.myLessons.back}
        </Link>
      </Button>
      {!group || index < 0 ? (
        <EmptyState icon={<BookOpenIcon />} title={t.myLessons.notFound} />
      ) : (
        // Boshqa darsga o'tilganda audio holati tozalansin
        <Reader key={`${groupId}-${lesson}`} group={group} lesson={readable[index]} prev={readable[index - 1]} next={readable[index + 1]} />
      )}
    </>
  )
}

/** Dars matni (faqat o'qish). «O'qib ber»: audio tayyor bo'lmasa yaratiladi va tayyor bo'lishi bilan o'ynaydi */
function Reader({ group, lesson, prev, next }: { group: MyGroup; lesson: MyLesson; prev?: MyLesson; next?: MyLesson }) {
  const t = useT()
  const qc = useQueryClient()
  const { date } = useFmt()
  // Audio faqat faol o'quvchiga ochiq
  const active = group.enrollment_status === "active"
  const { overview } = useLessonAudio(group.id, active)
  const item = overview?.items.find((i) => i.position === lesson.lesson_no)
  const [audioId, setAudioId] = useState<string>()
  const [waiting, setWaiting] = useState(false)
  const request = useMutation({
    mutationFn: () => api.post<AudioItem>(`/my/groups/${group.id}/lessons/${lesson.lesson_no}/audio`).then((r) => r.data),
    onSuccess: (r) => {
      if (r.status === "ready" && r.audio_id) setAudioId(r.audio_id)
      else if (r.status === "failed") toast.error(t.myLessons.readFailed)
      else {
        setWaiting(true)
        void qc.invalidateQueries({ queryKey: ["plan-audio", group.id] })
      }
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  useEffect(() => {
    if (!waiting) return
    if (item?.status === "ready" && item.audio_id) {
      setWaiting(false)
      setAudioId(item.audio_id)
    } else if (item?.status === "failed") {
      setWaiting(false)
      toast.error(t.myLessons.readFailed)
    }
  }, [waiting, item?.status, item?.audio_id, t])
  const read = () => {
    if (item?.status === "ready" && item.audio_id) setAudioId(item.audio_id)
    else request.mutate()
  }
  const busy = request.isPending || waiting
  const nav = (l: MyLesson, label: string, forward: boolean) => (
    <Button variant="outline" asChild>
      <Link to="/my-lessons/$groupId/$lesson" params={{ groupId: group.id, lesson: String(l.lesson_no) }}>
        {!forward && <ArrowLeftIcon data-icon="inline-start" />}
        {label}
        {forward && <ArrowRightIcon data-icon="inline-end" />}
      </Link>
    </Button>
  )
  return (
    <>
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="flex flex-col gap-1">
          <h1 className="flex items-center gap-1 text-2xl font-semibold tracking-tight">
            {lessonTitle(t, lesson)}
            <InfoHint help={t.help.studentRead} />
          </h1>
          <p className="text-sm text-muted-foreground">
            {group.name} · {group.course_name} · {date(lesson.date)}
          </p>
        </div>
        {active && !audioId && (
          <Button onClick={read} disabled={busy}>
            {busy ? <Spinner data-icon="inline-start" /> : <Volume2Icon data-icon="inline-start" />}
            {waiting ? t.myLessons.preparing : t.myLessons.read}
          </Button>
        )}
      </div>
      <Card>
        <CardContent>
          {audioId ? (
            <LessonAudioInline audioId={audioId} autoPlay />
          ) : (
            <article className="text-base leading-8 whitespace-pre-wrap">{lesson.content}</article>
          )}
        </CardContent>
      </Card>
      <div className="flex flex-wrap justify-between gap-2">
        <div>{prev && nav(prev, t.myLessons.prev, false)}</div>
        <div>{next && nav(next, t.myLessons.next, true)}</div>
      </div>
    </>
  )
}
