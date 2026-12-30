import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { InboxIcon, UserCheckIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { InfoHint } from "@/components/info-hint"
import { CredentialsDialog } from "@/components/credentials-dialog"
import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useT } from "@/i18n"
import { api, type Credentials, errorMessage, type Lead } from "@/lib/api"
import { useFmt } from "@/lib/format"

const STATUSES: Lead["status"][] = ["new", "contacted", "trial", "enrolled", "rejected"]

/** `?status=` — dashboard'dagi kartalardan filtrlangan holda ochish uchun */
export const Route = createFileRoute("/_app/leads")({
  validateSearch: (s: Record<string, unknown>): { status?: string } => ({
    status: s.status === "all" || STATUSES.includes(s.status as Lead["status"]) ? String(s.status) : undefined,
  }),
  component: Leads,
})

function Leads() {
  const t = useT()
  const { dateTime } = useFmt()
  const qc = useQueryClient()
  const [filter, setFilter] = useState<string>(Route.useSearch().status ?? "new")
  const { data, isLoading } = useQuery({
    queryKey: ["leads", filter],
    queryFn: () => api.get<Lead[]>("/leads", { params: { status: filter === "all" ? undefined : filter } }).then((r) => r.data),
  })
  const update = useMutation({
    mutationFn: ({ id, status }: { id: string; status: string }) => api.patch(`/leads/${id}`, { status }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["leads"] }),
    onError: (e) => toast.error(errorMessage(e)),
  })
  const [creds, setCreds] = useState<Credentials | null>(null)
  const convert = useMutation({
    mutationFn: (id: string) => api.post<{ credentials: Credentials }>(`/leads/${id}/convert`).then((r) => r.data),
    onSuccess: (r) => {
      setCreds(r.credentials)
      toast.success(t.leads.converted, { description: t.leads.convertedDesc })
      qc.invalidateQueries({ queryKey: ["leads"] })
      qc.invalidateQueries({ queryKey: ["students"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <>
      <PageHeader title={t.leads.title} description={t.leads.desc} />
      <ToggleGroup type="single" variant="outline" spacing={1} className="flex-wrap" value={filter} onValueChange={(v) => v && setFilter(v)}>
        <ToggleGroupItem value="all">{t.leads.all}</ToggleGroupItem>
        {STATUSES.map((k) => (
          <ToggleGroupItem key={k} value={k}>
            {t.leadStatus[k]}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<InboxIcon />} title={t.leads.empty} />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">{t.leads.name}</TableHead>
                  <TableHead>{t.leads.phone}</TableHead>
                  <TableHead>{t.leads.course}</TableHead>
                  <TableHead>{t.leads.time}</TableHead>
                  <TableHead>
                    <div className="flex items-center gap-1">
                      {t.leads.status}
                      <InfoHint help={t.help.leadStatus} />
                    </div>
                  </TableHead>
                  <TableHead className="pr-4 text-right">
                    <InfoHint help={t.help.leadConvert} />
                  </TableHead>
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
                        <StatusBadge status="enrolled">{t.leadStatus.enrolled}</StatusBadge>
                      ) : (
                        <Select value={l.status} onValueChange={(status) => update.mutate({ id: l.id, status })}>
                          <SelectTrigger size="sm" className="w-36">
                            <SelectValue />
                          </SelectTrigger>
                          <SelectContent>
                            <SelectGroup>
                              {STATUSES.filter((k) => k !== "enrolled").map((k) => (
                                <SelectItem key={k} value={k}>
                                  {t.leadStatus[k]}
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
                          {t.leads.convert}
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
      <CredentialsDialog creds={creds} onClose={() => setCreds(null)} />
    </>
  )
}
