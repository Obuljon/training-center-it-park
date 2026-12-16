import { zodResolver } from "@hookform/resolvers/zod"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { useEffect } from "react"
import { useForm } from "react-hook-form"
import { toast } from "sonner"
import { z } from "zod"

import { PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { ParentsFields, parentSchema } from "@/components/parents-fields"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { api, errorMessage, type AttendanceStatus, type StudentDetail } from "@/lib/api"
import { auth, isStaff } from "@/lib/auth"
import { ATTENDANCE_LABEL, RELATION_LABEL, date, hhmm } from "@/lib/format"

export const Route = createFileRoute("/_app/students/$id")({ component: StudentPage })

const schema = z.object({ parents: z.array(parentSchema) })
type FormValues = z.infer<typeof schema>

type HistoryRow = { lesson_id: string; date: string; start_time: string; group_name: string; status: AttendanceStatus | null }

function StudentPage() {
  const { id } = Route.useParams()
  const qc = useQueryClient()
  const staff = isStaff(auth.getUser()?.role)
  const student = useQuery({ queryKey: ["student", id], queryFn: () => api.get<StudentDetail>(`/students/${id}`).then((r) => r.data) })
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
        })),
      })
    }
  }, [student.data, form])

  const save = useMutation({
    mutationFn: (v: FormValues) =>
      api.put(`/students/${id}/parents`, v.parents.map((p) => ({ ...p, telegram_username: p.telegram_username || null }))),
    onSuccess: () => {
      toast.success("Ota-ona ma'lumotlari saqlandi")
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
      <PageHeader title={s.full_name} description={s.phone ?? "Telefon kiritilmagan"} />
      <div className="grid gap-4 md:grid-cols-3">
        <Card>
          <CardHeader>
            <CardDescription>Guruhlar</CardDescription>
            <CardTitle className="text-2xl">{s.groups.filter((g) => g.enrollment_status === "active").length}</CardTitle>
          </CardHeader>
        </Card>
        <Card>
          <CardHeader>
            <CardDescription>Davomat</CardDescription>
            <CardTitle className="text-2xl">{total ? Math.round(((total - absences) / total) * 100) : 0}%</CardTitle>
          </CardHeader>
        </Card>
        <Card>
          <CardHeader>
            <CardDescription>Qoldirgan darslar</CardDescription>
            <CardTitle className="text-2xl">{absences}</CardTitle>
          </CardHeader>
        </Card>
      </div>

      <Tabs defaultValue="parents">
        <TabsList>
          <TabsTrigger value="parents">Ota-ona nazorati</TabsTrigger>
          <TabsTrigger value="groups">Guruhlar</TabsTrigger>
          <TabsTrigger value="attendance">Davomat tarixi</TabsTrigger>
        </TabsList>

        <TabsContent value="parents">
          {staff ? (
            <form onSubmit={form.handleSubmit((v) => save.mutate(v))}>
              <Card className="max-w-3xl">
                <CardHeader>
                  <CardTitle>Ota-ona nazorati</CardTitle>
                  <CardDescription>Dars qoldirilganda xabar oladigan kontaktlar</CardDescription>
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
                    Saqlash
                  </Button>
                </CardFooter>
              </Card>
            </form>
          ) : (
            <Card>
              <CardContent className="flex flex-col gap-2">
                {s.parents.map((p) => (
                  <div key={p.id} className="text-sm">
                    <span className="font-medium">{p.full_name}</span> ({RELATION_LABEL[p.relation]}) · {p.phone}
                    {p.telegram_username && ` · @${p.telegram_username}`}
                  </div>
                ))}
              </CardContent>
            </Card>
          )}
        </TabsContent>

        <TabsContent value="groups">
          <Card className="py-0">
            <CardContent className="px-0">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead className="pl-4">Guruh</TableHead>
                    <TableHead>Kurs</TableHead>
                    <TableHead>Qo'shilgan</TableHead>
                    <TableHead className="pr-4">Holat</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {s.groups.map((g) => (
                    <TableRow key={g.group_id}>
                      <TableCell className="pl-4 font-medium">{g.group_name}</TableCell>
                      <TableCell>{g.course_name}</TableCell>
                      <TableCell>{date(g.joined_at)}</TableCell>
                      <TableCell className="pr-4">
                        <StatusBadge status={g.enrollment_status} />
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
                    <TableHead className="pl-4">Sana</TableHead>
                    <TableHead>Guruh</TableHead>
                    <TableHead className="pr-4">Holat</TableHead>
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
                          <StatusBadge status={h.status}>{ATTENDANCE_LABEL[h.status]}</StatusBadge>
                        ) : (
                          <Badge variant="outline">Belgilanmagan</Badge>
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
