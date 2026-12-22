import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"

import { TitleInfo } from "@/components/info-hint"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage, type RemindResult } from "@/lib/api"

/**
 * To'lov eslatmasi: avval ko'rib chiqish (hech narsa yuborilmaydi), keyin tasdiqlash.
 * `studentIds`: null — yopiq; [] — barcha qarzdorlar; boshqasi — tanlanganlar.
 */
export function RemindDialog({ studentIds, onClose }: { studentIds: string[] | null; onClose: () => void }) {
  const t = useT()
  const qc = useQueryClient()
  const open = studentIds !== null
  const ids = studentIds ?? []
  const post = (confirm: boolean) => api.post<RemindResult>("/payments/remind", { student_ids: ids, confirm }).then((r) => r.data)

  const preview = useQuery({
    queryKey: ["remind-preview", ids],
    queryFn: () => post(false),
    enabled: open,
    gcTime: 0,
    staleTime: 0,
  })
  const send = useMutation({
    mutationFn: () => post(true),
    onSuccess: () => {
      toast.success(t.pay.rSentToast)
      qc.invalidateQueries({ queryKey: ["notifications"] })
      onClose()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const r = preview.data

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            <TitleInfo help={t.help.payRemind}>{t.pay.remindTitle}</TitleInfo>
          </DialogTitle>
          <DialogDescription>{t.pay.remindDesc}</DialogDescription>
        </DialogHeader>
        {preview.isLoading || !r ? (
          <div className="flex items-center gap-2 text-sm text-muted-foreground">
            {preview.isError ? (
              errorMessage(preview.error)
            ) : (
              <>
                <Spinner /> {t.pay.rChecking}
              </>
            )}
          </div>
        ) : (
          <div className="flex flex-col gap-3 text-sm">
            {r.messages === 0 ? (
              <Alert>
                <AlertTitle>{t.pay.rNone}</AlertTitle>
              </Alert>
            ) : (
              <>
                <div className="flex flex-col gap-1">
                  <span className="font-medium">{t.pay.rStudents(r.students)}</span>
                  <span className="text-muted-foreground">{t.pay.rMessages(r.messages)}</span>
                </div>
                {!r.telegram_enabled && (
                  <Alert>
                    <AlertDescription>{t.pay.rTelegramOff}</AlertDescription>
                  </Alert>
                )}
                <div className="flex flex-col gap-2">
                  <span className="text-muted-foreground">{t.pay.rSample}</span>
                  {r.sample.map((s) => (
                    <div key={s.lang} className="flex flex-col gap-1 rounded-md border p-3">
                      <Badge variant="secondary" className="w-fit">
                        {s.lang.toUpperCase()}
                      </Badge>
                      <p>{s.text}</p>
                    </div>
                  ))}
                </div>
              </>
            )}
            {r.skipped_no_parent > 0 && <span className="text-muted-foreground">{t.pay.rNoParent(r.skipped_no_parent)}</span>}
            {r.skipped_recent > 0 && (
              <span className="text-muted-foreground">{t.pay.rRecent(r.skipped_recent, r.cooldown_days)}</span>
            )}
          </div>
        )}
        <DialogFooter>
          <Button disabled={!r || r.messages === 0 || send.isPending} onClick={() => send.mutate()}>
            {send.isPending && <Spinner data-icon="inline-start" />}
            {t.pay.rSend}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
