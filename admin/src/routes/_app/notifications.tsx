import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { BellRingIcon, MessageSquareTextIcon, MicIcon, RotateCwIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { api, errorMessage, type NotificationJob } from "@/lib/api"
import { dateTime } from "@/lib/format"

export const Route = createFileRoute("/_app/notifications")({ component: Notifications })

const STATUS: Record<NotificationJob["status"], string> = {
  pending: "Navbatda",
  processing: "Yuborilmoqda",
  sent: "Yuborildi",
  failed: "Xato",
  cancelled: "Bekor qilindi",
}

function Notifications() {
  const qc = useQueryClient()
  const [filter, setFilter] = useState("all")
  const { data, isLoading } = useQuery({
    queryKey: ["notifications", filter],
    queryFn: () =>
      api.get<NotificationJob[]>("/notifications", { params: { status: filter === "all" ? undefined : filter } }).then((r) => r.data),
    refetchInterval: 10_000,
  })
  const retry = useMutation({
    mutationFn: (id: string) => api.post(`/notifications/${id}/retry`),
    onSuccess: () => {
      toast.success("Qayta navbatga qo'yildi")
      qc.invalidateQueries({ queryKey: ["notifications"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <>
      <PageHeader
        title="Ota-ona xabarlari"
        description="Dars qoldirilganda Telegram orqali yuborilgan matn va ovozli xabarlar"
      />
      <ToggleGroup type="single" variant="outline" value={filter} onValueChange={(v) => v && setFilter(v)}>
        <ToggleGroupItem value="all">Barchasi</ToggleGroupItem>
        {(["pending", "sent", "failed", "cancelled"] as const).map((s) => (
          <ToggleGroupItem key={s} value={s}>
            {STATUS[s]}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<BellRingIcon />} title="Xabar yo'q" description="O'quvchi 'Kelmadi' deb belgilanganda shu yerda paydo bo'ladi" />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">O'quvchi</TableHead>
                  <TableHead>Kimga</TableHead>
                  <TableHead>Turi</TableHead>
                  <TableHead>Vaqt</TableHead>
                  <TableHead>Holat</TableHead>
                  <TableHead className="pr-4" />
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.map((n) => (
                  <TableRow key={n.id}>
                    <TableCell className="pl-4 font-medium">{n.student_name}</TableCell>
                    <TableCell>
                      <div>{n.parent_name}</div>
                      <div className="text-xs text-muted-foreground">
                        {n.telegram_username ? `@${n.telegram_username}` : n.parent_phone}
                      </div>
                    </TableCell>
                    <TableCell>
                      <Tooltip>
                        <TooltipTrigger asChild>
                          <div className="flex gap-2 text-muted-foreground">
                            {n.send_text && <MessageSquareTextIcon className="size-4" />}
                            {n.send_voice && <MicIcon className="size-4" />}
                          </div>
                        </TooltipTrigger>
                        <TooltipContent className="max-w-sm">{n.text}</TooltipContent>
                      </Tooltip>
                    </TableCell>
                    <TableCell className="text-muted-foreground">{dateTime(n.sent_at ?? n.send_after)}</TableCell>
                    <TableCell>
                      <div className="flex flex-col gap-1">
                        <StatusBadge status={n.status}>{STATUS[n.status]}</StatusBadge>
                        {n.last_error && <span className="max-w-xs text-xs text-destructive">{n.last_error}</span>}
                      </div>
                    </TableCell>
                    <TableCell className="pr-4 text-right">
                      {(n.status === "failed" || n.status === "cancelled") && (
                        <Button size="sm" variant="outline" onClick={() => retry.mutate(n.id)}>
                          <RotateCwIcon data-icon="inline-start" />
                          Qayta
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
