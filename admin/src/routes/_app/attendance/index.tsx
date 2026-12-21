import { useQuery } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { CalendarXIcon, ClockIcon, DoorOpenIcon, UsersIcon } from "lucide-react"

import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { useT } from "@/i18n"
import { api, type TodayLesson } from "@/lib/api"
import { auth } from "@/lib/auth"
import { hhmm } from "@/lib/format"

export const Route = createFileRoute("/_app/attendance/")({ component: TodayLessons })

function TodayLessons() {
  const t = useT()
  // Yo'qlamani faqat o'qituvchi qiladi; boshqalar faqat ko'radi
  const isTeacher = auth.getUser()?.role === "teacher"
  const { data, isLoading } = useQuery({
    queryKey: ["lessons", "today"],
    queryFn: () => api.get<TodayLesson[]>("/lessons/today").then((r) => r.data),
  })

  return (
    <>
      <PageHeader title={t.attendance.title} description={t.attendance.desc} />
      {isLoading ? (
        <TableSkeleton rows={3} />
      ) : !data?.length ? (
        <EmptyState icon={<CalendarXIcon />} title={t.attendance.empty} description={t.attendance.emptyDesc} />
      ) : (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {data.map((l) => (
            <Card key={l.id}>
              <CardHeader>
                <CardTitle>{l.group_name}</CardTitle>
                <CardDescription>
                  {l.course_name} · {t.dashboard.lessonOf(l.lesson_no, l.total_lessons)}
                </CardDescription>
                <CardAction>
                  {l.status === "cancelled" ? (
                    <StatusBadge status="cancelled">{t.attendance.cancelled}</StatusBadge>
                  ) : l.marked ? (
                    <StatusBadge status="completed">{t.attendance.done}</StatusBadge>
                  ) : (
                    <StatusBadge status="pending">{t.attendance.waiting}</StatusBadge>
                  )}
                </CardAction>
              </CardHeader>
              <CardContent className="flex flex-col gap-2 text-sm text-muted-foreground">
                <div className="flex items-center gap-2">
                  <ClockIcon className="size-4" />
                  {hhmm(l.start_time)} – {hhmm(l.end_time)}
                </div>
                <div className="flex items-center gap-2">
                  <UsersIcon className="size-4" />
                  {t.attendance.students(l.students_count)} · {l.teacher_name}
                </div>
                {l.room_name && (
                  <div className="flex items-center gap-2">
                    <DoorOpenIcon className="size-4" />
                    {l.room_name}
                  </div>
                )}
              </CardContent>
              <CardFooter>
                <Button className="w-full" variant={l.marked ? "outline" : "default"} disabled={l.status === "cancelled"} asChild>
                  <Link to="/attendance/$lessonId" params={{ lessonId: l.id }}>
                    {l.marked || !isTeacher ? t.attendance.view : t.attendance.open}
                  </Link>
                </Button>
              </CardFooter>
            </Card>
          ))}
        </div>
      )}
    </>
  )
}
