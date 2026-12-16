import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { PlusIcon, UsersRoundIcon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Progress } from "@/components/ui/progress"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle, SheetTrigger } from "@/components/ui/sheet"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { api, errorMessage, type Course, type Group, type Person, type Room } from "@/lib/api"
import { auth, isStaff } from "@/lib/auth"
import { GROUP_STATUS_LABEL, WEEK_DAYS, date, hhmm, weekDaysText } from "@/lib/format"

export const Route = createFileRoute("/_app/groups/")({ component: Groups })

function Groups() {
  const staff = isStaff(auth.getUser()?.role)
  const { data, isLoading } = useQuery({ queryKey: ["groups"], queryFn: () => api.get<Group[]>("/groups").then((r) => r.data) })

  return (
    <>
      <PageHeader title="Guruhlar" description="Kurslarning aniq oqimlari: jadval, o'qituvchi va o'quvchilar" actions={staff && <CreateGroupSheet />} />
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<UsersRoundIcon />} title="Hali guruh yo'q" description="Avval kurs yarating, so'ng unga guruh oching" />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">Guruh</TableHead>
                  <TableHead>Jadval</TableHead>
                  <TableHead>O'qituvchi</TableHead>
                  <TableHead>O'quvchilar</TableHead>
                  <TableHead>Jarayon</TableHead>
                  <TableHead className="pr-4">Holat</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.map((g) => (
                  <TableRow key={g.id}>
                    <TableCell className="pl-4">
                      <Link to="/groups/$id" params={{ id: g.id }} className="font-medium hover:underline">
                        {g.name}
                      </Link>
                      <div className="text-xs text-muted-foreground">{g.course_name}</div>
                    </TableCell>
                    <TableCell>
                      <div>{weekDaysText(g.week_days)}</div>
                      <div className="text-xs text-muted-foreground tabular-nums">
                        {hhmm(g.start_time)}–{hhmm(g.end_time)} · {date(g.start_date)}dan
                      </div>
                    </TableCell>
                    <TableCell>{g.teacher_name}</TableCell>
                    <TableCell className="tabular-nums">
                      {g.students_count}/{g.capacity}
                    </TableCell>
                    <TableCell className="w-40">
                      <div className="flex flex-col gap-1">
                        <Progress value={(g.lessons_done / g.total_lessons) * 100} />
                        <span className="text-xs text-muted-foreground">
                          {g.lessons_done}/{g.total_lessons} dars
                        </span>
                      </div>
                    </TableCell>
                    <TableCell className="pr-4">
                      <StatusBadge status={g.status}>{GROUP_STATUS_LABEL[g.status]}</StatusBadge>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      )}
    </>
  )
}

function CreateGroupSheet() {
  const qc = useQueryClient()
  const [open, setOpen] = useState(false)
  const courses = useQuery({ queryKey: ["courses"], queryFn: () => api.get<Course[]>("/courses").then((r) => r.data), enabled: open })
  const teachers = useQuery({
    queryKey: ["persons", "teacher"],
    queryFn: () => api.get<Person[]>("/persons", { params: { role: "teacher" } }).then((r) => r.data),
    enabled: open,
  })
  const rooms = useQuery({ queryKey: ["rooms"], queryFn: () => api.get<Room[]>("/rooms").then((r) => r.data), enabled: open })

  const [f, setF] = useState({
    course_id: "",
    name: "",
    teacher_id: "",
    room_id: "",
    start_date: new Date().toISOString().slice(0, 10),
    week_days: ["1", "3", "5"],
    start_time: "14:00",
    end_time: "16:00",
    total_lessons: "",
    capacity: "15",
  })
  const set = (k: keyof typeof f) => (v: string | string[]) => setF((s) => ({ ...s, [k]: v }))
  const course = courses.data?.find((c) => c.id === f.course_id)

  const create = useMutation({
    mutationFn: () =>
      api.post<Group>("/groups", {
        ...f,
        room_id: f.room_id || null,
        week_days: f.week_days.map(Number),
        total_lessons: f.total_lessons ? Number(f.total_lessons) : null,
        capacity: Number(f.capacity),
      }),
    onSuccess: () => {
      toast.success("Guruh yaratildi", { description: "Endi o'quvchilarni qo'shib, start bering" })
      qc.invalidateQueries({ queryKey: ["groups"] })
      setOpen(false)
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  function onSubmit(e: FormEvent) {
    e.preventDefault()
    if (!f.course_id || !f.teacher_id) return toast.error("Kurs va o'qituvchini tanlang")
    if (!f.week_days.length) return toast.error("Kamida bitta hafta kunini tanlang")
    create.mutate()
  }

  return (
    <Sheet open={open} onOpenChange={setOpen}>
      <SheetTrigger asChild>
        <Button>
          <PlusIcon data-icon="inline-start" />
          Guruh ochish
        </Button>
      </SheetTrigger>
      <SheetContent className="overflow-y-auto sm:max-w-lg">
        <form onSubmit={onSubmit} className="flex h-full flex-col">
          <SheetHeader>
            <SheetTitle>Yangi guruh</SheetTitle>
            <SheetDescription>Start berilganda dars kunlari avtomatik yaratiladi</SheetDescription>
          </SheetHeader>
          <FieldGroup className="px-4">
            <Field>
              <FieldLabel>Kurs</FieldLabel>
              <Select value={f.course_id} onValueChange={set("course_id")}>
                <SelectTrigger className="w-full">
                  <SelectValue placeholder="Tanlang" />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    {courses.data?.map((c) => (
                      <SelectItem key={c.id} value={c.id}>
                        {c.name}
                      </SelectItem>
                    ))}
                  </SelectGroup>
                </SelectContent>
              </Select>
            </Field>
            <Field>
              <FieldLabel htmlFor="g-name">Guruh nomi</FieldLabel>
              <Input id="g-name" placeholder="FE-12" value={f.name} onChange={(e) => set("name")(e.target.value)} required />
            </Field>
            <div className="grid gap-6 sm:grid-cols-2">
              <Field>
                <FieldLabel>O'qituvchi</FieldLabel>
                <Select value={f.teacher_id} onValueChange={set("teacher_id")}>
                  <SelectTrigger className="w-full">
                    <SelectValue placeholder="Tanlang" />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      {teachers.data?.map((t) => (
                        <SelectItem key={t.id} value={t.id}>
                          {t.full_name}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  </SelectContent>
                </Select>
              </Field>
              <Field>
                <FieldLabel>Xona</FieldLabel>
                <Select value={f.room_id} onValueChange={set("room_id")}>
                  <SelectTrigger className="w-full">
                    <SelectValue placeholder="Ixtiyoriy" />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      {rooms.data?.map((r) => (
                        <SelectItem key={r.id} value={r.id}>
                          {r.name} ({r.capacity})
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  </SelectContent>
                </Select>
              </Field>
            </div>
            <Field>
              <FieldLabel>Dars kunlari</FieldLabel>
              <ToggleGroup type="multiple" variant="outline" value={f.week_days} onValueChange={set("week_days")}>
                {WEEK_DAYS.map((d) => (
                  <ToggleGroupItem key={d.value} value={String(d.value)} aria-label={d.long}>
                    {d.short}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            </Field>
            <div className="grid gap-6 sm:grid-cols-3">
              <Field>
                <FieldLabel htmlFor="g-start">Boshlanish</FieldLabel>
                <Input id="g-start" type="date" value={f.start_date} onChange={(e) => set("start_date")(e.target.value)} />
              </Field>
              <Field>
                <FieldLabel htmlFor="g-from">Soat</FieldLabel>
                <Input id="g-from" type="time" value={f.start_time} onChange={(e) => set("start_time")(e.target.value)} />
              </Field>
              <Field>
                <FieldLabel htmlFor="g-to">gacha</FieldLabel>
                <Input id="g-to" type="time" value={f.end_time} onChange={(e) => set("end_time")(e.target.value)} />
              </Field>
            </div>
            <div className="grid gap-6 sm:grid-cols-2">
              <Field>
                <FieldLabel htmlFor="g-lessons">Darslar soni</FieldLabel>
                <Input
                  id="g-lessons"
                  type="number"
                  min={1}
                  placeholder={course ? String(course.total_lessons) : ""}
                  value={f.total_lessons}
                  onChange={(e) => set("total_lessons")(e.target.value)}
                />
                <FieldDescription>Bo'sh bo'lsa kursdagi son olinadi</FieldDescription>
              </Field>
              <Field>
                <FieldLabel htmlFor="g-cap">O'rinlar</FieldLabel>
                <Input id="g-cap" type="number" min={1} value={f.capacity} onChange={(e) => set("capacity")(e.target.value)} />
              </Field>
            </div>
          </FieldGroup>
          <SheetFooter>
            <Button type="submit" disabled={create.isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              Yaratish
            </Button>
          </SheetFooter>
        </form>
      </SheetContent>
    </Sheet>
  )
}
