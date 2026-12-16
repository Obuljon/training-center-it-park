import { useQuery } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { BellRingIcon, CalendarDaysIcon, InboxIcon, UserXIcon, UsersIcon, UsersRoundIcon } from "lucide-react"

import { PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { useT } from "@/i18n"
import { api, type Stats, type TodayLesson } from "@/lib/api"
import { hhmm } from "@/lib/format"

export const Route = createFileRoute("/_app/")({ component: Dashboard })

function Dashboard() {
  const t = useT()
  const stats = useQuery({ queryKey: ["stats"], queryFn: () => api.get<Stats>("/stats").then((r) => r.data) })
  const today = useQuery({
    queryKey: ["lessons", "today"],
    queryFn: () => api.get<TodayLesson[]>("/lessons/today").then((r) => r.data),
  })
  const s = stats.data

  const cards = [
    { label: t.dashboard.activeStudents, value: s?.students, icon: UsersIcon },
    { label: t.dashboard.activeGroups, value: s?.active_groups, icon: UsersRoundIcon },
    { label: t.dashboard.lessonsToday, value: s?.lessons_today, icon: CalendarDaysIcon },
    { label: t.dashboard.absentToday, value: s?.absent_today, icon: UserXIcon },
    { label: t.dashboard.newLeads, value: s?.new_leads, icon: InboxIcon },
    {
      label: t.dashboard.notifWeek,
      value: s ? `${s.notifications_week.sent} / ${s.notifications_week.failed}` : undefined,
      hint: t.dashboard.notifWeekHint,
      icon: BellRingIcon,
    },
  ]

  return (
    <>
      <PageHeader title={t.dashboard.title} description={t.dashboard.desc} />
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
        {cards.map((c) => (
          <Card key={c.label}>
            <CardHeader>
              <CardDescription>{c.label}</CardDescription>
              <CardTitle className="text-3xl tabular-nums">{c.value ?? "—"}</CardTitle>
              <CardAction>
                <c.icon className="size-5 text-muted-foreground" />
              </CardAction>
            </CardHeader>
            {c.hint && <CardContent className="text-xs text-muted-foreground">{c.hint}</CardContent>}
          </Card>
        ))}
      </div>

      {s && s.attendance_trend.length > 0 && (
        <Card>
          <CardHeader>
            <CardTitle>{t.dashboard.attendanceTitle}</CardTitle>
            <CardDescription>{t.dashboard.attendanceDesc}</CardDescription>
          </CardHeader>
          <CardContent>
            <div className="flex h-32 items-end gap-2">
              {s.attendance_trend.map((d) => (
                <div
                  key={d.date}
                  className="flex h-full max-w-12 flex-1 flex-col items-center gap-1"
                  title={`${d.date}: ${d.rate}%`}
                >
                  <div className="flex w-full flex-1 items-end">
                    <div className="w-full rounded-t bg-chart-2" style={{ height: `${Math.max(d.rate, 2)}%` }} />
                  </div>
                  <span className="text-[10px] text-muted-foreground">
                    {d.date.slice(8)} · {d.rate}%
                  </span>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      )}

      <Card>
        <CardHeader>
          <CardTitle>{t.dashboard.todayTitle}</CardTitle>
          <CardAction>
            <Button variant="outline" size="sm" asChild>
              <Link to="/attendance">{t.dashboard.goAttendance}</Link>
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent>
          {today.isLoading ? (
            <TableSkeleton rows={3} />
          ) : (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{t.dashboard.time}</TableHead>
                  <TableHead>{t.dashboard.group}</TableHead>
                  <TableHead>{t.dashboard.teacher}</TableHead>
                  <TableHead>{t.dashboard.room}</TableHead>
                  <TableHead>{t.dashboard.attendance}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {today.data?.map((l) => (
                  <TableRow key={l.id}>
                    <TableCell className="tabular-nums">
                      {hhmm(l.start_time)}–{hhmm(l.end_time)}
                    </TableCell>
                    <TableCell>
                      <div className="font-medium">{l.group_name}</div>
                      <div className="text-xs text-muted-foreground">
                        {l.course_name} · {t.dashboard.lessonOf(l.lesson_no, l.total_lessons)}
                      </div>
                    </TableCell>
                    <TableCell>{l.teacher_name}</TableCell>
                    <TableCell>{l.room_name ?? "—"}</TableCell>
                    <TableCell>
                      {l.status === "cancelled" ? (
                        <StatusBadge status="cancelled">{t.lessonStatus.cancelled}</StatusBadge>
                      ) : l.marked ? (
                        <StatusBadge status="completed">{t.dashboard.done}</StatusBadge>
                      ) : (
                        <StatusBadge status="pending">{t.dashboard.waiting}</StatusBadge>
                      )}
                    </TableCell>
                  </TableRow>
                ))}
                {today.data?.length === 0 && (
                  <TableRow>
                    <TableCell colSpan={5} className="text-center text-muted-foreground">
                      {t.dashboard.noLessons}
                    </TableCell>
                  </TableRow>
                )}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>
    </>
  )
}
