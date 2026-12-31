import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { LinkIcon, UsersRoundIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { InfoHint, LabelInfo } from "@/components/info-hint"
import { EmptyState, StatusBadge } from "@/components/page"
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
import { Field, FieldLabel } from "@/components/ui/field"
import { ScrollArea } from "@/components/ui/scroll-area"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { useT } from "@/i18n"
import { api, errorMessage, type Group } from "@/lib/api"
import { hhmm, useFmt } from "@/lib/format"

const isOpen = (g: Group) => g.status === "draft" || g.status === "active"

/**
 * O'quvchini guruh(lar)ga biriktirish — o'quvchini yaratishdan ALOHIDA qadam.
 * Bitta o'quvchi bir nechta guruhda (kursda) o'qiy oladi.
 */
export function AssignStudentToGroups({ studentId, enrolled }: { studentId: string; enrolled: string[] }) {
  const t = useT()
  const qc = useQueryClient()
  const [open, setOpen] = useState(false)
  const [picked, setPicked] = useState<string[]>([])
  const groups = useQuery({
    queryKey: ["groups"],
    queryFn: () => api.get<Group[]>("/groups").then((r) => r.data),
    enabled: open,
  })
  const available = groups.data?.filter((g) => isOpen(g) && !enrolled.includes(g.id)) ?? []

  const assign = useMutation({
    mutationFn: async () => {
      for (const gid of picked) await api.post(`/groups/${gid}/students`, { student_ids: [studentId] })
    },
    onSuccess: () => {
      toast.success(t.assign.studentDone(picked.length))
      setPicked([])
      setOpen(false)
      qc.invalidateQueries({ queryKey: ["student", studentId] })
      qc.invalidateQueries({ queryKey: ["students"] })
      qc.invalidateQueries({ queryKey: ["groups"] })
    },
    onError: (e) => {
      toast.error(errorMessage(e))
      // Qisman bajarilgan bo'lishi mumkin — ro'yxat yangilanadi
      qc.invalidateQueries({ queryKey: ["student", studentId] })
    },
  })

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button size="sm">
          <LinkIcon data-icon="inline-start" />
          {t.assign.button}
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle className="flex items-center gap-1">
            {t.assign.studentTitle}
            <InfoHint help={t.help.assignStudent} />
          </DialogTitle>
          <DialogDescription>{t.assign.studentDesc}</DialogDescription>
        </DialogHeader>
        <ScrollArea className="h-72 rounded-md border">
          <div className="flex flex-col">
            {available.map((g) => (
              <Field key={g.id} orientation="horizontal" className="border-b px-3 py-2 last:border-0">
                <Checkbox
                  id={`as-${g.id}`}
                  checked={picked.includes(g.id)}
                  onCheckedChange={(c) => setPicked((p) => (c ? [...p, g.id] : p.filter((x) => x !== g.id)))}
                />
                <FieldLabel htmlFor={`as-${g.id}`} className="flex-col items-start gap-0 font-normal">
                  <span>
                    {g.name} — {g.course_name}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    {g.teacher_name} · {g.students_count}/{g.capacity}
                  </span>
                </FieldLabel>
              </Field>
            ))}
            {groups.isLoading && <p className="p-4 text-center text-sm text-muted-foreground">…</p>}
            {!groups.isLoading && available.length === 0 && (
              <p className="p-4 text-center text-sm text-muted-foreground">{t.assign.studentEmpty}</p>
            )}
          </div>
        </ScrollArea>
        <DialogFooter>
          <Button onClick={() => assign.mutate()} disabled={!picked.length || assign.isPending}>
            {assign.isPending && <Spinner data-icon="inline-start" />}
            {t.assign.studentSubmit(picked.length)}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

/**
 * O'qituvchi sahifasida: u dars beradigan guruhlar va guruhga biriktirish (o'qituvchini yaratishdan ALOHIDA qadam).
 * Bitta o'qituvchi bir nechta guruhda dars bera oladi; guruhda esa bitta o'qituvchi bo'ladi.
 */
export function TeacherGroups({ teacherId, canAssign }: { teacherId: string; canAssign: boolean }) {
  const t = useT()
  const { weekDays } = useFmt()
  const mine = useQuery({
    queryKey: ["groups", "teacher", teacherId],
    queryFn: () => api.get<Group[]>("/groups", { params: { teacher_id: teacherId } }).then((r) => r.data),
  })
  const rows = mine.data ?? []

  return (
    <Card className="py-0">
      <CardHeader className="pt-6">
        <CardTitle>{t.assign.teacherTitle}</CardTitle>
        <CardDescription>{t.assign.teacherDesc}</CardDescription>
        {canAssign && (
          <CardAction>
            <AssignTeacherDialog teacherId={teacherId} />
          </CardAction>
        )}
      </CardHeader>
      <CardContent className="px-0">
        {rows.length === 0 ? (
          <EmptyState
            icon={<UsersRoundIcon />}
            title={t.assign.teacherNone}
            description={canAssign ? t.assign.teacherNoneHint : undefined}
          />
        ) : (
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead className="pl-4">{t.groups.group}</TableHead>
                <TableHead>{t.assign.course}</TableHead>
                <TableHead className="hidden md:table-cell">{t.assign.schedule}</TableHead>
                <TableHead>{t.assign.students}</TableHead>
                <TableHead className="pr-4">{t.assign.status}</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((g) => (
                <TableRow key={g.id}>
                  <TableCell className="pl-4 font-medium">
                    <Link to="/groups/$id" params={{ id: g.id }} className="underline-offset-4 hover:underline">
                      {g.name}
                    </Link>
                  </TableCell>
                  <TableCell>{g.course_name}</TableCell>
                  <TableCell className="hidden md:table-cell">
                    {weekDays(g.week_days)} · {hhmm(g.start_time)}–{hhmm(g.end_time)}
                  </TableCell>
                  <TableCell className="tabular-nums">
                    {g.students_count}/{g.capacity}
                  </TableCell>
                  <TableCell className="pr-4">
                    <StatusBadge status={g.status}>{t.groupStatus[g.status]}</StatusBadge>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
      </CardContent>
    </Card>
  )
}

function AssignTeacherDialog({ teacherId }: { teacherId: string }) {
  const t = useT()
  const qc = useQueryClient()
  const [open, setOpen] = useState(false)
  const [groupId, setGroupId] = useState("")
  const groups = useQuery({
    queryKey: ["groups"],
    queryFn: () => api.get<Group[]>("/groups").then((r) => r.data),
    enabled: open,
  })
  // Guruh boshlangach o'qituvchisini almashtirib bo'lmaydi (jadval tuzilgan): faqat qoralama guruhlar
  const available = groups.data?.filter((g) => g.status === "draft" && g.teacher_id !== teacherId) ?? []

  const assign = useMutation({
    mutationFn: () => api.patch(`/groups/${groupId}`, { teacher_id: teacherId }),
    onSuccess: () => {
      toast.success(t.assign.teacherDone)
      setGroupId("")
      setOpen(false)
      qc.invalidateQueries({ queryKey: ["groups"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button size="sm">
          <LinkIcon data-icon="inline-start" />
          {t.assign.button}
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t.assign.teacherDlgTitle}</DialogTitle>
          <DialogDescription>{t.assign.teacherDlgDesc}</DialogDescription>
        </DialogHeader>
        <Field>
          <LabelInfo htmlFor="assign-group" help={t.help.assignTeacher}>
            {t.groups.group}
          </LabelInfo>
          <Select value={groupId} onValueChange={setGroupId} disabled={available.length === 0}>
            <SelectTrigger id="assign-group" className="w-full">
              <SelectValue
                placeholder={available.length === 0 && !groups.isLoading ? t.assign.teacherNoDraft : t.assign.teacherPick}
              />
            </SelectTrigger>
            <SelectContent>
              <SelectGroup>
                {available.map((g) => (
                  <SelectItem key={g.id} value={g.id}>
                    {g.name} — {g.course_name} ({t.assign.teacherCurrent(g.teacher_name)})
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
        </Field>
        <DialogFooter>
          <Button onClick={() => assign.mutate()} disabled={!groupId || assign.isPending}>
            {assign.isPending && <Spinner data-icon="inline-start" />}
            {t.assign.teacherSubmit}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
