import { CheckIcon, CopyIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Field, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { useT } from "@/i18n"

/** Yangi login va vaqtinchalik parol — faqat bir marta ko'rsatiladi, nusxalab o'quvchiga beriladi */
export function CredentialsDialog({
  creds,
  onClose,
}: {
  creds: { login: string; password: string } | null
  onClose: () => void
}) {
  const t = useT()
  const [copied, setCopied] = useState(false)
  const copy = async () => {
    if (!creds) return
    await navigator.clipboard.writeText(`${t.access.login}: ${creds.login}\n${t.access.password}: ${creds.password}`)
    setCopied(true)
    toast.success(t.access.copied)
    setTimeout(() => setCopied(false), 2000)
  }
  return (
    <Dialog open={!!creds} onOpenChange={(v) => !v && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t.access.credsTitle}</DialogTitle>
          <DialogDescription>{t.access.credsDesc}</DialogDescription>
        </DialogHeader>
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor="cr-login">{t.access.login}</FieldLabel>
            <Input id="cr-login" readOnly value={creds?.login ?? ""} className="font-mono" />
          </Field>
          <Field>
            <FieldLabel htmlFor="cr-pass">{t.access.password}</FieldLabel>
            <Input id="cr-pass" readOnly value={creds?.password ?? ""} className="font-mono" />
          </Field>
        </FieldGroup>
        <DialogFooter>
          <Button variant="outline" onClick={copy}>
            {copied ? <CheckIcon data-icon="inline-start" /> : <CopyIcon data-icon="inline-start" />}
            {t.access.copy}
          </Button>
          <Button onClick={onClose}>{t.common.close}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
