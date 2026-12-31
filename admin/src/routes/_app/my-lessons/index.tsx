import { useQuery } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { BookOpenIcon } from "lucide-react"

import { EmptyState, PageHeader, TableSkeleton } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { useT } from "@/i18n"
import type { MyGroup, MyLesson } from "@/lib/api"
import { useFmt } from "@/lib/format"
import { lessonTitle, myLessonsQuery } from "@/lib/my-lessons"

export const Route = createFileRoute("/_app/my-lessons/")({ component: MyLessons })

function MyLessons() {
  const t = useT()
  const { data, isPending } = useQuery(myLessonsQuery)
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
          <Lesson key={l.lesson_no} groupId={group.id} lesson={l} title={lessonTitle(t, l)} />
        ))}
      </CardContent>
    </Card>
  )
}

function Lesson({ groupId, lesson: l, title }: { groupId: string; lesson: MyLesson; title: string }) {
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
          <Button size="sm" variant="outline" asChild>
            <Link to="/my-lessons/$groupId/$lesson" params={{ groupId, lesson: String(l.lesson_no) }}>
              <BookOpenIcon data-icon="inline-start" />
              {t.myLessons.open}
            </Link>
          </Button>
        )}
      </div>
    </div>
  )
}
