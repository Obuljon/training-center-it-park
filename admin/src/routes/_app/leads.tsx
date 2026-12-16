import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { InboxIcon, UserCheckIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { api, errorMessage, type Lead } from "@/lib/api"
import { dateTime } from "@/lib/format"

export const Route = createFileRoute("/_app/leads")({ component: Leads })

const STATUS: Record<Lead["status"], string> = {
  new: "Yangi",
  contacted: "Bog'lanildi",
  trial: "Sinov darsi",
  enrolled: "O'quvchi",
  rejected: "Rad etildi",
}

function Leads() {
  const qc = useQueryClient()
  const [filter, setFilter] = useState<string>("new")
  const { data, isLoading } = useQuery({
    queryKey: ["leads", filter],
    queryFn: () => api.get<Lead[]>("/leads", { params: { status: filter === "all" ? undefined : filter } }).then((r) => r.data),
  })
  const update = useMutation({
    mutationFn: ({ id, status }: { id: string; status: string }) => api.patch(`/leads/${id}`, { status }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["leads"] }),
    onError: (e) => toast.error(errorMessage(e)),
  })
  const convert = useMutation({
    mutationFn: (id: string) => api.post(`/leads/${id}/convert`),
    onSuccess: () => {
      toast.success("O'quvchi yaratildi", { description: "Endi o'quvchi sahifasida ota-ona ma'lumotlarini kiriting" })
      qc.invalidateQueries({ queryKey: ["leads"] })
      qc.invalidateQueries({ queryKey: ["students"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <>
      <PageHeader title="Arizalar" description="Landing sahifadan kelgan arizalar (lidlar)" />
      <ToggleGroup type="single" variant="outline" value={filter} onValueChange={(v) => v && setFilter(v)}>
        <ToggleGroupItem value="all">Barchasi</ToggleGroupItem>
        {Object.entries(STATUS).map(([k, v]) => (
          <ToggleGroupItem key={k} value={k}>
            {v}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<InboxIcon />} title="Ariza yo'q" />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">Ism</TableHead>
                  <TableHead>Telefon</TableHead>
                  <TableHead>Kurs</TableHead>
                  <TableHead>Vaqt</TableHead>
                  <TableHead>Holat</TableHead>
                  <TableHead className="pr-4" />
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.map((l) => (
                  <TableRow key={l.id}>
                    <TableCell className="pl-4 font-medium">{l.full_name}</TableCell>
                    <TableCell>
                      <a href={`tel:${l.phone}`} className="hover:underline">
                        {l.phone}
                      </a>
                    </TableCell>
                    <TableCell>{l.course_name ?? "—"}</TableCell>
                    <TableCell className="text-muted-foreground">{dateTime(l.created_at)}</TableCell>
                    <TableCell>
                      {l.status === "enrolled" ? (
                        <StatusBadge status="enrolled">{STATUS.enrolled}</StatusBadge>
                      ) : (
                        <Select value={l.status} onValueChange={(status) => update.mutate({ id: l.id, status })}>
                          <SelectTrigger size="sm" className="w-36">
                            <SelectValue />
                          </SelectTrigger>
                          <SelectContent>
                            <SelectGroup>
                              {Object.entries(STATUS)
                                .filter(([k]) => k !== "enrolled")
                                .map(([k, v]) => (
                                  <SelectItem key={k} value={k}>
                                    {v}
                                  </SelectItem>
                                ))}
                            </SelectGroup>
                          </SelectContent>
                        </Select>
                      )}
                    </TableCell>
                    <TableCell className="pr-4 text-right">
                      {!l.student_id && (
                        <Button size="sm" variant="outline" onClick={() => convert.mutate(l.id)}>
                          <UserCheckIcon data-icon="inline-start" />
                          O'quvchiga aylantirish
                        </Button>
                      )}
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
