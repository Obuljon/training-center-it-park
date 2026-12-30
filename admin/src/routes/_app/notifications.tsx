import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { BellOffIcon, BellRingIcon, MessageSquareTextIcon, MicIcon, RotateCwIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { InfoHint } from "@/components/info-hint"
import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { api, errorMessage, type NotificationJob, type NotificationsStatus } from "@/lib/api"
import { useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/notifications")({ component: Notifications })

function Notifications() {
  const t = useT()
  const { dateTime } = useFmt()
  const qc = useQueryClient()
  const [filter, setFilter] = useState("all")
  const { data, isLoading } = useQuery({
    queryKey: ["notifications", filter],
    queryFn: () =>
      api
        .get<NotificationJob[]>("/notifications", { params: { status: filter === "all" ? undefined : filter } })
        .then((r) => r.data),
    refetchInterval: 10_000,
  })
  const { data: status } = useQuery({
    queryKey: ["notifications", "status"],
    queryFn: () => api.get<NotificationsStatus>("/notifications/status").then((r) => r.data),
    staleTime: 60_000,
  })
  const retry = useMutation({
    mutationFn: (id: string) => api.post(`/notifications/${id}/retry`),
    onSuccess: () => {
      toast.success(t.notifications.retried)
      qc.invalidateQueries({ queryKey: ["notifications"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <>
      <PageHeader title={t.notifications.title} description={t.notifications.desc} />
      {status && !status.enabled && (
        <Alert>
          <BellOffIcon />
          <AlertTitle className="flex items-center gap-1">
            {t.notifications.disabledTitle}
            <InfoHint help={t.help.notifDisabled} side="bottom" />
          </AlertTitle>
          <AlertDescription>{t.notifications.disabledDesc}</AlertDescription>
        </Alert>
      )}
      <ToggleGroup type="single" variant="outline" spacing={1} className="flex-wrap" value={filter} onValueChange={(v) => v && setFilter(v)}>
        <ToggleGroupItem value="all">{t.notifications.all}</ToggleGroupItem>
        {(["pending", "sent", "failed", "cancelled", "expired"] as const).map((s) => (
          <ToggleGroupItem key={s} value={s}>
            {t.notifStatus[s]}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<BellRingIcon />} title={t.notifications.empty} description={t.notifications.emptyDesc} />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">{t.notifications.student}</TableHead>
                  <TableHead>{t.notifications.to}</TableHead>
                  <TableHead>{t.notifications.type}</TableHead>
                  <TableHead>{t.notifications.time}</TableHead>
                  <TableHead>
                    <div className="flex items-center gap-1">
                      {t.notifications.status}
                      <InfoHint help={t.help.notifStatuses} />
                    </div>
                  </TableHead>
                  <TableHead className="pr-4 text-right">
                    <InfoHint help={t.help.notifRetry} />
                  </TableHead>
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
                            <span className="text-xs">{n.language.toUpperCase()}</span>
                            {n.kind === "payment_due" && <Badge variant="outline">{t.pay.kindDue}</Badge>}
                          </div>
                        </TooltipTrigger>
                        <TooltipContent className="max-w-sm">{n.text}</TooltipContent>
                      </Tooltip>
                    </TableCell>
                    <TableCell className="text-muted-foreground">{dateTime(n.sent_at ?? n.send_after)}</TableCell>
                    <TableCell>
                      <div className="flex flex-col gap-1">
                        <StatusBadge status={n.status}>{t.notifStatus[n.status]}</StatusBadge>
                        {n.last_error && <span className="max-w-xs text-xs text-destructive">{n.last_error}</span>}
                      </div>
                    </TableCell>
                    <TableCell className="pr-4 text-right">
                      {(n.status === "failed" || n.status === "cancelled" || n.status === "expired") && (
                        <Button size="sm" variant="outline" onClick={() => retry.mutate(n.id)}>
                          <RotateCwIcon data-icon="inline-start" />
                          {t.notifications.retry}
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
