import { createFileRoute, redirect, useNavigate } from "@tanstack/react-router"
import { GraduationCapIcon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { PasswordInput } from "@/components/password-input"
import { AppearanceMenu } from "@/components/appearance-menu"
import { CaptchaField, useCaptcha } from "@/components/captcha-field"
import { LabelInfo } from "@/components/info-hint"
import { TwoFactorLogin } from "@/components/two-factor-login"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldGroup } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { useI18n, type Lang } from "@/i18n"
import { api, errorCode, errorMessage, type Person, type TwoFactorChallenge } from "@/lib/api"
import { auth } from "@/lib/auth"

export const Route = createFileRoute("/login")({
  beforeLoad: () => {
    if (auth.getToken()) throw redirect({ to: "/" })
  },
  component: LoginPage,
})

function LoginPage() {
  const { t, lang, setLang } = useI18n()
  const navigate = useNavigate()
  const captcha = useCaptcha()
  const [login, setLogin] = useState("")
  const [password, setPassword] = useState("")
  const [captchaError, setCaptchaError] = useState<string>()
  const [loading, setLoading] = useState(false)
  const [challenge, setChallenge] = useState<TwoFactorChallenge>()

  function signIn(token: string, user: Person) {
    auth.login(token, user)
    // Til: shu brauzerda tanlangan bo'lsa — profilga saqlaymiz; yangi qurilma bo'lsa — profildan tiklaymiz
    if (localStorage.getItem("tc_lang")) {
      if (lang !== user.language) api.post("/auth/language", { language: lang }).catch(() => {})
    } else if (user.language) {
      setLang(user.language as Lang)
    }
    navigate({ to: user.must_change_password ? "/account" : "/" })
  }

  async function onSubmit(e: FormEvent) {
    e.preventDefault()
    setLoading(true)
    setCaptchaError(undefined)
    try {
      const { data } = await api.post<{ token: string; user: Person } | { two_factor: TwoFactorChallenge }>("/auth/login", {
        login,
        password,
        device_id: auth.deviceId(),
        ...captcha.payload,
      })
      if ("two_factor" in data) {
        setChallenge(data.two_factor)
        setPassword("")
        void captcha.refresh()
      } else signIn(data.token, data.user)
    } catch (err) {
      if (errorCode(err) === "captcha") setCaptchaError(errorMessage(err))
      else toast.error(errorMessage(err))
      // Captcha bir martalik — har qanday muvaffaqiyatsiz urinishdan keyin yangisi
      void captcha.refresh()
    } finally {
      setLoading(false)
    }
  }

  return (
    <div className="relative flex min-h-svh items-center justify-center bg-muted p-6">
      <div className="absolute top-4 right-4">
        <AppearanceMenu />
      </div>
      <Card className="w-full max-w-sm">
        <CardHeader className="items-center text-center">
          <div className="mx-auto mb-2 flex size-12 items-center justify-center rounded-xl bg-primary text-primary-foreground">
            <GraduationCapIcon className="size-6" />
          </div>
          <CardTitle className="text-xl">{t.login.title}</CardTitle>
          <CardDescription>{challenge ? t.twoFactor.loginSubtitle : t.login.subtitle}</CardDescription>
        </CardHeader>
        <CardContent>
          {challenge ? (
            <TwoFactorLogin challenge={challenge} onDone={signIn} onBack={() => setChallenge(undefined)} />
          ) : (
          <form onSubmit={onSubmit}>
            <FieldGroup>
              <Field>
                <LabelInfo htmlFor="login" help={t.help.loginField}>
                  {t.login.login}
                </LabelInfo>
                <Input
                  id="login"
                  value={login}
                  onChange={(e) => setLogin(e.target.value)}
                  placeholder={t.login.loginPlaceholder}
                  autoComplete="username"
                  autoCapitalize="none"
                  required
                />
              </Field>
              <Field>
                <LabelInfo htmlFor="password" help={t.help.passwordField}>
                  {t.login.password}
                </LabelInfo>
                <PasswordInput
                  id="password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  autoComplete="current-password"
                  required
                />
              </Field>
              <CaptchaField captcha={captcha} error={captchaError} />
              <Button type="submit" disabled={loading || !captcha.challenge}>
                {loading && <Spinner data-icon="inline-start" />}
                {t.login.submit}
              </Button>
            </FieldGroup>
          </form>
          )}
        </CardContent>
      </Card>
    </div>
  )
}
