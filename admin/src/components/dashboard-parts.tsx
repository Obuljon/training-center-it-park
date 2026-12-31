import { Link } from "@tanstack/react-router"
import {
  AlertTriangleIcon,
  ArrowDownRightIcon,
  ArrowRightIcon,
  ArrowUpRightIcon,
  CalendarClockIcon,
  CalendarDaysIcon,
  CheckCircle2Icon,
  ClipboardCheckIcon,
  InboxIcon,
  MinusIcon,
  UserRoundXIcon,
  UsersIcon,
} from "lucide-react"
import type { ReactNode } from "react"
import { Bar, BarChart, CartesianGrid, Line, LineChart, XAxis, YAxis } from "recharts"

import { InfoHint, type Help } from "@/components/info-hint"
import { StatusBadge } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart"
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia } from "@/components/ui/empty"
import { Skeleton } from "@/components/ui/skeleton"
import { useT } from "@/i18n"
import type {
  AtRiskStudent,
  DashLead,
  DashTodayLesson,
  Listed,
  OverdueLesson,
  StartingGroup,
  WeekCompare,
} from "@/lib/api"
import { hhmm, useFmt } from "@/lib/format"
import { cn } from "@/lib/utils"

// ───────────── umumiy ─────────────

export const pct = (v: number | null | undefined) => (v === null || v === undefined ? "—" : `${v}%`)

/** KPI kartasi: qiymat, (i) formula, ixtiyoriy izoh/trend, bosilsa — filtrlangan sahifa */
export function Kpi({
  label,
  value,
  help,
  icon: Icon,
  footer,
  to,
  search,
}: {
  label: string
  value: ReactNode
  help: Help
  icon: typeof UsersIcon
  footer?: ReactNode
  to?: string
  search?: Record<string, string>
}) {
  const body = (
    <Card className={cn("h-full gap-2", to && "transition-colors group-hover:bg-muted/50")}>
      <CardHeader>
        <CardDescription className="flex items-center gap-1">
          <Icon className="size-4" />
          <span className="truncate">{label}</span>
        </CardDescription>
        <CardTitle className="text-3xl font-semibold tabular-nums">{value}</CardTitle>
      </CardHeader>
      {footer && <CardFooter className="text-xs text-muted-foreground">{footer}</CardFooter>}
    </Card>
  )
  return (
    <div className="relative">
      {to ? (
        <Link to={to} search={search} className="group block h-full rounded-xl focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none">
          {body}
        </Link>
      ) : (
        body
      )}
      {/* (i) havoladan tashqarida — bosilganda sahifaga o'tib ketmasin */}
      <div className="absolute top-3 right-3">
        <InfoHint help={help} />
      </div>
    </div>
  )
}

export function Trend({ week }: { week: WeekCompare }) {
  const t = useT()
  if (week.delta === null) return <span>{t.dashboard.vsPrevWeek}: —</span>
  const Icon = week.delta > 0 ? ArrowUpRightIcon : week.delta < 0 ? ArrowDownRightIcon : MinusIcon
  return (
    <span className="flex items-center gap-1">
      <Icon className={cn("size-3.5", week.delta < 0 ? "text-destructive" : "text-primary")} aria-hidden />
      <span className={cn("font-medium tabular-nums", week.delta < 0 ? "text-destructive" : "text-foreground")}>
        {week.delta > 0 ? "+" : ""}
        {week.delta}
      </span>
      {t.dashboard.vsPrevWeek} ({pct(week.previous.rate)})
    </span>
  )
}

/** Ro'yxatli karta: sarlavha + (i) + "Hammasi" havolasi */
export function ListCard({
  title,
  description,
  help,
  action,
  children,
  className,
}: {
  title: string
  description?: string
  help?: Help
  action?: ReactNode
  children: ReactNode
  className?: string
}) {
  return (
    <Card className={className}>
      <CardHeader>
        <CardTitle className="flex items-center gap-1">
          {title}
          {help && <InfoHint help={help} />}
        </CardTitle>
        {description && <CardDescription>{description}</CardDescription>}
        {action && <CardAction>{action}</CardAction>}
      </CardHeader>
      <CardContent>{children}</CardContent>
    </Card>
  )
}

export function Muted({ icon: Icon, children }: { icon: typeof UsersIcon; children: ReactNode }) {
  return (
    <Empty className="p-6">
      <EmptyHeader>
        <EmptyMedia variant="icon">
          <Icon />
        </EmptyMedia>
        <EmptyDescription>{children}</EmptyDescription>
      </EmptyHeader>
    </Empty>
  )
}

export function ViewAll({ to, search }: { to: string; search?: Record<string, string> }) {
  const t = useT()
  return (
    <Button variant="ghost" size="sm" asChild>
      <Link to={to} search={search}>
        {t.dashboard.viewAll}
        <ArrowRightIcon data-icon="inline-end" />
      </Link>
    </Button>
  )
}

/** Bosiladigan qator (ro'yxatlar uchun) */
function Row({ to, params, children }: { to: string; params?: Record<string, string>; children: ReactNode }) {
  return (
    <li>
      <Link
        to={to}
        params={params}
        className="-mx-2 flex items-center justify-between gap-3 rounded-md px-2 py-2 text-sm hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
      >
        {children}
      </Link>
    </li>
  )
}

export function DashboardSkeleton() {
  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {Array.from({ length: 4 }).map((_, i) => (
          <Skeleton key={i} className="h-32" />
        ))}
      </div>
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <Skeleton className="h-72 lg:col-span-2" />
        <Skeleton className="h-72" />
      </div>
      <Skeleton className="h-64" />
    </div>
  )
}

// ───────────── ro'yxatlar ─────────────

export function TodayLessons({ lessons, teacherView }: { lessons: DashTodayLesson[]; teacherView?: boolean }) {
  const t = useT()
  const d = t.dashboard
  return (
    <ListCard
      title={d.todayTitle}
      help={t.help.kpiLessonsToday}
      action={<ViewAll to="/attendance" />}
    >
      {lessons.length === 0 ? (
        <Muted icon={CalendarDaysIcon}>{d.noLessons}</Muted>
      ) : (
        <ul className="flex flex-col">
          {lessons.map((l) => (
            <li key={l.id} className="flex flex-wrap items-center justify-between gap-2 border-b py-2 last:border-0">
              <div className="flex min-w-0 items-center gap-3">
                <span className="w-24 shrink-0 text-sm tabular-nums text-muted-foreground">
                  {hhmm(l.start_time)}–{hhmm(l.end_time)}
                </span>
                <div className="min-w-0">
                  <Link
                    to="/groups/$id"
                    params={{ id: l.group_id }}
                    className="block truncate text-sm font-medium underline-offset-4 hover:underline"
                  >
                    {l.group_name}
                  </Link>
                  <p className="truncate text-xs text-muted-foreground">
                    {teacherView ? "" : `${l.teacher_name} · `}
                    {l.room_name ?? "—"} · {d.students(l.students)}
                  </p>
                </div>
              </div>
              {l.status === "cancelled" ? (
                <StatusBadge status="cancelled">{t.lessonStatus.cancelled}</StatusBadge>
              ) : l.attendance_taken ? (
                <StatusBadge status="completed">
                  <CheckCircle2Icon data-icon="inline-start" />
                  {d.done}
                </StatusBadge>
              ) : teacherView ? (
                <Button size="sm" asChild>
                  <Link to="/attendance/$lessonId" params={{ lessonId: l.id }}>
                    <ClipboardCheckIcon data-icon="inline-start" />
                    {d.takeAttendance}
                  </Link>
                </Button>
              ) : (
                <Button size="sm" variant="outline" asChild>
                  <Link to="/attendance/$lessonId" params={{ lessonId: l.id }}>
                    {d.waiting}
                  </Link>
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
    </ListCard>
  )
}

export function Overdue({ data, className }: { data: Listed<OverdueLesson>; className?: string }) {
  const t = useT()
  const { date } = useFmt()
  const d = t.dashboard
  return (
    <ListCard
      className={cn(data.total > 0 && "border-destructive/50", className)}
      title={data.total > 0 ? `${d.overdueTitle} · ${data.total}` : d.overdueTitle}
      description={d.overdueDesc}
      help={t.help.dashOverdue}
    >
      {data.items.length === 0 ? (
        <Muted icon={CheckCircle2Icon}>{d.overdueEmpty}</Muted>
      ) : (
        <ul className="flex flex-col">
          {data.items.map((l) => (
            <Row key={l.id} to="/attendance/$lessonId" params={{ lessonId: l.id }}>
              <span className="flex min-w-0 items-center gap-2">
                <AlertTriangleIcon className="size-4 shrink-0 text-destructive" aria-hidden />
                <span className="truncate font-medium">{l.group_name}</span>
                <span className="hidden truncate text-muted-foreground sm:inline">· {l.teacher_name}</span>
              </span>
              <span className="shrink-0 text-muted-foreground tabular-nums">
                {date(l.date)} {hhmm(l.start_time)}
              </span>
            </Row>
          ))}
        </ul>
      )}
    </ListCard>
  )
}

export function NewLeads({ data }: { data: Listed<DashLead> }) {
  const t = useT()
  const { dateTime } = useFmt()
  const d = t.dashboard
  return (
    <ListCard
      title={data.total > 0 ? `${d.newLeadsTitle} · ${data.total}` : d.newLeadsTitle}
      help={t.help.dashNewLeads}
      action={<ViewAll to="/leads" search={{ status: "new" }} />}
    >
      {data.items.length === 0 ? (
        <Muted icon={InboxIcon}>{d.newLeadsEmpty}</Muted>
      ) : (
        <ul className="flex flex-col">
          {data.items.map((l) => (
            <li key={l.id} className="flex items-center justify-between gap-3 border-b py-2 text-sm last:border-0">
              <div className="min-w-0">
                <p className="truncate font-medium">{l.full_name}</p>
                <p className="truncate text-xs text-muted-foreground">{l.course_name ?? "—"}</p>
              </div>
              <div className="flex shrink-0 flex-col items-end gap-1">
                <Badge variant="outline">{d.sources[l.source] ?? l.source}</Badge>
                <span className="text-xs text-muted-foreground tabular-nums">{dateTime(l.created_at)}</span>
              </div>
            </li>
          ))}
        </ul>
      )}
    </ListCard>
  )
}

export function AtRisk({ items, title }: { items: AtRiskStudent[]; title?: string }) {
  const t = useT()
  const d = t.dashboard
  return (
    <ListCard title={title ?? d.atRiskTitle} help={t.help.dashAtRisk}>
      {items.length === 0 ? (
        <Muted icon={UsersIcon}>{d.atRiskEmpty}</Muted>
      ) : (
        <ul className="flex flex-col">
          {items.map((s) => (
            <Row key={`${s.student_id}-${s.group_id}`} to="/students/$id" params={{ id: s.student_id }}>
              <span className="min-w-0">
                <span className="block truncate font-medium">{s.full_name}</span>
                <span className="block truncate text-xs text-muted-foreground">{s.group_name}</span>
              </span>
              <span className="shrink-0 text-right text-xs text-muted-foreground">
                {s.streak >= 3 ? d.streak(s.streak) : d.absentShare(s.absent_30, s.marked_30)}
              </span>
            </Row>
          ))}
        </ul>
      )}
    </ListCard>
  )
}

export function Starting({ items }: { items: StartingGroup[] }) {
  const t = useT()
  const { date } = useFmt()
  const d = t.dashboard
  return (
    <ListCard title={d.startingTitle} help={t.help.dashStarting}>
      {items.length === 0 ? (
        <Muted icon={CalendarClockIcon}>{d.startingEmpty}</Muted>
      ) : (
        <ul className="flex flex-col">
          {items.map((g) => (
            <Row key={g.id} to="/groups/$id" params={{ id: g.id }}>
              <span className="min-w-0">
                <span className="block truncate font-medium">{g.name}</span>
                <span className="block truncate text-xs text-muted-foreground">
                  {g.course_name} · {date(g.start_date)}
                </span>
              </span>
              <Badge variant="secondary" className="shrink-0 tabular-nums">
                {d.seats(g.enrolled, g.capacity)}
              </Badge>
            </Row>
          ))}
        </ul>
      )}
    </ListCard>
  )
}

export function Ungrouped({ items, total }: { items: { id: string; full_name: string; created_at: string }[]; total: number }) {
  const t = useT()
  const { date } = useFmt()
  const d = t.dashboard
  return (
    <ListCard
      title={total > 0 ? `${d.ungroupedTitle} · ${total}` : d.ungroupedTitle}
      help={t.help.dashUngrouped}
      action={<ViewAll to="/students" />}
    >
      {items.length === 0 ? (
        <Muted icon={UserRoundXIcon}>{d.ungroupedEmpty}</Muted>
      ) : (
        <ul className="flex flex-col">
          {items.map((s) => (
            <Row key={s.id} to="/students/$id" params={{ id: s.id }}>
              <span className="truncate font-medium">{s.full_name}</span>
              <span className="shrink-0 text-xs text-muted-foreground tabular-nums">{date(s.created_at)}</span>
            </Row>
          ))}
        </ul>
      )}
    </ListCard>
  )
}

// ───────────── grafiklar (bitta seriya — legend shart emas, rang — asosiy token) ─────────────

export function AttendanceChart({ points }: { points: { date: string; rate: number | null; attended: number; marked: number }[] }) {
  const t = useT()
  const { date } = useFmt()
  const config = { rate: { label: t.dashboard.rate, color: "var(--primary)" } } satisfies ChartConfig
  const withData = points.filter((p) => p.rate !== null).length
  const hasData = withData > 0
  return (
    <ListCard
      className="lg:col-span-2"
      title={t.dashboard.attendance30}
      description={t.dashboard.attendance30Desc}
      help={t.help.chartAttendance}
    >
      {!hasData ? (
        <Muted icon={ClipboardCheckIcon}>{t.dashboard.noData}</Muted>
      ) : (
        <ChartContainer config={config} className="aspect-auto h-56 w-full">
          <LineChart data={points} margin={{ left: 0, right: 8, top: 8 }} accessibilityLayer>
            <CartesianGrid vertical={false} />
            <XAxis
              dataKey="date"
              tickLine={false}
              axisLine={false}
              tickMargin={8}
              minTickGap={24}
              tickFormatter={(v: string) => v.slice(8, 10) + "." + v.slice(5, 7)}
            />
            <YAxis domain={[0, 100]} ticks={[0, 50, 100]} tickLine={false} axisLine={false} width={44} unit="%" />
            <ChartTooltip
              cursor={{ strokeDasharray: "3 3" }}
              content={
                <ChartTooltipContent
                  labelFormatter={(_, p) => (p?.[0]?.payload?.date ? date(p[0].payload.date) : "")}
                  formatter={(value, _name, item) => (
                    <span className="flex w-full justify-between gap-4">
                      <span className="text-muted-foreground">{t.dashboard.rate}</span>
                      <span className="font-medium tabular-nums">
                        {value}% ({item.payload.attended}/{item.payload.marked})
                      </span>
                    </span>
                  )}
                />
              }
            />
            <Line
              dataKey="rate"
              type="monotone"
              stroke="var(--color-rate)"
              strokeWidth={2}
              connectNulls
              // Kam nuqta bo'lsa chiziq ko'rinmaydi — markerlar bilan ko'rsatamiz
              dot={withData <= 7 ? { r: 4, strokeWidth: 2, stroke: "var(--background)", fill: "var(--color-rate)" } : false}
              activeDot={{ r: 5, strokeWidth: 2, stroke: "var(--background)" }}
            />
          </LineChart>
        </ChartContainer>
      )}
    </ListCard>
  )
}

/** Gorizontal ustunlar: nomlar chapda, qiymat — tooltip va ustun oxirida */
export function CountBars({
  title,
  description,
  help,
  rows,
  seriesLabel,
  labelOf = (k) => k,
}: {
  title: string
  description: string
  help: Help
  rows: { key: string; count: number }[]
  seriesLabel: string
  labelOf?: (k: string) => string
}) {
  const t = useT()
  const data = rows.map((r) => ({ name: labelOf(r.key), count: r.count }))
  const config = { count: { label: seriesLabel, color: "var(--primary)" } } satisfies ChartConfig
  return (
    <ListCard title={title} description={description} help={help}>
      {data.length === 0 ? (
        <Muted icon={InboxIcon}>{t.dashboard.noData}</Muted>
      ) : (
        <ChartContainer config={config} className="aspect-auto w-full" style={{ height: Math.max(96, data.length * 36 + 16) }}>
          <BarChart data={data} layout="vertical" margin={{ left: 0, right: 32 }} barCategoryGap={6} accessibilityLayer>
            <XAxis type="number" dataKey="count" hide allowDecimals={false} domain={[0, "dataMax"]} />
            <YAxis
              type="category"
              dataKey="name"
              tickLine={false}
              axisLine={false}
              width={110}
              tickFormatter={(v: string) => (v.length > 16 ? `${v.slice(0, 15)}…` : v)}
            />
            <ChartTooltip cursor={{ fill: "var(--muted)" }} content={<ChartTooltipContent hideIndicator />} />
            <Bar
              dataKey="count"
              fill="var(--color-count)"
              radius={4}
              maxBarSize={24}
              label={{ position: "right", className: "fill-foreground text-xs tabular-nums" }}
            />
          </BarChart>
        </ChartContainer>
      )}
    </ListCard>
  )
}
