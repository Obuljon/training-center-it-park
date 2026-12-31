import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { MonitorIcon, SmartphoneIcon, TabletIcon } from "lucide-react"
import { toast } from "sonner"

import { InfoHint } from "@/components/info-hint"
import { TableSkeleton } from "@/components/page"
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
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Separator } from "@/components/ui/separator"
import { useT } from "@/i18n"
import { api, errorMessage, type AuthSession } from "@/lib/api"
import { useFmt } from "@/lib/format"

const ICONS = { desktop: MonitorIcon, mobile: SmartphoneIcon, tablet: TabletIcon }

/** Kirgan qurilmalar va tarix. `personId` berilmasa — o'z qurilmalari, berilsa — xodimniki. */
export function DevicesCard({ personId }: { personId?: string }) {
  const t = useT()
  const { dateTime } = useFmt()
  const qc = useQueryClient()
  const base = personId ? `/persons/${personId}/sessions` : "/auth/sessions"
  const { data, isLoading } = useQuery({
    queryKey: ["sessions", personId ?? "me"],
    queryFn: () => api.get<AuthSession[]>(base).then((r) => r.data),
    refetchInterval: 30_000,
  })
  const revoke = useMutation({
    mutationFn: (id: string) => api.delete(`${base}/${id}`),
    onSuccess: () => {
      toast.success(t.devices.revoked)
      void qc.invalidateQueries({ queryKey: ["sessions"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-1">
          {t.devices.title}
          <InfoHint help={t.help.devices} />
        </CardTitle>
        <CardDescription>{t.devices.desc}</CardDescription>
      </CardHeader>
      <CardContent>
        {isLoading ? (
          <TableSkeleton rows={2} />
        ) : !data?.length ? (
          <p className="text-sm text-muted-foreground">{t.devices.empty}</p>
        ) : (
          <ul className="flex flex-col gap-3">
            {data.map((s, i) => {
              const Icon = ICONS[s.kind]
              return (
                <li key={s.id} className="flex flex-col gap-3">
                  {i > 0 && <Separator />}
                  <div className="flex flex-wrap items-center gap-3">
                    <Icon className={s.active ? "size-5" : "size-5 text-muted-foreground"} />
                    <div className="flex min-w-0 flex-1 flex-col">
                      <div className="flex flex-wrap items-center gap-2 text-sm font-medium">
                        {s.os === "?" ? t.devices.unknown : s.os} · {s.browser === "?" ? t.devices.unknown : s.browser}
                        {s.current && <Badge>{t.devices.current}</Badge>}
                        {!s.active && s.ended_reason && <Badge variant="outline">{t.devices.ended[s.ended_reason]}</Badge>}
                      </div>
                      <div className="text-xs text-muted-foreground">
                        {t.devices.signedIn}: {dateTime(s.created_at)} · {t.devices.lastSeen}: {dateTime(s.last_seen_at)} · IP {s.ip}
                      </div>
                    </div>
                    {s.active && !s.current && (
                      <AlertDialog>
                        <AlertDialogTrigger asChild>
                          <Button size="sm" variant="outline" disabled={revoke.isPending}>
                            {t.devices.revoke}
                          </Button>
                        </AlertDialogTrigger>
                        <AlertDialogContent>
                          <AlertDialogHeader>
                            <AlertDialogTitle>{t.devices.confirmTitle}</AlertDialogTitle>
                            <AlertDialogDescription>{t.devices.confirmDesc}</AlertDialogDescription>
                          </AlertDialogHeader>
                          <AlertDialogFooter>
                            <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                            <AlertDialogAction onClick={() => revoke.mutate(s.id)}>{t.devices.revoke}</AlertDialogAction>
                          </AlertDialogFooter>
                        </AlertDialogContent>
                      </AlertDialog>
                    )}
                  </div>
                </li>
              )
            })}
          </ul>
        )}
      </CardContent>
    </Card>
  )
}
