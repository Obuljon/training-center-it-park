import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { CheckIcon, CopyIcon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { LabelInfo } from "@/components/info-hint"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Field, FieldDescription, FieldGroup } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage, type TwoFactorStatus } from "@/lib/api"
import { auth } from "@/lib/auth"

export const twoFactorQuery = {
  queryKey: ["two-factor"],
  queryFn: () => api.get<TwoFactorStatus>("/auth/2fa").then((r) => r.data),
}

/** Profil: email kod himoyasini yoqish, manzilni almashtirish, o'chirish */
export function TwoFactorCard() {
  const t = useT()
  const qc = useQueryClient()
  const navigate = useNavigate()
  const status = useQuery(twoFactorQuery)
  const [email, setEmail] = useState("")
  const [currentCode, setCurrentCode] = useState("")
  const [challenge, setChallenge] = useState<string>()
  const [code, setCode] = useState("")
  const [backup, setBackup] = useState<string[]>()
  const [copied, setCopied] = useState(false)

  const onError = (e: unknown) => toast.error(errorMessage(e))
  const clear = () => {
    setEmail("")
    setCurrentCode("")
    setCode("")
    setChallenge(undefined)
  }
  const setFlag = (two_factor: boolean) => {
    const user = auth.getUser()
    if (user) auth.setUser({ ...user, two_factor })
  }

  const sendCurrent = useMutation({
    mutationFn: () => api.post("/auth/2fa/current"),
    onSuccess: () => toast.success(t.twoFactor.sentCurrent),
    onError,
  })
  const bind = useMutation({
    mutationFn: () =>
      api.post<{ challenge: string }>("/auth/2fa/email", { email, current_code: currentCode || null }).then((r) => r.data),
    onSuccess: (r) => setChallenge(r.challenge),
    onError,
  })
  const confirm = useMutation({
    mutationFn: () => api.post<{ backup_codes: string[] }>("/auth/2fa/confirm", { challenge, code }).then((r) => r.data),
    onSuccess: (r) => {
      setFlag(true)
      setBackup(r.backup_codes)
      clear()
    },
    onError,
  })
  const disable = useMutation({
    mutationFn: () => api.post("/auth/2fa/disable", { current_code: currentCode }),
    onSuccess: () => {
      setFlag(false)
      clear()
      toast.success(t.twoFactor.disabled)
      void qc.invalidateQueries({ queryKey: twoFactorQuery.queryKey })
    },
    onError,
  })

  const s = status.data
  if (!s) return null
  const mustSetUp = s.required && !s.enabled

  function closeBackup() {
    setBackup(undefined)
    setCopied(false)
    // Majburiy ulash tugadi — bosh sahifa ochiladi
    if (mustSetUp) void navigate({ to: "/" })
    void qc.invalidateQueries({ queryKey: twoFactorQuery.queryKey })
  }

  function onSubmit(e: FormEvent) {
    e.preventDefault()
    if (challenge) confirm.mutate()
    else bind.mutate()
  }

  const busy = bind.isPending || confirm.isPending

  return (
    <Card className="max-w-2xl">
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          {t.twoFactor.title}
          <Badge variant={s.enabled ? "secondary" : "outline"}>{s.enabled ? t.twoFactor.on : t.twoFactor.off}</Badge>
        </CardTitle>
        <CardDescription>{s.enabled ? t.twoFactor.enabledDesc(s.email ?? "", s.backup_left) : t.twoFactor.desc}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {!s.available && <p className="text-sm text-muted-foreground">{t.twoFactor.unavailable}</p>}
        {s.available && (
          <form onSubmit={onSubmit}>
            <FieldGroup>
              {challenge ? (
                <Field>
                  <LabelInfo htmlFor="tf-code" help={t.help.twoFactorCode}>
                    {t.twoFactor.code}
                  </LabelInfo>
                  <Input id="tf-code" value={code} onChange={(e) => setCode(e.target.value)} autoComplete="one-time-code" autoFocus required />
                  <FieldDescription>{t.twoFactor.sentTo(email)}</FieldDescription>
                </Field>
              ) : (
                <>
                  <Field>
                    <LabelInfo htmlFor="tf-email" help={t.help.twoFactorEmail}>
                      {s.enabled ? t.twoFactor.newEmail : t.twoFactor.email}
                    </LabelInfo>
                    <Input id="tf-email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} placeholder="ism@gmail.com" required />
                  </Field>
                  {s.enabled && (
                    <Field>
                      <LabelInfo htmlFor="tf-current" help={t.help.twoFactorCurrentCode}>
                        {t.twoFactor.currentCode}
                      </LabelInfo>
                      <Input id="tf-current" value={currentCode} onChange={(e) => setCurrentCode(e.target.value)} autoComplete="off" required />
                      <Button type="button" variant="outline" size="sm" className="self-start" onClick={() => sendCurrent.mutate()} disabled={sendCurrent.isPending}>
                        {sendCurrent.isPending && <Spinner data-icon="inline-start" />}
                        {t.twoFactor.sendCurrent}
                      </Button>
                    </Field>
                  )}
                </>
              )}
              <div className="flex flex-wrap justify-end gap-2">
                {challenge && (
                  <Button type="button" variant="ghost" onClick={clear}>
                    {t.common.cancel}
                  </Button>
                )}
                {!challenge && s.enabled && !s.required && (
                  <Button type="button" variant="destructive" onClick={() => disable.mutate()} disabled={!currentCode || disable.isPending}>
                    {t.twoFactor.disable}
                  </Button>
                )}
                <Button type="submit" disabled={busy}>
                  {busy && <Spinner data-icon="inline-start" />}
                  {challenge ? t.twoFactor.confirm : t.twoFactor.sendCode}
                </Button>
              </div>
            </FieldGroup>
          </form>
        )}
      </CardContent>

      <Dialog open={!!backup} onOpenChange={(v) => !v && closeBackup()}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t.twoFactor.backupTitle}</DialogTitle>
            <DialogDescription>{t.twoFactor.backupDesc}</DialogDescription>
          </DialogHeader>
          <ul className="grid grid-cols-2 gap-2 font-mono text-sm">
            {backup?.map((c) => <li key={c}>{c}</li>)}
          </ul>
          <DialogFooter>
            <Button
              variant="outline"
              onClick={() => {
                void navigator.clipboard?.writeText(backup?.join("\n") ?? "")
                setCopied(true)
              }}
            >
              {copied ? <CheckIcon data-icon="inline-start" /> : <CopyIcon data-icon="inline-start" />}
              {t.twoFactor.copy}
            </Button>
            <Button onClick={closeBackup}>{t.twoFactor.saved}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </Card>
  )
}
