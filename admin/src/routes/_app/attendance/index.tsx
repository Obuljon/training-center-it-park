import { useQuery } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { CalendarXIcon, ClockIcon, DoorOpenIcon, UsersIcon } from "lucide-react"

import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { api, type TodayLesson } from "@/lib/api"
import { hhmm } from "@/lib/format"

export const Route = createFileRoute("/_app/attendance/")({ component: TodayLessons })

function TodayLessons() {
  const { data, isLoading } = useQuery({
    queryKey: ["lessons", "today"],
    queryFn: () => api.get<TodayLesson[]>("/lessons/today").then((r) => r.data),
  })

  return (
    <>
      <PageHeader title="Yo'qlama" description="Bugungi darslar — yo'qlama faqat dars kuni qilinadi" />
      {isLoading ? (
        <TableSkeleton rows={3} />
      ) : !data?.length ? (
        <EmptyState icon={<CalendarXIcon />} title="Bugun dars yo'q" description="Dam oling!" />
      ) : (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {data.map((l) => (
            <Card key={l.id}>
              <CardHeader>
                <CardTitle>{l.group_name}</CardTitle>
                <CardDescription>
                  {l.course_name} · {l.lesson_no}/{l.total_lessons}-dars
                </CardDescription>
                <CardAction>
                  {l.status === "cancelled" ? (
                    <StatusBadge status="cancelled">Bekor</StatusBadge>
                  ) : l.marked ? (
                    <StatusBadge status="completed">Qilingan</StatusBadge>
                  ) : (
                    <StatusBadge status="pending">Kutilmoqda</StatusBadge>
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
                  {l.students_count} o'quvchi · {l.teacher_name}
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
                    {l.marked ? "Ko'rish / tuzatish" : "Yo'qlama qilish"}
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
