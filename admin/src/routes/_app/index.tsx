import { useQuery } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import {
  BellRingIcon,
  CalendarDaysIcon,
  GraduationCapIcon,
  InboxIcon,
  PercentIcon,
  TrendingUpIcon,
  ShieldCheckIcon,
  UserCogIcon,
  UsersIcon,
  UsersRoundIcon,
} from "lucide-react"

import { StudentAudios } from "@/components/student-audios"
import {
  AtRisk,
  AttendanceChart,
  CountBars,
  DashboardSkeleton,
  Kpi,
  ListCard,
  Muted,
  NewLeads,
  Overdue,
  Starting,
  TodayLessons,
  Trend,
  Ungrouped,
  pct,
} from "@/components/dashboard-parts"
import { PageHeader } from "@/components/page"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Progress } from "@/components/ui/progress"
import { useT } from "@/i18n"
import {
  api,
  errorMessage,
  type AdminDashboard,
  type DashboardData,
  type ManagerDashboard,
  type StudentDashboard,
  type TeacherDashboard,
} from "@/lib/api"
import { hhmm, useFmt } from "@/lib/format"
import { cn } from "@/lib/utils"

export const Route = createFileRoute("/_app/")({ component: Dashboard })

function Dashboard() {
  const t = useT()
  const q = useQuery({
    queryKey: ["dashboard"],
    queryFn: () => api.get<DashboardData>("/dashboard").then((r) => r.data),
    refetchInterval: 60_000,
  })
  const d = q.data
  const desc = !d
    ? undefined
    : { admin: t.dashboard.descAdmin, manager: t.dashboard.descManager, teacher: t.dashboard.descTeacher, student: t.dashboard.descStudent }[
        d.kind
      ]

  return (
    <>
      <PageHeader title={t.dashboard.title} description={desc} />
      {q.isError ? (
        <Alert variant="destructive">
          <AlertTitle>{t.dashboard.error}</AlertTitle>
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
            {errorMessage(q.error)}
            <Button size="sm" variant="outline" onClick={() => q.refetch()}>
              {t.dashboard.retry}
            </Button>
          </AlertDescription>
        </Alert>
      ) : !d ? (
        <DashboardSkeleton />
      ) : d.kind === "admin" ? (
        <AdminView d={d} />
      ) : d.kind === "manager" ? (
        <ManagerView d={d} />
      ) : d.kind === "teacher" ? (
        <TeacherView d={d} />
      ) : (
        <StudentView d={d} />
      )}
    </>
  )
}

function AdminView({ d }: { d: AdminDashboard }) {
  const t = useT()
  const k = d.kpi
  const x = t.dashboard
  return (
    <div className="flex flex-col gap-4">
      {/* Owner'da 9 ta karta — 3 ustun (oxirgi qator: adminlar, menejerlar, o'qituvchilar), admin'da 8 ta — 4 ustun */}
      <div className={cn("grid gap-4 sm:grid-cols-2", k.admins ? "lg:grid-cols-3" : "xl:grid-cols-4")}>
        <Kpi label={x.activeStudents} value={k.active_students} help={t.help.kpiActiveStudents} icon={UsersIcon} to="/students" />
        <Kpi label={x.activeGroups} value={k.active_groups} help={t.help.kpiActiveGroups} icon={UsersRoundIcon} to="/groups" />
        <Kpi
          label={x.attendanceWeek}
          value={pct(k.attendance_week.current.rate)}
          help={t.help.kpiAttendanceWeek}
          icon={PercentIcon}
          footer={<Trend week={k.attendance_week} />}
          to="/attendance"
        />
        <Kpi label={x.lessonsToday} value={k.lessons_today} help={t.help.kpiLessonsToday} icon={CalendarDaysIcon} to="/attendance" />
        <Kpi
          label={x.leadsWeek}
          value={k.leads_week}
          help={t.help.kpiLeadsWeek}
          icon={InboxIcon}
          footer={x.leadsPrev(k.leads_prev_week)}
          to="/leads"
          search={{ status: "all" }}
        />
        <Kpi
          label={x.conversion}
          value={pct(k.conversion)}
          help={t.help.kpiConversion}
          icon={TrendingUpIcon}
          footer={x.conversionDesc(k.enrolled_30d, k.leads_30d)}
          to="/leads"
          search={{ status: "enrolled" }}
        />
        {k.admins && (
          <Kpi
            label={x.admins}
            value={
              <>
                {k.admins.active}
                <span className="text-lg font-normal text-muted-foreground"> / {k.admins.total}</span>
              </>
            }
            help={t.help.kpiAdmins}
            icon={ShieldCheckIcon}
            footer={x.adminsFooter(k.admins.total - k.admins.active)}
            to="/admins"
          />
        )}
        <Kpi label={x.managers} value={k.managers} help={t.help.kpiStaff} icon={UserCogIcon} to="/staff" search={{ role: "manager" }} />
        <Kpi
          label={x.teachers}
          value={k.teachers}
          help={t.help.kpiStaff}
          icon={GraduationCapIcon}
          to="/staff"
          search={{ role: "teacher" }}
        />
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <AttendanceChart points={d.attendance_30d} />
        <CountBars
          title={x.leadsBySource}
          description={x.leadsBySourceDesc}
          help={t.help.chartLeads}
          rows={d.leads_by_source}
          seriesLabel={x.leadsCount}
          labelOf={(k) => x.sources[k] ?? k}
        />
      </div>

      {d.overdue.total > 0 && <Overdue data={d.overdue} />}

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <TodayLessons lessons={d.today_lessons} />
        <NewLeads data={d.new_leads} />
        <AtRisk items={d.at_risk} />
        <Starting items={d.starting_groups} />
        <CountBars
          title={x.studentsByCourse}
          description={x.studentsByCourseDesc}
          help={t.help.chartCourses}
          rows={d.students_by_course}
          seriesLabel={x.studentsCount}
        />
        <Ungrouped items={d.ungrouped} total={k.students_without_group} />
      </div>

      <ListCard title={x.systemTitle} help={t.help.dashSystem}>
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2 text-sm">
          <Link to="/notifications" className="flex items-center gap-2 underline-offset-4 hover:underline">
            <BellRingIcon className="size-4 text-muted-foreground" />
            {x.telegram}:
            <Badge variant={d.system.telegram_enabled ? "default" : "secondary"}>
              {d.system.telegram_enabled ? x.telegramOn : x.telegramOff}
            </Badge>
          </Link>
          <span>
            {x.jobsPending}: <span className="font-medium tabular-nums">{d.system.jobs_pending}</span>
          </span>
          <span>
            {x.jobsFailed}:{" "}
            <span className={d.system.jobs_failed > 0 ? "font-medium text-destructive tabular-nums" : "font-medium tabular-nums"}>
              {d.system.jobs_failed}
            </span>
          </span>
        </div>
      </ListCard>
    </div>
  )
}

function ManagerView({ d }: { d: ManagerDashboard }) {
  const t = useT()
  const x = t.dashboard
  return (
    <div className="flex flex-col gap-4">
      <Overdue data={d.overdue} />
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
        <Kpi label={x.activeGroups} value={d.active_groups} help={t.help.kpiActiveGroups} icon={UsersRoundIcon} to="/groups" />
        <Kpi label={x.activeStudents} value={d.active_students} help={t.help.kpiActiveStudents} icon={UsersIcon} to="/students" />
        <Kpi
          label={x.attendanceWeek}
          value={pct(d.attendance_week.current.rate)}
          help={t.help.kpiAttendanceWeek}
          icon={PercentIcon}
          footer={<Trend week={d.attendance_week} />}
        />
      </div>
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <TodayLessons lessons={d.today_lessons} />
        <NewLeads data={d.new_leads} />
        <Starting items={d.starting_groups} />
        <AtRisk items={d.at_risk} />
      </div>
    </div>
  )
}

function TeacherView({ d }: { d: TeacherDashboard }) {
  const t = useT()
  const x = t.dashboard
  return (
    <div className="flex flex-col gap-4">
      <TodayLessons lessons={d.today_lessons} teacherView />
      {d.overdue.total > 0 && <Overdue data={d.overdue} />}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <ListCard title={x.groupsTitle} help={t.help.dashGroupRate}>
          {d.groups.length === 0 ? (
            <Muted icon={UsersRoundIcon}>{x.groupsEmpty}</Muted>
          ) : (
            <ul className="flex flex-col gap-4">
              {d.groups.map((g) => (
                <li key={g.id}>
                  <Link to="/groups/$id" params={{ id: g.id }} className="flex flex-col gap-2 rounded-md hover:bg-muted/50">
                    <div className="flex items-center justify-between gap-2 text-sm">
                      <span className="min-w-0 truncate">
                        <span className="font-medium">{g.name}</span>{" "}
                        <span className="text-muted-foreground">
                          · {g.course_name} · {x.students(g.students)}
                        </span>
                      </span>
                      <span className="shrink-0 font-medium tabular-nums">{pct(g.rate)}</span>
                    </div>
                    <Progress value={g.rate ?? 0} aria-label={`${g.name}: ${pct(g.rate)}`} />
                  </Link>
                </li>
              ))}
            </ul>
          )}
        </ListCard>
        <AtRisk items={d.at_risk} />
      </div>
    </div>
  )
}

function StudentView({ d }: { d: StudentDashboard }) {
  const t = useT()
  const { date, weekDays } = useFmt()
  const x = t.dashboard
  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <Kpi
          label={`${x.myAttendance} · ${x.last30}`}
          value={pct(d.attendance_30d.rate)}
          help={t.help.dashMyAttendance}
          icon={PercentIcon}
          footer={`${d.attendance_30d.attended}/${d.attendance_30d.marked}`}
        />
        <Kpi
          label={`${x.myAttendance} · ${x.allTime}`}
          value={pct(d.attendance_all.rate)}
          help={t.help.dashMyAttendance}
          icon={PercentIcon}
          footer={x.absences(d.absent_all)}
        />
      </div>
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <ListCard title={x.nextLessons}>
          {d.next_lessons.length === 0 ? (
            <Muted icon={CalendarDaysIcon}>{x.nextEmpty}</Muted>
          ) : (
            <ul className="flex flex-col">
              {d.next_lessons.map((l) => (
                <li key={l.id} className="flex items-center justify-between gap-3 border-b py-2 text-sm last:border-0">
                  <div className="min-w-0">
                    <p className="truncate font-medium">{l.group_name}</p>
                    <p className="truncate text-xs text-muted-foreground">
                      {l.teacher_name} · {l.room_name ?? "—"}
                    </p>
                  </div>
                  <div className="shrink-0 text-right tabular-nums">
                    <p>{l.date === d.today ? x.today : date(l.date)}</p>
                    <p className="text-xs text-muted-foreground">
                      {hhmm(l.start_time)}–{hhmm(l.end_time)}
                    </p>
                  </div>
                </li>
              ))}
            </ul>
          )}
        </ListCard>
        <ListCard title={x.myGroups}>
          {d.groups.length === 0 ? (
            <Muted icon={UsersRoundIcon}>{x.groupsEmpty}</Muted>
          ) : (
            <ul className="flex flex-col gap-4">
              {d.groups.map((g) => (
                <li key={g.id} className="flex flex-col gap-2 text-sm">
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <p className="truncate font-medium">
                        {g.name} · {g.course_name}
                      </p>
                      <p className="truncate text-xs text-muted-foreground">
                        {g.teacher_name} · {weekDays(g.week_days)} {hhmm(g.start_time)}–{hhmm(g.end_time)}
                      </p>
                    </div>
                  </div>
                  <Progress value={(g.lessons_done / Math.max(1, g.total_lessons)) * 100} aria-label={x.progress(g.lessons_done, g.total_lessons)} />
                  <p className="text-xs text-muted-foreground">{x.progress(g.lessons_done, g.total_lessons)}</p>
                </li>
              ))}
            </ul>
          )}
        </ListCard>
      </div>
      <StudentAudios groups={d.groups} />
    </div>
  )
}
