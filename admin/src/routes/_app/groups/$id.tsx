import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { BanIcon, MoreHorizontalIcon, PlayIcon, UserMinusIcon, UserPlusIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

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
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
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
import { auth, isStaff } from "@/lib/auth"
import { GROUP_STATUS_LABEL, date, hhmm, weekDaysText } from "@/lib/format"

export const Route = createFileRoute("/_app/groups/$id")({ component: GroupPage })

function GroupPage() {
  const { id } = Route.useParams()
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
      toast.success(`${r.lessons_created} ta dars yaratildi`, {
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
      toast.success("Dars bekor qilindi")
      refresh()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  if (group.isLoading || !group.data) return <TableSkeleton />
  const g = group.data

  return (
    <>
      <PageHeader
        title={g.name}
        description={`${g.course_name} · ${g.teacher_name}`}
        actions={
          <>
            <StatusBadge status={g.status}>{GROUP_STATUS_LABEL[g.status]}</StatusBadge>
            {staff && g.status === "draft" && (
              <AlertDialog>
                <AlertDialogTrigger asChild>
                  <Button>
                    <PlayIcon data-icon="inline-start" />
                    Start berish
                  </Button>
                </AlertDialogTrigger>
                <AlertDialogContent>
                  <AlertDialogHeader>
                    <AlertDialogTitle>Guruhga start berilsinmi?</AlertDialogTitle>
                    <AlertDialogDescription>
                      {date(g.start_date)} dan boshlab {weekDaysText(g.week_days)} kunlari, {hhmm(g.start_time)} da{" "}
                      {g.total_lessons} ta dars yaratiladi. Bayram kunlari tashlab ketiladi. Shundan keyin jadvalni
                      faqat alohida darslar bo'yicha o'zgartirish mumkin.
                    </AlertDialogDescription>
                  </AlertDialogHeader>
                  <AlertDialogFooter>
                    <AlertDialogCancel>Bekor qilish</AlertDialogCancel>
                    <AlertDialogAction onClick={() => start.mutate()}>Start</AlertDialogAction>
                  </AlertDialogFooter>
                </AlertDialogContent>
              </AlertDialog>
            )}
          </>
        }
      />

      <div className="grid gap-4 md:grid-cols-4">
        <Info label="Jadval" value={weekDaysText(g.week_days)} hint={`${hhmm(g.start_time)}–${hhmm(g.end_time)}`} />
        <Info label="Muddat" value={date(g.start_date)} hint={g.end_date ? `${date(g.end_date)} gacha` : "Start berilmagan"} />
        <Info label="O'quvchilar" value={`${g.students_count}/${g.capacity}`} hint={g.room_name ?? "Xona belgilanmagan"} />
        <Info label="Darslar" value={`${g.lessons_done}/${g.total_lessons}`} hint="o'tilgan / jami" />
      </div>

      <Tabs defaultValue="students">
        <TabsList>
          <TabsTrigger value="students">O'quvchilar</TabsTrigger>
          <TabsTrigger value="lessons">Darslar ({lessons.data?.length ?? 0})</TabsTrigger>
        </TabsList>

        <TabsContent value="students">
          <Card>
            <CardHeader>
              <CardTitle>O'quvchilar</CardTitle>
              <CardDescription>Guruhga biriktirilgan o'quvchilar</CardDescription>
              {staff && g.status !== "finished" && (
                <CardAction>
                  <EnrollDialog groupId={id} existing={students.data?.map((s) => s.student_id) ?? []} onDone={refresh} />
                </CardAction>
              )}
            </CardHeader>
            <CardContent>
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>O'quvchi</TableHead>
                    <TableHead>Qo'shilgan</TableHead>
                    <TableHead>Qoldirgan</TableHead>
                    <TableHead>Holat</TableHead>
                    {staff && <TableHead className="w-10" />}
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
                        <StatusBadge status={s.status} />
                      </TableCell>
                      {staff && (
                        <TableCell>
                          {s.status === "active" && (
                            <Button variant="ghost" size="icon" onClick={() => unenroll.mutate(s.student_id)} aria-label="Guruhdan chiqarish">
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
                    <TableHead>Sana</TableHead>
                    <TableHead>Vaqt</TableHead>
                    <TableHead>Davomat</TableHead>
                    <TableHead>Holat</TableHead>
                    {staff && <TableHead className="w-10 pr-4" />}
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
                      <TableCell>{l.marked ? `${l.present} keldi · ${l.absent} kelmadi` : "—"}</TableCell>
                      <TableCell>
                        <StatusBadge status={l.status} />
                      </TableCell>
                      {staff && (
                        <TableCell className="pr-4">
                          {l.status === "scheduled" && (
                            <DropdownMenu>
                              <DropdownMenuTrigger asChild>
                                <Button variant="ghost" size="icon" aria-label="Amallar">
                                  <MoreHorizontalIcon />
                                </Button>
                              </DropdownMenuTrigger>
                              <DropdownMenuContent align="end">
                                <DropdownMenuGroup>
                                  <DropdownMenuItem variant="destructive" onClick={() => cancelLesson.mutate(l.id)}>
                                    <BanIcon />
                                    Darsni bekor qilish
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
                        Start berilgach darslar shu yerda paydo bo'ladi
                      </TableCell>
                    </TableRow>
                  )}
                </TableBody>
              </Table>
            </CardContent>
          </Card>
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
      toast.success(`${picked.length} ta o'quvchi qo'shildi`)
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
          Qo'shish
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Guruhga o'quvchi qo'shish</DialogTitle>
          <DialogDescription>Yangi o'quvchi bo'lsa, avval "O'quvchilar" bo'limida yarating</DialogDescription>
        </DialogHeader>
        <Field>
          <FieldLabel htmlFor="enroll-q" className="sr-only">
            Qidirish
          </FieldLabel>
          <Input id="enroll-q" placeholder="Ism yoki telefon..." value={q} onChange={(e) => setQ(e.target.value)} />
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
            {available.length === 0 && <p className="p-4 text-center text-sm text-muted-foreground">Topilmadi</p>}
          </div>
        </ScrollArea>
        <DialogFooter>
          <Button onClick={() => enroll.mutate()} disabled={!picked.length || enroll.isPending}>
            {enroll.isPending && <Spinner data-icon="inline-start" />}
            {picked.length || ""} ta qo'shish
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
