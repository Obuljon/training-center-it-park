import { zodResolver } from "@hookform/resolvers/zod"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { useEffect, useMemo } from "react"
import { useForm } from "react-hook-form"
import { toast } from "sonner"
import { z } from "zod"

import { AssignStudentToGroups } from "@/components/assign-groups"
import { PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { StudentAccess } from "@/components/student-access"
import { StudentBilling } from "@/components/student-billing"
import { ParentsFields, makeParentSchema } from "@/components/parents-fields"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { api, errorMessage, type AttendanceStatus, type StudentDetail } from "@/lib/api"
import { useT } from "@/i18n"
import { auth, isStaff } from "@/lib/auth"
import { hhmm, useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/students/$id")({ component: StudentPage })

type FormValues = { parents: z.infer<ReturnType<typeof makeParentSchema>>[] }

type HistoryRow = { lesson_id: string; date: string; start_time: string; group_name: string; status: AttendanceStatus | null }

function StudentPage() {
  const t = useT()
  const { date } = useFmt()
  const schema = useMemo(() => z.object({ parents: z.array(makeParentSchema(t.parents.v)) }), [t])
  const { id } = Route.useParams()
  const qc = useQueryClient()
  const staff = isStaff(auth.getUser()?.role)
  const student = useQuery({
    queryKey: ["student", id],
    queryFn: () => api.get<StudentDetail>(`/students/${id}`).then((r) => r.data),
  })
  const history = useQuery({
    queryKey: ["student", id, "attendance"],
    queryFn: () => api.get<HistoryRow[]>(`/students/${id}/attendance`).then((r) => r.data),
  })

  const form = useForm<FormValues>({ resolver: zodResolver(schema), defaultValues: { parents: [] } })
  useEffect(() => {
    if (student.data) {
      form.reset({
        parents: student.data.parents.map((p) => ({
          full_name: p.full_name,
          relation: p.relation,
          phone: p.phone,
          telegram_username: p.telegram_username ?? "",
          notify_text: p.notify_text,
          notify_voice: p.notify_voice,
          language: p.language,
        })),
      })
    }
  }, [student.data, form])

  const save = useMutation({
    mutationFn: (v: FormValues) =>
      api.put(
        `/students/${id}/parents`,
        v.parents.map((p) => ({ ...p, telegram_username: p.telegram_username || null })),
      ),
    onSuccess: () => {
      toast.success(t.students.parentsSaved)
      qc.invalidateQueries({ queryKey: ["student", id] })
      qc.invalidateQueries({ queryKey: ["students"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  if (student.isLoading || !student.data) return <TableSkeleton />
  const s = student.data
  const absences = history.data?.filter((h) => h.status === "absent").length ?? 0
  const total = history.data?.filter((h) => h.status).length ?? 0

  return (
    <>
      <PageHeader title={s.full_name} description={s.phone ?? t.students.noPhone} />
      <div className="grid gap-4 md:grid-cols-3">
        <Card>
          <CardHeader>
            <CardDescription>{t.students.statGroups}</CardDescription>
            <CardTitle className="text-2xl">{s.groups.filter((g) => g.enrollment_status === "active").length}</CardTitle>
          </CardHeader>
        </Card>
        <Card>
          <CardHeader>
            <CardDescription>{t.students.statAttendance}</CardDescription>
            <CardTitle className="text-2xl">{total ? Math.round(((total - absences) / total) * 100) : 0}%</CardTitle>
          </CardHeader>
        </Card>
        <Card>
          <CardHeader>
            <CardDescription>{t.students.statAbsences}</CardDescription>
            <CardTitle className="text-2xl">{absences}</CardTitle>
          </CardHeader>
        </Card>
      </div>

      <Tabs defaultValue="parents">
        <TabsList>
          <TabsTrigger value="parents">{t.students.tabParents}</TabsTrigger>
          <TabsTrigger value="groups">{t.students.tabGroups}</TabsTrigger>
          <TabsTrigger value="attendance">{t.students.tabAttendance}</TabsTrigger>
          {staff && <TabsTrigger value="billing">{t.pay.tab}</TabsTrigger>}
          {staff && <TabsTrigger value="access">{t.access.tab}</TabsTrigger>}
        </TabsList>

        {staff && (
          <TabsContent value="billing">
            <StudentBilling studentId={s.id} />
          </TabsContent>
        )}

        {staff && (
          <TabsContent value="access" className="max-w-3xl">
            <StudentAccess student={s} />
          </TabsContent>
        )}

        <TabsContent value="parents">
          {staff ? (
            <form onSubmit={form.handleSubmit((v) => save.mutate(v))}>
              <Card className="max-w-3xl">
                <CardHeader>
                  <CardTitle>{t.students.parentControl}</CardTitle>
                  <CardDescription>{t.students.parentsCardDesc}</CardDescription>
                </CardHeader>
                <CardContent>
                  <ParentsFields
                    control={form.control as never}
                    register={form.register as never}
                    errors={form.formState.errors.parents as never}
                  />
                </CardContent>
                <CardFooter className="justify-end border-t">
                  <Button type="submit" disabled={save.isPending || !form.formState.isDirty}>
                    {save.isPending && <Spinner data-icon="inline-start" />}
                    {t.common.save}
                  </Button>
                </CardFooter>
              </Card>
            </form>
          ) : (
            <Card>
              <CardContent className="flex flex-col gap-2">
                {s.parents.map((p) => (
                  <div key={p.id} className="text-sm">
                    <span className="font-medium">{p.full_name}</span> ({t.relation[p.relation]}) · {p.language.toUpperCase()} ·{" "}
                    {p.phone}
                    {p.telegram_username && ` · @${p.telegram_username}`}
                  </div>
                ))}
              </CardContent>
            </Card>
          )}
        </TabsContent>

        <TabsContent value="groups">
          {staff && (
            <div className="mb-3 flex justify-end">
              <AssignStudentToGroups
                studentId={id}
                enrolled={s.groups.filter((g) => g.enrollment_status === "active").map((g) => g.group_id)}
              />
            </div>
          )}
          <Card className="py-0">
            <CardContent className="px-0">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead className="pl-4">{t.groups.group}</TableHead>
                    <TableHead>{t.students.course}</TableHead>
                    <TableHead>{t.students.joined}</TableHead>
                    <TableHead className="pr-4">{t.students.status}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {s.groups.map((g) => (
                    <TableRow key={g.group_id}>
                      <TableCell className="pl-4 font-medium">{g.group_name}</TableCell>
                      <TableCell>{g.course_name}</TableCell>
                      <TableCell>{date(g.joined_at)}</TableCell>
                      <TableCell className="pr-4">
                        <StatusBadge status={g.enrollment_status}>
                          {t.enrollmentStatus[g.enrollment_status as keyof typeof t.enrollmentStatus] ?? g.enrollment_status}
                        </StatusBadge>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </CardContent>
          </Card>
        </TabsContent>

        <TabsContent value="attendance">
          <Card className="py-0">
            <CardContent className="px-0">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead className="pl-4">{t.students.date}</TableHead>
                    <TableHead>{t.groups.group}</TableHead>
                    <TableHead className="pr-4">{t.students.status}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {history.data?.map((h) => (
                    <TableRow key={h.lesson_id}>
                      <TableCell className="pl-4">
                        {date(h.date)} · {hhmm(h.start_time)}
                      </TableCell>
                      <TableCell>{h.group_name}</TableCell>
                      <TableCell className="pr-4">
                        {h.status ? (
                          <StatusBadge status={h.status}>{t.attendanceStatus[h.status]}</StatusBadge>
                        ) : (
                          <Badge variant="outline">{t.students.notMarked}</Badge>
                        )}
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </CardContent>
          </Card>
        </TabsContent>
      </Tabs>
    </>
  )
}
