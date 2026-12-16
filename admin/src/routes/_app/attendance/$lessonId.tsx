import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute, useNavigate } from "@tanstack/react-router"
import { CheckCheckIcon, LockIcon, SendIcon } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"

import { PageHeader, TableSkeleton } from "@/components/page"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardFooter } from "@/components/ui/card"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { api, errorMessage, type AttendanceSheet, type AttendanceStatus } from "@/lib/api"
import { ATTENDANCE_LABEL, date, hhmm } from "@/lib/format"

export const Route = createFileRoute("/_app/attendance/$lessonId")({ component: MarkAttendance })

const OPTIONS: AttendanceStatus[] = ["present", "late", "excused", "absent"]

function MarkAttendance() {
  const { lessonId } = Route.useParams()
  const navigate = useNavigate()
  const qc = useQueryClient()
  const sheet = useQuery({
    queryKey: ["attendance", lessonId],
    queryFn: () => api.get<AttendanceSheet>(`/lessons/${lessonId}/attendance`).then((r) => r.data),
  })
  const [marks, setMarks] = useState<Record<string, AttendanceStatus>>({})

  useEffect(() => {
    if (sheet.data) {
      setMarks(Object.fromEntries(sheet.data.rows.filter((r) => r.status).map((r) => [r.student_id, r.status!])))
    }
  }, [sheet.data])

  const save = useMutation({
    mutationFn: () =>
      api
        .put<{ notifications_queued: number }>(`/lessons/${lessonId}/attendance`, {
          items: Object.entries(marks).map(([student_id, status]) => ({ student_id, status })),
        })
        .then((r) => r.data),
    onSuccess: (r) => {
      toast.success("Yo'qlama saqlandi", {
        description: r.notifications_queued ? `${r.notifications_queued} ta ota-onaga Telegram xabar navbatga qo'yildi` : undefined,
      })
      qc.invalidateQueries({ queryKey: ["lessons"] })
      qc.invalidateQueries({ queryKey: ["attendance", lessonId] })
      navigate({ to: "/attendance" })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  if (sheet.isLoading || !sheet.data) return <TableSkeleton />
  const s = sheet.data
  const unmarked = s.rows.filter((r) => !marks[r.student_id]).length
  const absent = Object.values(marks).filter((m) => m === "absent").length

  return (
    <>
      <PageHeader
        title={`${s.group_name} — yo'qlama`}
        description={`${s.course_name} · ${date(s.date)}, ${hhmm(s.start_time)}`}
        actions={
          s.editable && (
            <Button
              variant="outline"
              onClick={() => setMarks(Object.fromEntries(s.rows.map((r) => [r.student_id, marks[r.student_id] ?? "present"])))}
            >
              <CheckCheckIcon data-icon="inline-start" />
              Qolganlar keldi
            </Button>
          )
        }
      />

      {!s.editable && (
        <Alert>
          <LockIcon />
          <AlertTitle>Yo'qlama qulflangan</AlertTitle>
          <AlertDescription>Yo'qlama faqat dars kuni qilinadi. Tuzatish kerak bo'lsa, managerga murojaat qiling.</AlertDescription>
        </Alert>
      )}

      <Card className="py-0">
        <CardContent className="px-0">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead className="w-10 pl-4">#</TableHead>
                <TableHead>O'quvchi</TableHead>
                <TableHead className="pr-4 text-right">Holat</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {s.rows.map((r, i) => (
                <TableRow key={r.student_id} data-state={marks[r.student_id] === "absent" ? "selected" : undefined}>
                  <TableCell className="pl-4 text-muted-foreground">{i + 1}</TableCell>
                  <TableCell>
                    <div className="flex items-center gap-2 font-medium">
                      {r.full_name}
                      {r.has_parent_telegram && (
                        <Tooltip>
                          <TooltipTrigger asChild>
                            <SendIcon className="size-3.5 text-muted-foreground" />
                          </TooltipTrigger>
                          <TooltipContent>Kelmasa ota-onaga Telegram xabar boradi</TooltipContent>
                        </Tooltip>
                      )}
                    </div>
                  </TableCell>
                  <TableCell className="pr-4">
                    <div className="flex justify-end">
                      <ToggleGroup
                        type="single"
                        variant="outline"
                        size="sm"
                        disabled={!s.editable}
                        value={marks[r.student_id] ?? ""}
                        onValueChange={(v) => v && setMarks((m) => ({ ...m, [r.student_id]: v as AttendanceStatus }))}
                      >
                        {OPTIONS.map((o) => (
                          <ToggleGroupItem key={o} value={o}>
                            {ATTENDANCE_LABEL[o]}
                          </ToggleGroupItem>
                        ))}
                      </ToggleGroup>
                    </div>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
        {s.editable && (
          <CardFooter className="justify-between gap-4 border-t py-4">
            <span className="text-sm text-muted-foreground">
              {unmarked > 0 ? `${unmarked} ta o'quvchi belgilanmagan` : `Kelmaganlar: ${absent}`}
            </span>
            <Button onClick={() => save.mutate()} disabled={save.isPending || Object.keys(marks).length === 0}>
              {save.isPending && <Spinner data-icon="inline-start" />}
              Saqlash
            </Button>
          </CardFooter>
        )}
      </Card>
    </>
  )
}
