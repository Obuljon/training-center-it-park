import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { LogOutIcon, SendIcon } from "lucide-react"
import { useEffect, useRef, useState, type FormEvent } from "react"
import { toast } from "sonner"

import { PasswordInput } from "@/components/password-input"
import { InfoHint, LabelInfo } from "@/components/info-hint"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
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
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage, type TelegramStatus } from "@/lib/api"

/** Sozlamalar: markaz Telegram akkauntini ulash (telefon → kod → 2FA parol), ko'rish va uzish (owner/admin) */
export function TelegramAccount() {
  const t = useT()
  const qc = useQueryClient()
  const { data } = useQuery({
    queryKey: ["tg-account"],
    queryFn: () => api.get<TelegramStatus>("/telegram/account").then((r) => r.data),
    // So'rov bajarilayotganda tez, aks holda sekin yangilanadi
    refetchInterval: (q) => (q.state.data?.pending ? 1000 : 4000),
  })
  const [phone, setPhone] = useState("+998")
  const [code, setCode] = useState("")
  const [password, setPassword] = useState("")
  const wasReady = useRef<boolean | null>(null)

  useEffect(() => {
    if (!data) return
    const ready = data.state === "ready"
    if (wasReady.current === false && ready) toast.success(t.tg.connectedToast)
    wasReady.current = ready
    // Bosqich o'tgach kiritilgan kod/parol maydonda qolib ketmasin
    if (data.state !== "wait_code") setCode("")
    if (data.state !== "wait_password") setPassword("")
  }, [data, t])

  const send = useMutation({
    mutationFn: (v: { path: string; body?: object }) => api.post<TelegramStatus>(`/telegram/${v.path}`, v.body).then((r) => r.data),
    onSuccess: (r) => qc.setQueryData(["tg-account"], r),
    onError: (e) => toast.error(errorMessage(e)),
  })
  const busy = send.isPending || !!data?.pending
  const submit = (path: string, body?: object) => (e: FormEvent) => {
    e.preventDefault()
    send.mutate({ path, body })
  }

  const err = data?.error
  const errText = !err ? null : err === "flood" ? t.tg.errors.flood(data?.retry_after_secs ?? 60) : t.tg.errors[err]
  const connectedNow = data?.state === "ready"

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-1">
          {t.tg.title}
          <InfoHint help={t.help.tgAccount} />
        </CardTitle>
        <CardDescription>{t.tg.desc}</CardDescription>
        {data?.online && (
          <CardAction>
            <Badge variant={connectedNow ? "default" : "secondary"}>{connectedNow ? t.tg.connected : t.tg.notConnected}</Badge>
          </CardAction>
        )}
      </CardHeader>
      <CardContent>
        {data && !data.online && (
          <Alert>
            <AlertTitle>{t.tg.offlineTitle}</AlertTitle>
            <AlertDescription>{t.tg.offlineBody}</AlertDescription>
          </Alert>
        )}
        {data?.online && (
          <FieldGroup>
            {errText && (
              <Alert variant="destructive">
                <AlertDescription>{errText}</AlertDescription>
              </Alert>
            )}

            {data.state === "ready" && data.account && (
              <>
                <Field>
                  <FieldLabel>{t.tg.account}</FieldLabel>
                  <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
                    <dt className="text-muted-foreground">{t.tg.name}</dt>
                    <dd>{data.account.name}</dd>
                    {data.account.username && (
                      <>
                        <dt className="text-muted-foreground">{t.tg.username}</dt>
                        <dd>@{data.account.username}</dd>
                      </>
                    )}
                    <dt className="text-muted-foreground">{t.tg.number}</dt>
                    <dd>{data.account.phone}</dd>
                  </dl>
                </Field>
                <DisconnectButton busy={busy} onConfirm={() => send.mutate({ path: "logout" }, { onSuccess: () => toast.success(t.tg.disconnectedToast) })} />
              </>
            )}

            {data.state === "wait_phone" && (
              <form onSubmit={submit("phone", { phone })}>
                <FieldGroup>
                  <Field>
                    <LabelInfo htmlFor="tg-phone" help={t.help.tgPhone}>
                      {t.tg.phone}
                    </LabelInfo>
                    <Input
                      id="tg-phone"
                      type="tel"
                      inputMode="tel"
                      autoComplete="off"
                      placeholder={t.tg.phonePlaceholder}
                      value={phone}
                      onChange={(e) => setPhone(e.target.value)}
                    />
                  </Field>
                  <div>
                    <Button type="submit" disabled={busy || phone.replace(/\D/g, "").length < 9}>
                      {busy ? <Spinner /> : <SendIcon data-icon="inline-start" />}
                      {t.tg.sendCode}
                    </Button>
                  </div>
                </FieldGroup>
              </form>
            )}

            {data.state === "wait_code" && (
              <form onSubmit={submit("code", { code })}>
                <FieldGroup>
                  <Field>
                    <LabelInfo htmlFor="tg-code" help={t.help.tgCode}>
                      {t.tg.code}
                    </LabelInfo>
                    <Input
                      id="tg-code"
                      inputMode="numeric"
                      autoComplete="one-time-code"
                      maxLength={8}
                      value={code}
                      onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))}
                    />
                    <FieldDescription>{t.tg.codeSent}</FieldDescription>
                  </Field>
                  <div className="flex gap-2">
                    <Button type="submit" disabled={busy || code.length < 4}>
                      {busy && <Spinner />}
                      {t.tg.confirm}
                    </Button>
                    <Button type="button" variant="outline" disabled={busy} onClick={() => send.mutate({ path: "logout" })}>
                      {t.tg.cancel}
                    </Button>
                  </div>
                </FieldGroup>
              </form>
            )}

            {data.state === "wait_password" && (
              <form onSubmit={submit("password", { password })}>
                <FieldGroup>
                  <Field>
                    <LabelInfo htmlFor="tg-password" help={t.help.tgPassword}>
                      {t.tg.password}
                    </LabelInfo>
                    <PasswordInput
                      id="tg-password"
                      autoComplete="off"
                      value={password}
                      onChange={(e) => setPassword(e.target.value)}
                    />
                    <FieldDescription>
                      {t.tg.passwordAsk} {data.password_hint && t.tg.hint(data.password_hint)}
                    </FieldDescription>
                  </Field>
                  <div className="flex gap-2">
                    <Button type="submit" disabled={busy || !password}>
                      {busy && <Spinner />}
                      {t.tg.confirm}
                    </Button>
                    <Button type="button" variant="outline" disabled={busy} onClick={() => send.mutate({ path: "logout" })}>
                      {t.tg.cancel}
                    </Button>
                  </div>
                </FieldGroup>
              </form>
            )}

            {data.state === "error" && (
              <div>
                <Button type="button" variant="outline" disabled={busy} onClick={() => send.mutate({ path: "logout" })}>
                  {t.tg.cancel}
                </Button>
              </div>
            )}

            {data.state === "disconnected" && <Spinner />}
          </FieldGroup>
        )}
      </CardContent>
    </Card>
  )
}

function DisconnectButton({ busy, onConfirm }: { busy: boolean; onConfirm: () => void }) {
  const t = useT()
  return (
    <AlertDialog>
      <AlertDialogTrigger asChild>
        <Button type="button" variant="outline" disabled={busy} className="self-start">
          <LogOutIcon data-icon="inline-start" />
          {t.tg.disconnect}
        </Button>
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t.tg.disconnectTitle}</AlertDialogTitle>
          <AlertDialogDescription>{t.tg.disconnectBody}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
          <AlertDialogAction onClick={onConfirm}>{t.tg.disconnectConfirm}</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
