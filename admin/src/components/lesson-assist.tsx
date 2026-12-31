import { useMutation } from "@tanstack/react-query"
import { SparklesIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { LabelInfo } from "@/components/info-hint"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Field, FieldGroup } from "@/components/ui/field"
import { Spinner } from "@/components/ui/spinner"
import { Textarea } from "@/components/ui/textarea"
import { useT } from "@/i18n"
import { api, errorMessage } from "@/lib/api"

/** `{en:...}`, `{tr:...}` ... — ovoz uchun til belgisi bor-yo'qligi */
export const hasMarks = (text: string) => /\{(uz|en|ru|tr|ko):[^{}]*\}/.test(text)

/**
 * AI yordamchi: talaffuz uchun til belgilarini qo'yadi. O'qituvchi natijani ko'rib, o'zi qo'llaydi.
 * `onSkip` berilsa — audio yaratish oldidan so'ralmoqda ("Yo'q" bosilsa belgisiz yaratiladi).
 */
export function LessonAssist({
  groupId,
  content,
  open,
  onClose,
  onApply,
  onSkip,
}: {
  groupId: string
  content: string
  open: boolean
  onClose: () => void
  onApply: (content: string) => void
  onSkip?: () => void
}) {
  const t = useT()
  const [note, setNote] = useState("")
  const [result, setResult] = useState<string>()
  const assist = useMutation({
    mutationFn: () => api.post<{ content: string }>(`/groups/${groupId}/plan/assist`, { content, note }).then((r) => r.data.content),
    onSuccess: setResult,
    onError: (e) => toast.error(errorMessage(e)),
  })
  const close = () => {
    setResult(undefined)
    setNote("")
    assist.reset()
    onClose()
  }

  return (
    <Dialog open={open} onOpenChange={(v) => !v && !assist.isPending && close()}>
      <DialogContent className="flex max-h-[90vh] flex-col gap-4 sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <SparklesIcon className="size-4" />
            {result ? t.assist.resultTitle : t.assist.title}
          </DialogTitle>
          <DialogDescription>{result ? t.assist.resultDesc : t.assist.desc}</DialogDescription>
        </DialogHeader>
        {result ? (
          <Textarea className="min-h-[40vh] flex-1 text-base leading-7" value={result} onChange={(e) => setResult(e.target.value)} />
        ) : (
          <FieldGroup>
            <Field>
              <LabelInfo htmlFor="assist-note" help={t.help.lessonAssist}>
                {t.assist.note} ({t.common.optional})
              </LabelInfo>
              <Textarea
                id="assist-note"
                rows={3}
                maxLength={500}
                placeholder={t.assist.notePlaceholder}
                value={note}
                disabled={assist.isPending}
                onChange={(e) => setNote(e.target.value)}
              />
            </Field>
          </FieldGroup>
        )}
        <DialogFooter>
          {result ? (
            <>
              <Button variant="outline" onClick={close}>
                {t.common.cancel}
              </Button>
              <Button
                onClick={() => {
                  onApply(result)
                  close()
                }}
              >
                {onSkip ? t.assist.applyAndCreate : t.assist.apply}
              </Button>
            </>
          ) : (
            <>
              <Button
                variant="outline"
                disabled={assist.isPending}
                onClick={() => {
                  close()
                  onSkip?.()
                }}
              >
                {onSkip ? t.assist.no : t.common.cancel}
              </Button>
              <Button disabled={assist.isPending} onClick={() => assist.mutate()}>
                {assist.isPending && <Spinner data-icon="inline-start" />}
                {assist.isPending ? t.assist.working : t.assist.yes}
              </Button>
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
