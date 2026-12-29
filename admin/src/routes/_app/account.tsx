import { zodResolver } from "@hookform/resolvers/zod"
import { useMutation, useQuery } from "@tanstack/react-query"
import { createFileRoute, useNavigate } from "@tanstack/react-router"
import { ShieldAlertIcon } from "lucide-react"
import { useMemo, useState } from "react"
import { useForm } from "react-hook-form"
import { toast } from "sonner"
import { z } from "zod"

import { CaptchaField, useCaptcha } from "@/components/captcha-field"
import { DevicesCard } from "@/components/devices-card"
import { LabelInfo } from "@/components/info-hint"
import { PageHeader } from "@/components/page"
import { TwoFactorCard, twoFactorQuery } from "@/components/two-factor-card"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldError, FieldGroup, FieldSeparator } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Spinner } from "@/components/ui/spinner"
import { useT, type Dict } from "@/i18n"
import { api, errorCode, errorMessage, type Person } from "@/lib/api"
import { auth } from "@/lib/auth"

export const Route = createFileRoute("/_app/account")({ component: AccountPage })

/** Backend'dagi validate_login / validate_password bilan bir xil qoidalar */
/** forceLogin — faqat default owner: u yangi login tanlashi shart; boshqalar faqat parolni almashtiradi */
function makeSchema(forced: boolean, forceLogin: boolean, v: Dict["account"]["v"]) {
  const loginRule = z
    .string()
    .trim()
    .toLowerCase()
    .regex(/^[a-z0-9_.@-]{3,64}$/, v.loginFormat)
    .refine((x) => !/^\d+$/.test(x), v.loginDigits)
  const passwordRule = z
    .string()
    .min(8, v.pwMin)
    .refine((x) => /\d/.test(x) && /\p{L}/u.test(x), v.pwMix)
  return z
    .object({
      full_name: z.string().trim().min(2, v.name),
      login: forceLogin ? loginRule.refine((x) => x !== "owner", v.loginDefault) : loginRule.or(z.literal("")),
      phone: z.string().trim(),
      current_password: z.string().min(1, v.currentRequired),
      new_password: forced ? passwordRule : passwordRule.or(z.literal("")),
      confirm: z.string(),
    })
    .refine((x) => x.new_password === x.confirm, { path: ["confirm"], message: v.pwMismatch })
    .refine((x) => !x.new_password || !x.login || !x.new_password.toLowerCase().includes(x.login), {
      path: ["new_password"],
      message: v.pwContainsLogin,
    })
}
type FormValues = z.infer<ReturnType<typeof makeSchema>>

function AccountPage() {
  const t = useT()
  const navigate = useNavigate()
  const user = auth.getUser()
  const forced = !!user?.must_change_password
  const forceLogin = forced && user?.role === "owner"
  const captcha = useCaptcha()
  const twoFactor = useQuery({ ...twoFactorQuery, enabled: !forced })
  // Email ulanmagan xodimga qolgan bo'limlar yopiq
  const mustBindEmail = !!twoFactor.data?.required && !twoFactor.data.enabled
  const [captchaError, setCaptchaError] = useState<string>()
  const schema = useMemo(() => makeSchema(forced, forceLogin, t.account.v), [forced, forceLogin, t])

  const form = useForm<FormValues>({
    resolver: zodResolver(schema),
    defaultValues: {
      full_name: user?.full_name ?? "",
      login: forceLogin ? "" : (user?.username ?? ""),
      phone: user?.phone ?? "+998",
      current_password: "",
      new_password: "",
      confirm: "",
    },
  })
  const { errors } = form.formState

  const save = useMutation({
    mutationFn: (v: FormValues) =>
      api
        .post<{ token: string; user: Person }>("/auth/credentials", {
          ...captcha.payload,
          current_password: v.current_password,
          new_login: v.login || null,
          new_password: v.new_password || null,
          full_name: v.full_name,
          phone: v.phone.replace(/\D/g, "").length >= 9 ? v.phone : null,
        })
        .then((r) => r.data),
    onMutate: () => setCaptchaError(undefined),
    onSuccess: (r) => {
      auth.login(r.token, r.user)
      toast.success(forced ? t.account.successForced : t.account.success, {
        description: r.user.username ? t.account.successDesc(r.user.username) : undefined,
      })
      void captcha.refresh()
      if (forced) navigate({ to: "/" })
      else form.reset({ ...form.getValues(), current_password: "", new_password: "", confirm: "" })
    },
    onError: (e) => {
      if (errorCode(e) === "captcha") setCaptchaError(errorMessage(e))
      else toast.error(errorMessage(e))
      void captcha.refresh()
    },
  })

  if (mustBindEmail) {
    return (
      <div className="flex flex-col gap-6">
        <PageHeader title={t.twoFactor.requiredTitle} description={t.twoFactor.requiredBody} />
        <TwoFactorCard />
      </div>
    )
  }

  return (
    <div className="flex flex-col gap-6">
      <form onSubmit={form.handleSubmit((v) => save.mutate(v))} className="flex max-w-2xl flex-col gap-6">
        <PageHeader
          title={forced ? t.account.titleForced : t.account.title}
          description={forced ? t.account.descForced : t.account.desc}
        />

        {forced && (
          <Alert variant="destructive">
            <ShieldAlertIcon />
            <AlertTitle>{forceLogin ? t.account.forcedAlertTitle : t.account.tempAlertTitle}</AlertTitle>
            <AlertDescription>{forceLogin ? t.account.forcedAlertBody : t.account.tempAlertBody}</AlertDescription>
          </Alert>
        )}

        <Card>
          <CardHeader>
            <CardTitle>{t.account.personal}</CardTitle>
            <CardDescription>{t.account.personalDesc}</CardDescription>
          </CardHeader>
          <CardContent>
            <FieldGroup>
              <Field data-invalid={!!errors.full_name}>
                <LabelInfo htmlFor="full_name" help={t.help.accountFullName}>
                  {t.account.fullName}
                </LabelInfo>
                <Input id="full_name" aria-invalid={!!errors.full_name} {...form.register("full_name")} />
                <FieldError>{errors.full_name?.message}</FieldError>
              </Field>
              <div className="grid gap-6 md:grid-cols-2">
                <Field data-invalid={!!errors.login}>
                  <LabelInfo htmlFor="login" help={t.help.accountLogin}>
                    {forceLogin ? t.account.newLogin : t.account.login}
                  </LabelInfo>
                  <InputGroup>
                    <InputGroupAddon>@</InputGroupAddon>
                    <InputGroupInput
                      id="login"
                      autoComplete="username"
                      autoCapitalize="none"
                      placeholder="obiljon"
                      aria-invalid={!!errors.login}
                      {...form.register("login")}
                    />
                  </InputGroup>
                  <FieldError>{errors.login?.message}</FieldError>
                </Field>
                <Field>
                  <LabelInfo htmlFor="phone" help={t.help.accountPhone}>
                    {t.account.phone}
                  </LabelInfo>
                  <Input id="phone" type="tel" {...form.register("phone")} />
                </Field>
              </div>
            </FieldGroup>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>{t.account.passwordCard}</CardTitle>
            <CardDescription>{forced ? t.account.passwordCardForced : t.account.passwordCardDesc}</CardDescription>
          </CardHeader>
          <CardContent>
            <FieldGroup>
              <Field data-invalid={!!errors.current_password}>
                <LabelInfo htmlFor="current_password" help={t.help.currentPassword}>
                  {t.account.currentPassword}
                </LabelInfo>
                <Input
                  id="current_password"
                  type="password"
                  autoComplete="current-password"
                  aria-invalid={!!errors.current_password}
                  {...form.register("current_password")}
                />
                <FieldDescription>{t.account.currentPasswordDesc}</FieldDescription>
                <FieldError>{errors.current_password?.message}</FieldError>
              </Field>
              <FieldSeparator />
              <div className="grid gap-6 md:grid-cols-2">
                <Field data-invalid={!!errors.new_password}>
                  <LabelInfo htmlFor="new_password" help={t.help.newPassword}>
                    {t.account.newPassword}
                  </LabelInfo>
                  <Input
                    id="new_password"
                    type="password"
                    autoComplete="new-password"
                    aria-invalid={!!errors.new_password}
                    {...form.register("new_password")}
                  />
                  <FieldDescription>{t.account.newPasswordDesc}</FieldDescription>
                  <FieldError>{errors.new_password?.message}</FieldError>
                </Field>
                <Field data-invalid={!!errors.confirm}>
                  <LabelInfo htmlFor="confirm" help={t.help.newPassword}>
                    {t.account.confirm}
                  </LabelInfo>
                  <Input
                    id="confirm"
                    type="password"
                    autoComplete="new-password"
                    aria-invalid={!!errors.confirm}
                    {...form.register("confirm")}
                  />
                  <FieldError>{errors.confirm?.message}</FieldError>
                </Field>
              </div>
              <FieldSeparator />
              <CaptchaField captcha={captcha} error={captchaError} />
            </FieldGroup>
          </CardContent>
          <CardFooter className="justify-end gap-2 border-t">
            {forced && (
              <Button
                type="button"
                variant="ghost"
                onClick={() => {
                  // Avval serverda sessiyani yopamiz (token o'chirilishidan oldin)
                  void api
                    .post("/auth/logout")
                    .catch(() => {})
                    .finally(() => {
                      auth.logout()
                      navigate({ to: "/login" })
                    })
                }}
              >
                {t.common.logout}
              </Button>
            )}
            <Button type="submit" disabled={save.isPending || !captcha.challenge}>
              {save.isPending && <Spinner data-icon="inline-start" />}
              {forced ? t.account.submitForced : t.common.save}
            </Button>
          </CardFooter>
        </Card>
      </form>
      {!forced && <TwoFactorCard />}
      {!forced && <DevicesCard />}
    </div>
  )
}
