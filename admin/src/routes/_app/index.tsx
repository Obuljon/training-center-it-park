import { useQuery } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { BellRingIcon, CalendarDaysIcon, InboxIcon, UserXIcon, UsersIcon, UsersRoundIcon } from "lucide-react"

import { PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { api, type Stats, type TodayLesson } from "@/lib/api"
import { hhmm } from "@/lib/format"

export const Route = createFileRoute("/_app/")({ component: Dashboard })

function Dashboard() {
  const stats = useQuery({ queryKey: ["stats"], queryFn: () => api.get<Stats>("/stats").then((r) => r.data) })
  const today = useQuery({ queryKey: ["lessons", "today"], queryFn: () => api.get<TodayLesson[]>("/lessons/today").then((r) => r.data) })
  const s = stats.data

  const cards = [
    { label: "Faol o'quvchilar", value: s?.students, icon: UsersIcon },
    { label: "Faol guruhlar", value: s?.active_groups, icon: UsersRoundIcon },
    { label: "Bugungi darslar", value: s?.lessons_today, icon: CalendarDaysIcon },
    { label: "Bugun kelmaganlar", value: s?.absent_today, icon: UserXIcon },
    { label: "Yangi arizalar", value: s?.new_leads, icon: InboxIcon },
    {
      label: "Ota-onaga xabar (7 kun)",
      value: s ? `${s.notifications_week.sent} / ${s.notifications_week.failed}` : undefined,
      hint: "yuborildi / xato",
      icon: BellRingIcon,
    },
  ]

  return (
    <>
      <PageHeader title="Bosh sahifa" description="Markazdagi bugungi holat" />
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
            <CardTitle>Davomat (oxirgi 14 kun)</CardTitle>
            <CardDescription>Kelganlar foizi</CardDescription>
          </CardHeader>
          <CardContent>
            <div className="flex h-32 items-end gap-2">
              {s.attendance_trend.map((d) => (
                <div key={d.date} className="flex h-full max-w-12 flex-1 flex-col items-center gap-1" title={`${d.date}: ${d.rate}%`}>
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
          <CardTitle>Bugungi darslar</CardTitle>
          <CardAction>
            <Button variant="outline" size="sm" asChild>
              <Link to="/attendance">Yo'qlamaga o'tish</Link>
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
                  <TableHead>Vaqt</TableHead>
                  <TableHead>Guruh</TableHead>
                  <TableHead>O'qituvchi</TableHead>
                  <TableHead>Xona</TableHead>
                  <TableHead>Yo'qlama</TableHead>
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
                        {l.course_name} · {l.lesson_no}/{l.total_lessons}-dars
                      </div>
                    </TableCell>
                    <TableCell>{l.teacher_name}</TableCell>
                    <TableCell>{l.room_name ?? "—"}</TableCell>
                    <TableCell>
                      {l.status === "cancelled" ? (
                        <StatusBadge status="cancelled">Bekor qilingan</StatusBadge>
                      ) : l.marked ? (
                        <StatusBadge status="completed">Qilingan</StatusBadge>
                      ) : (
                        <StatusBadge status="pending">Kutilmoqda</StatusBadge>
                      )}
                    </TableCell>
                  </TableRow>
                ))}
                {today.data?.length === 0 && (
                  <TableRow>
                    <TableCell colSpan={5} className="text-center text-muted-foreground">
                      Bugun dars yo'q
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
