import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { BanIcon, MoreHorizontalIcon, PlayIcon, UserMinusIcon, UserPlusIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { InfoHint, LabelInfo } from "@/components/info-hint"
import { LessonPlan } from "@/components/lesson-plan"
import { ManagerSelect } from "@/components/manager-select"
import { PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Field, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { ScrollArea } from "@/components/ui/scroll-area"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { api, errorMessage, type Group, type GroupStudent, type Lesson, type StudentRow } from "@/lib/api"
import { useT } from "@/i18n"
import { auth, isStaff } from "@/lib/auth"
import { hhmm, useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/groups/$id")({
  validateSearch: (s: Record<string, unknown>): { tab?: "plan" } => (s.tab === "plan" ? { tab: "plan" } : {}),
 component: GroupPage })

function GroupPage() {
  const t = useT()
  const { date, weekDays } = useFmt()
  const { id } = Route.useParams()
  const { tab } = Route.useSearch()
  const qc = useQueryClient()
  const staff = isStaff(auth.getUser()?.role)
  const group = useQuery({ queryKey: ["group", id], queryFn: () => api.get<Group>(`/groups/${id}`).then((r) => r.data) })
  const students = useQuery({
    queryKey: ["group", id, "students"],
    queryFn: () => api.get<GroupStudent[]>(`/groups/${id}/students`).then((r) => r.data),
  })
  const lessons = useQuery({
    queryKey: ["group", id, "lessons"],
    queryFn: () => api.get<Lesson[]>(`/groups/${id}/lessons`).then((r) => r.data),
  })
  const refresh = () => qc.invalidateQueries({ queryKey: ["group", id] })

  const start = useMutation({
    mutationFn: () =>
      api.post<{ lessons_created: number; first_lesson: string; last_lesson: string }>(`/groups/${id}/start`).then((r) => r.data),
    onSuccess: (r) => {
      toast.success(t.groups.started(r.lessons_created), {
        description: `${date(r.first_lesson)} — ${date(r.last_lesson)}`,
      })
      refresh()
      qc.invalidateQueries({ queryKey: ["groups"] })
    },
    onError: (e) => toast.error(errorMessage(e), { duration: 10_000 }),
  })

  const unenroll = useMutation({
    mutationFn: (sid: string) => api.delete(`/groups/${id}/students/${sid}`),
    onSuccess: refresh,
    onError: (e) => toast.error(errorMessage(e)),
  })

  const cancelLesson = useMutation({
    mutationFn: (lid: string) => api.patch(`/lessons/${lid}`, { status: "cancelled" }),
    onSuccess: () => {
      toast.success(t.groups.lessonCancelled)
      refresh()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const role = auth.getUser()?.role
  const canPickManager = role === "owner" || role === "admin"
  const changeManager = useMutation({
    mutationFn: (manager_id: string) => api.patch(`/groups/${id}`, { manager_id }),
    onSuccess: () => {
      toast.success(t.staff.updated)
      refresh()
      qc.invalidateQueries({ queryKey: ["groups"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const [districtDraft, setDistrictDraft] = useState<string | null>(null)
  const saveDistrict = useMutation({
    mutationFn: (district: string) => api.patch(`/groups/${id}`, { district }),
    onSuccess: () => {
      toast.success(t.staff.updated)
      setDistrictDraft(null)
      refresh()
      qc.invalidateQueries({ queryKey: ["groups"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  if (group.isLoading || !group.data) return <TableSkeleton />
  const g = group.data

  return (
    <>
      <PageHeader
        title={g.name}
        description={`${g.course_name}${g.district ? ` · ${g.district}` : ""} · ${g.teacher_name} · ${t.groups.manager}: ${g.manager_name}`}
        actions={
          <>
            <StatusBadge status={g.status}>{t.groupStatus[g.status]}</StatusBadge>
            {staff && g.status === "draft" && (
              <AlertDialog>
                <InfoHint help={t.help.groupStart} side="bottom" />
                <AlertDialogTrigger asChild>
                  <Button>
                    <PlayIcon data-icon="inline-start" />
                    {t.groups.start}
                  </Button>
                </AlertDialogTrigger>
                <AlertDialogContent>
                  <AlertDialogHeader>
                    <AlertDialogTitle>{t.groups.startConfirmTitle}</AlertDialogTitle>
                    <AlertDialogDescription>
                      {t.groups.startConfirmBody(date(g.start_date), weekDays(g.week_days), hhmm(g.start_time), g.total_lessons)}
                    </AlertDialogDescription>
                  </AlertDialogHeader>
                  <AlertDialogFooter>
                    <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                    <AlertDialogAction onClick={() => start.mutate()}>{t.groups.startConfirm}</AlertDialogAction>
                  </AlertDialogFooter>
                </AlertDialogContent>
              </AlertDialog>
            )}
          </>
        }
      />

      <div className="grid gap-4 md:grid-cols-4">
        <Info label={t.groups.infoSchedule} value={weekDays(g.week_days)} hint={`${hhmm(g.start_time)}–${hhmm(g.end_time)}`} />
        <Info
          label={t.groups.infoTerm}
          value={date(g.start_date)}
          hint={g.end_date ? t.groups.untilDate(date(g.end_date)) : t.groups.notStarted}
        />
        <Info label={t.groups.infoStudents} value={`${g.students_count}/${g.capacity}`} hint={g.room_name ?? t.groups.noRoom} />
        <Info label={t.groups.infoLessons} value={`${g.lessons_done}/${g.total_lessons}`} hint={t.groups.doneOfTotal} />
      </div>

      {canPickManager && (g.status === "draft" || g.status === "active") && (
        <div className="max-w-sm">
          <ManagerSelect
            value={g.manager_id}
            current={{ id: g.manager_id, name: g.manager_name }}
            onChange={(v) => v !== g.manager_id && changeManager.mutate(v)}
          />
        </div>
      )}

      {staff && (
        <Field className="max-w-sm">
          <LabelInfo htmlFor="g-district" help={t.help.groupDistrict}>
            {t.groups.district}
          </LabelInfo>
          <div className="flex gap-2">
            <Input
              id="g-district"
              maxLength={60}
              placeholder={t.groups.districtPlaceholder}
              value={districtDraft ?? g.district ?? ""}
              onChange={(e) => setDistrictDraft(e.target.value)}
            />
            <Button
              variant="outline"
              disabled={districtDraft === null || saveDistrict.isPending}
              onClick={() => saveDistrict.mutate((districtDraft ?? "").trim())}
            >
              {t.common.save}
            </Button>
          </div>
        </Field>
      )}

      <Tabs defaultValue={tab ?? "students"}>
        <TabsList>
          <TabsTrigger value="students">{t.groups.tabStudents}</TabsTrigger>
          <TabsTrigger value="lessons">{t.groups.tabLessons(lessons.data?.length ?? 0)}</TabsTrigger>
          <TabsTrigger value="plan">{t.groups.tabPlan}</TabsTrigger>
        </TabsList>

        <TabsContent value="students">
          <Card>
            <CardHeader>
              <CardTitle>{t.groups.students}</CardTitle>
              <CardDescription>{t.groups.studentsCardDesc}</CardDescription>
              {staff && g.status !== "finished" && (
                <CardAction className="flex items-center gap-1">
                  <InfoHint help={t.help.groupEnroll} />
                  <EnrollDialog groupId={id} existing={students.data?.map((s) => s.student_id) ?? []} onDone={refresh} />
                </CardAction>
              )}
            </CardHeader>
            <CardContent>
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>{t.attendance.student}</TableHead>
                    <TableHead>{t.groups.joined}</TableHead>
                    <TableHead>{t.groups.absences}</TableHead>
                    <TableHead>{t.groups.status}</TableHead>
                    {staff && (
                      <TableHead className="w-10">
                        <InfoHint help={t.help.groupUnenroll} />
                      </TableHead>
                    )}
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {students.data?.map((s) => (
                    <TableRow key={s.student_id}>
                      <TableCell>
                        <Link to="/students/$id" params={{ id: s.student_id }} className="font-medium hover:underline">
                          {s.full_name}
                        </Link>
                      </TableCell>
                      <TableCell>{date(s.joined_at)}</TableCell>
                      <TableCell>{s.absences > 0 ? <Badge variant="destructive">{s.absences}</Badge> : "0"}</TableCell>
                      <TableCell>
                        <StatusBadge status={s.status}>
                          {t.enrollmentStatus[s.status as keyof typeof t.enrollmentStatus] ?? s.status}
                        </StatusBadge>
                      </TableCell>
                      {staff && (
                        <TableCell>
                          {s.status === "active" && (
                            <Button
                              variant="ghost"
                              size="icon"
                              onClick={() => unenroll.mutate(s.student_id)}
                              aria-label={t.groups.removeFromGroup}
                            >
                              <UserMinusIcon />
                            </Button>
                          )}
                        </TableCell>
                      )}
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </CardContent>
          </Card>
        </TabsContent>

        <TabsContent value="lessons">
          <Card className="py-0">
            <CardContent className="px-0">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead className="pl-4">#</TableHead>
                    <TableHead>{t.groups.date}</TableHead>
                    <TableHead>{t.groups.time}</TableHead>
                    <TableHead>{t.groups.attendance}</TableHead>
                    <TableHead>{t.groups.status}</TableHead>
                    {staff && (
                      <TableHead className="w-10 pr-4">
                        <InfoHint help={t.help.lessonCancel} />
                      </TableHead>
                    )}
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {lessons.data?.map((l) => (
                    <TableRow key={l.id}>
                      <TableCell className="pl-4 text-muted-foreground">{l.lesson_no}</TableCell>
                      <TableCell>
                        <Link to="/attendance/$lessonId" params={{ lessonId: l.id }} className="hover:underline">
                          {date(l.date)}
                        </Link>
                      </TableCell>
                      <TableCell className="tabular-nums">
                        {hhmm(l.start_time)}–{hhmm(l.end_time)}
                      </TableCell>
                      <TableCell>{l.marked ? t.groups.attendanceSummary(l.present, l.absent) : "—"}</TableCell>
                      <TableCell>
                        <StatusBadge status={l.status}>{t.lessonStatus[l.status]}</StatusBadge>
                      </TableCell>
                      {staff && (
                        <TableCell className="pr-4">
                          {l.status === "scheduled" && (
                            <DropdownMenu>
                              <DropdownMenuTrigger asChild>
                                <Button variant="ghost" size="icon" aria-label={t.groups.actions}>
                                  <MoreHorizontalIcon />
                                </Button>
                              </DropdownMenuTrigger>
                              <DropdownMenuContent align="end">
                                <DropdownMenuGroup>
                                  <DropdownMenuItem variant="destructive" onClick={() => cancelLesson.mutate(l.id)}>
                                    <BanIcon />
                                    {t.groups.cancelLesson}
                                  </DropdownMenuItem>
                                </DropdownMenuGroup>
                              </DropdownMenuContent>
                            </DropdownMenu>
                          )}
                        </TableCell>
                      )}
                    </TableRow>
                  ))}
                  {lessons.data?.length === 0 && (
                    <TableRow>
                      <TableCell colSpan={6} className="text-center text-muted-foreground">
                        {t.groups.noLessonsYet}
                      </TableCell>
                    </TableRow>
                  )}
                </TableBody>
              </Table>
            </CardContent>
          </Card>
        </TabsContent>

        <TabsContent value="plan">
          <LessonPlan groupId={g.id} totalLessons={g.total_lessons} canEdit={g.status !== "cancelled"} />
        </TabsContent>
      </Tabs>
    </>
  )
}

function Info({ label, value, hint }: { label: string; value: string; hint?: string }) {
  return (
    <Card>
      <CardHeader>
        <CardDescription>{label}</CardDescription>
        <CardTitle className="text-xl">{value}</CardTitle>
        {hint && <CardDescription>{hint}</CardDescription>}
      </CardHeader>
    </Card>
  )
}

function EnrollDialog({ groupId, existing, onDone }: { groupId: string; existing: string[]; onDone: () => void }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const [q, setQ] = useState("")
  const [picked, setPicked] = useState<string[]>([])
  const students = useQuery({
    queryKey: ["students", q],
    queryFn: () => api.get<StudentRow[]>("/students", { params: { q: q || undefined } }).then((r) => r.data),
    enabled: open,
  })
  const enroll = useMutation({
    mutationFn: () => api.post(`/groups/${groupId}/students`, { student_ids: picked }),
    onSuccess: () => {
      toast.success(t.groups.enrolled(picked.length))
      setPicked([])
      setOpen(false)
      onDone()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const available = students.data?.filter((s) => !existing.includes(s.id)) ?? []

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button size="sm">
          <UserPlusIcon data-icon="inline-start" />
          {t.groups.addStudents}
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t.groups.enrollTitle}</DialogTitle>
          <DialogDescription>{t.groups.enrollDesc}</DialogDescription>
        </DialogHeader>
        <Field>
          <FieldLabel htmlFor="enroll-q" className="sr-only">
            {t.common.search}
          </FieldLabel>
          <Input id="enroll-q" placeholder={t.common.searchPlaceholder} value={q} onChange={(e) => setQ(e.target.value)} />
        </Field>
        <ScrollArea className="h-72 rounded-md border">
          <div className="flex flex-col">
            {available.map((s) => (
              <Field key={s.id} orientation="horizontal" className="border-b px-3 py-2 last:border-0">
                <Checkbox
                  id={`en-${s.id}`}
                  checked={picked.includes(s.id)}
                  onCheckedChange={(c) => setPicked((p) => (c ? [...p, s.id] : p.filter((x) => x !== s.id)))}
                />
                <FieldLabel htmlFor={`en-${s.id}`} className="font-normal">
                  {s.full_name}
                  <span className="text-muted-foreground">{s.phone}</span>
                </FieldLabel>
              </Field>
            ))}
            {available.length === 0 && <p className="p-4 text-center text-sm text-muted-foreground">{t.common.notFound}</p>}
          </div>
        </ScrollArea>
        <DialogFooter>
          <Button onClick={() => enroll.mutate()} disabled={!picked.length || enroll.isPending}>
            {enroll.isPending && <Spinner data-icon="inline-start" />}
            {t.groups.enrollSubmit(picked.length)}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
