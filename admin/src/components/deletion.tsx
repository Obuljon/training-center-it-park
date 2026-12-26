import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { TriangleAlertIcon, UndoIcon } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"

import { InfoHint } from "@/components/info-hint"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { useT } from "@/i18n"
import { api, errorMessage, type DeletionStatus } from "@/lib/api"
import { auth } from "@/lib/auth"
import { useFmt } from "@/lib/format"

/** Qolgan vaqt (soat va daqiqa), har 30 soniyada yangilanadi */
function useLeft(at: string) {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 30_000)
    return () => clearInterval(id)
  }, [])
  const min = Math.max(0, Math.ceil((new Date(at).getTime() - now) / 60_000))
  return { h: Math.floor(min / 60), m: min % 60 }
}

/** Markaz o'chirishga qo'yilgan bo'lsa — admin va uning xodimlari har sahifada ko'radigan ogohlantirish */
export function DeletionBanner() {
  const isOwner = auth.getUser()?.role === "owner"
  const { data } = useQuery({
    queryKey: ["deletion-status"],
    queryFn: () => api.get<DeletionStatus>("/auth/deletion").then((r) => r.data),
    refetchInterval: 60_000,
    enabled: !isOwner,
  })
  return data?.deletion_at ? <Warning at={data.deletion_at} phone={data.owner_phone} /> : null
}

function Warning({ at, phone }: { at: string; phone: string | null }) {
  const t = useT()
  const { dateTime } = useFmt()
  const { h, m } = useLeft(at)
  return (
    <Alert variant="destructive">
      <TriangleAlertIcon />
      <AlertTitle>{t.deletion.bannerTitle(h, m)}</AlertTitle>
      <AlertDescription>
        {t.deletion.bannerDesc(dateTime(at))} {phone && t.deletion.contact(phone)}
      </AlertDescription>
    </Alert>
  )
}

/** Owner uchun: admin yonidagi "... dan keyin o'chadi" yorlig'i va to'xtatish tugmasi */
export function DeletionBadge({ personId, at, canCancel }: { personId: string; at: string; canCancel: boolean }) {
  const t = useT()
  const qc = useQueryClient()
  const { h, m } = useLeft(at)
  const cancel = useMutation({
    mutationFn: () => api.delete(`/persons/${personId}/deletion`),
    onSuccess: () => {
      toast.success(t.deletion.cancelled)
      void qc.invalidateQueries()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  return (
    <div className="flex flex-wrap items-center gap-1">
      <Badge variant="destructive">{t.deletion.badge(h, m)}</Badge>
      {canCancel && (
        <>
          <Button size="sm" variant="outline" disabled={cancel.isPending} onClick={() => cancel.mutate()}>
            <UndoIcon data-icon="inline-start" />
            {t.deletion.cancel}
          </Button>
          <InfoHint help={t.help.adminDeletion} />
        </>
      )}
    </div>
  )
}
