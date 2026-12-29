import { useEffect, useState, type FormEvent } from "react"
import { toast } from "sonner"

import { LabelInfo } from "@/components/info-hint"
import { Button } from "@/components/ui/button"
import { Field, FieldDescription, FieldGroup } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage, type Person, type TwoFactorChallenge } from "@/lib/api"
import { auth } from "@/lib/auth"

/** Kirishning ikkinchi bosqichi: emailga kelgan kod yoki zaxira kod */
export function TwoFactorLogin({
  challenge,
  onDone,
  onBack,
}: {
  challenge: TwoFactorChallenge
  onDone: (token: string, user: Person) => void
  onBack: () => void
}) {
  const t = useT()
  const [code, setCode] = useState("")
  const [loading, setLoading] = useState(false)
  const [wait, setWait] = useState(challenge.resend_in)

  useEffect(() => {
    if (wait <= 0) return
    const id = setTimeout(() => setWait((w) => w - 1), 1000)
    return () => clearTimeout(id)
  }, [wait])

  async function onSubmit(e: FormEvent) {
    e.preventDefault()
    setLoading(true)
    try {
      const { data } = await api.post<{ token: string; user: Person }>("/auth/2fa/login", {
        challenge: challenge.challenge,
        code,
        device_id: auth.deviceId(),
      })
      onDone(data.token, data.user)
    } catch (err) {
      toast.error(errorMessage(err))
      setCode("")
    } finally {
      setLoading(false)
    }
  }

  async function resend() {
    setWait(challenge.resend_in)
    try {
      await api.post("/auth/2fa/resend", { challenge: challenge.challenge })
      toast.success(t.twoFactor.sentAgain)
    } catch (err) {
      toast.error(errorMessage(err))
    }
  }

  return (
    <form onSubmit={onSubmit}>
      <FieldGroup>
        <Field>
          <LabelInfo htmlFor="code" help={t.help.twoFactorCode}>
            {t.twoFactor.code}
          </LabelInfo>
          <Input
            id="code"
            value={code}
            onChange={(e) => setCode(e.target.value)}
            autoComplete="one-time-code"
            autoCapitalize="none"
            autoFocus
            required
          />
          <FieldDescription>{challenge.sent ? t.twoFactor.sentTo(challenge.email) : t.twoFactor.notSent}</FieldDescription>
        </Field>
        <Button type="submit" disabled={loading || !code.trim()}>
          {loading && <Spinner data-icon="inline-start" />}
          {t.twoFactor.confirmLogin}
        </Button>
        <Button type="button" variant="outline" onClick={resend} disabled={wait > 0}>
          {wait > 0 ? t.twoFactor.resendIn(wait) : t.twoFactor.resend}
        </Button>
        <Button type="button" variant="ghost" onClick={onBack}>
          {t.twoFactor.back}
        </Button>
      </FieldGroup>
    </form>
  )
}
