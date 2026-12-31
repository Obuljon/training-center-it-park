import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { PlusIcon, UsersRoundIcon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { LabelInfo } from "@/components/info-hint"
import { ManagerSelect } from "@/components/manager-select"
import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Field, FieldDescription, FieldGroup } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Progress } from "@/components/ui/progress"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle, SheetTrigger } from "@/components/ui/sheet"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { api, errorMessage, type Course, type Group, type Page, type Person, type Room } from "@/lib/api"
import { useT } from "@/i18n"
import { auth, isStaff } from "@/lib/auth"
import { hhmm, useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/groups/")({ component: Groups })

function Groups() {
  const t = useT()
  const { date, weekDays } = useFmt()
  const staff = isStaff(auth.getUser()?.role)
  const { data, isLoading } = useQuery({ queryKey: ["groups"], queryFn: () => api.get<Group[]>("/groups").then((r) => r.data) })

  return (
    <>
      <PageHeader title={t.groups.title} description={t.groups.desc} actions={staff && <CreateGroupSheet />} />
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<UsersRoundIcon />} title={t.groups.empty} description={t.groups.emptyDesc} />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">{t.groups.group}</TableHead>
                  <TableHead>{t.groups.schedule}</TableHead>
                  <TableHead>{t.groups.teacher}</TableHead>
                  <TableHead>{t.groups.students}</TableHead>
                  <TableHead>{t.groups.progress}</TableHead>
                  <TableHead className="pr-4">{t.groups.status}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.map((g) => (
                  <TableRow key={g.id}>
                    <TableCell className="pl-4">
                      <Link to="/groups/$id" params={{ id: g.id }} className="font-medium hover:underline">
                        {g.name}
                      </Link>
                      <div className="text-xs text-muted-foreground">
                        {g.course_name}
                        {g.district && ` · ${g.district}`}
                      </div>
                    </TableCell>
                    <TableCell>
                      <div>{weekDays(g.week_days)}</div>
                      <div className="text-xs text-muted-foreground tabular-nums">
                        {hhmm(g.start_time)}–{hhmm(g.end_time)} · {t.groups.fromDate(date(g.start_date))}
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
                          {t.groups.lessonsProgress(g.lessons_done, g.total_lessons)}
                        </span>
                      </div>
                    </TableCell>
                    <TableCell className="pr-4">
                      <StatusBadge status={g.status}>{t.groupStatus[g.status]}</StatusBadge>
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
  const t = useT()
  const qc = useQueryClient()
  const [open, setOpen] = useState(false)
  const courses = useQuery({
    queryKey: ["courses"],
    queryFn: () => api.get<Course[]>("/courses").then((r) => r.data),
    enabled: open,
  })
  const teachers = useQuery({
    queryKey: ["persons", "teacher"],
    queryFn: () =>
      api
        .get<Page<Person>>("/persons", { params: { role: "teacher", status: "active", limit: 200 } })
        .then((r) => r.data.items),
    enabled: open,
  })
  const rooms = useQuery({ queryKey: ["rooms"], queryFn: () => api.get<Room[]>("/rooms").then((r) => r.data), enabled: open })

  const [f, setF] = useState({
    course_id: "",
    name: "",
    teacher_id: "",
    manager_id: auth.getUser()?.id ?? "",
    room_id: "",
    district: "",
    start_date: new Date().toISOString().slice(0, 10),
    week_days: ["1", "3", "5"],
    start_time: "14:00",
    end_time: "16:00",
    total_lessons: "",
    capacity: "15",
  })
  const set = (k: keyof typeof f) => (v: string | string[]) => setF((s) => ({ ...s, [k]: v }))
  const course = courses.data?.find((c) => c.id === f.course_id)
  const role = auth.getUser()?.role
  const canPickManager = role === "owner" || role === "admin"

  const create = useMutation({
    mutationFn: () =>
      api.post<Group>("/groups", {
        ...f,
        room_id: f.room_id || null,
        district: f.district.trim() || null,
        // Menejer uchun backend o'zi qo'yadi
        manager_id: canPickManager ? f.manager_id || null : null,
        week_days: f.week_days.map(Number),
        total_lessons: f.total_lessons ? Number(f.total_lessons) : null,
        capacity: Number(f.capacity),
      }),
    onSuccess: () => {
      toast.success(t.groups.created, { description: t.groups.createdDesc })
      qc.invalidateQueries({ queryKey: ["groups"] })
      setOpen(false)
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  function onSubmit(e: FormEvent) {
    e.preventDefault()
    if (!f.course_id || !f.teacher_id) return toast.error(t.groups.needCourseTeacher)
    if (!f.week_days.length) return toast.error(t.groups.needDay)
    create.mutate()
  }

  return (
    <Sheet open={open} onOpenChange={setOpen}>
      <SheetTrigger asChild>
        <Button>
          <PlusIcon data-icon="inline-start" />
          {t.groups.open}
        </Button>
      </SheetTrigger>
      <SheetContent className="w-full overflow-y-auto sm:max-w-lg">
        <form onSubmit={onSubmit} className="flex h-full flex-col">
          <SheetHeader>
            <SheetTitle>{t.groups.newTitle}</SheetTitle>
            <SheetDescription>{t.groups.newDesc}</SheetDescription>
          </SheetHeader>
          <FieldGroup className="px-4">
            <Field>
              <LabelInfo help={t.help.groupCourse}>{t.groups.course}</LabelInfo>
              <Select value={f.course_id} onValueChange={set("course_id")}>
                <SelectTrigger className="w-full">
                  <SelectValue placeholder={t.groups.choose} />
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
              <LabelInfo htmlFor="g-name" help={t.help.groupName}>
                {t.groups.name}
              </LabelInfo>
              <Input id="g-name" placeholder="FE-12" value={f.name} onChange={(e) => set("name")(e.target.value)} required />
            </Field>
            <div className="grid gap-6 sm:grid-cols-2">
              <Field>
                <LabelInfo help={t.help.groupTeacher}>{t.groups.teacher}</LabelInfo>
                <Select value={f.teacher_id} onValueChange={set("teacher_id")}>
                  <SelectTrigger className="w-full">
                    <SelectValue placeholder={t.groups.choose} />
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
              {canPickManager && <ManagerSelect value={f.manager_id} onChange={set("manager_id")} />}
              <Field>
                <LabelInfo help={t.help.groupRoom}>{t.groups.room}</LabelInfo>
                <Select value={f.room_id} onValueChange={set("room_id")}>
                  <SelectTrigger className="w-full">
                    <SelectValue placeholder={t.groups.roomOptional} />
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
              <LabelInfo help={t.help.groupDays}>{t.groups.days}</LabelInfo>
              <ToggleGroup type="multiple" variant="outline" value={f.week_days} onValueChange={set("week_days")}>
                {t.weekDays.short.map((short, i) => (
                  <ToggleGroupItem key={i} value={String(i + 1)} aria-label={t.weekDays.long[i]}>
                    {short}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            </Field>
            <div className="grid gap-6 sm:grid-cols-3">
              <Field>
                <LabelInfo htmlFor="g-start" help={t.help.groupStartDate}>
                  {t.groups.startDate}
                </LabelInfo>
                <Input id="g-start" type="date" value={f.start_date} onChange={(e) => set("start_date")(e.target.value)} />
              </Field>
              <Field>
                <LabelInfo htmlFor="g-from" help={t.help.groupTime}>
                  {t.groups.from}
                </LabelInfo>
                <Input id="g-from" type="time" value={f.start_time} onChange={(e) => set("start_time")(e.target.value)} />
              </Field>
              <Field>
                <LabelInfo htmlFor="g-to" help={t.help.groupTime}>
                  {t.groups.to}
                </LabelInfo>
                <Input id="g-to" type="time" value={f.end_time} onChange={(e) => set("end_time")(e.target.value)} />
              </Field>
            </div>
            <Field>
              <LabelInfo htmlFor="g-district" help={t.help.groupDistrict}>
                {t.groups.district}
              </LabelInfo>
              <Input
                id="g-district"
                maxLength={60}
                placeholder={t.groups.districtPlaceholder}
                value={f.district}
                onChange={(e) => set("district")(e.target.value)}
              />
              <FieldDescription>{t.groups.districtDesc}</FieldDescription>
            </Field>
            <div className="grid gap-6 sm:grid-cols-2">
              <Field>
                <LabelInfo htmlFor="g-lessons" help={t.help.groupLessons}>
                  {t.groups.lessonsCount}
                </LabelInfo>
                <Input
                  id="g-lessons"
                  type="number"
                  min={1}
                  placeholder={course ? String(course.total_lessons) : ""}
                  value={f.total_lessons}
                  onChange={(e) => set("total_lessons")(e.target.value)}
                />
                <FieldDescription>{t.groups.lessonsCountDesc}</FieldDescription>
              </Field>
              <Field>
                <LabelInfo htmlFor="g-cap" help={t.help.groupCapacity}>
                  {t.groups.capacity}
                </LabelInfo>
                <Input id="g-cap" type="number" min={1} value={f.capacity} onChange={(e) => set("capacity")(e.target.value)} />
              </Field>
            </div>
          </FieldGroup>
          <SheetFooter>
            <Button type="submit" disabled={create.isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              {t.common.create}
            </Button>
          </SheetFooter>
        </form>
      </SheetContent>
    </Sheet>
  )
}
