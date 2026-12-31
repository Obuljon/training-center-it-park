import { useMutation, useQueryClient } from "@tanstack/react-query"
import { MailXIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { InfoHint } from "@/components/info-hint"
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage, type Person } from "@/lib/api"

/** Rahbar: xodim yoki o'quvchi emailiga kira olmay qolsa, himoyasini o'chiradi */
export function TwoFactorReset({ person }: { person: Pick<Person, "id" | "full_name" | "two_factor"> }) {
  const t = useT()
  const qc = useQueryClient()
  const [open, setOpen] = useState(false)
  const reset = useMutation({
    mutationFn: () => api.delete(`/persons/${person.id}/two-factor`),
    onSuccess: () => {
      setOpen(false)
      toast.success(t.twoFactor.resetDone)
      void qc.invalidateQueries()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  if (!person.two_factor) return null
  return (
    <>
      <Button type="button" variant="outline" onClick={() => setOpen(true)}>
        <MailXIcon data-icon="inline-start" />
        {t.twoFactor.reset}
      </Button>
      <AlertDialog open={open} onOpenChange={setOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle className="flex items-center gap-1">
              {t.twoFactor.reset}
              <InfoHint help={t.help.twoFactorReset} />
            </AlertDialogTitle>
            <AlertDialogDescription>
              {person.full_name}. {t.twoFactor.resetDesc}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
            <Button onClick={() => reset.mutate()} disabled={reset.isPending}>
              {reset.isPending && <Spinner data-icon="inline-start" />}
              {t.twoFactor.reset}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
