import { zodResolver } from "@hookform/resolvers/zod"
import { useMutation } from "@tanstack/react-query"
import { createFileRoute, useNavigate } from "@tanstack/react-router"
import { RefreshCwIcon } from "lucide-react"
import { useMemo, useState } from "react"
import { useForm } from "react-hook-form"
import { toast } from "sonner"
import { z } from "zod"

import { LabelInfo } from "@/components/info-hint"
import { CredentialsDialog } from "@/components/credentials-dialog"
import { PageHeader } from "@/components/page"
import { ParentsFields, emptyParent, makeParentSchema } from "@/components/parents-fields"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldError, FieldGroup } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from "@/components/ui/input-group"
import { generatePassword } from "@/components/staff-sheet"
import { Spinner } from "@/components/ui/spinner"
import { useI18n } from "@/i18n"
import { api, errorMessage, type StudentDetail } from "@/lib/api"

export const Route = createFileRoute("/_app/students/new")({ component: NewStudent })

function NewStudent() {
  const { t, lang } = useI18n()
  const navigate = useNavigate()
  const schema = useMemo(
    () =>
      z.object({
        full_name: z.string().trim().min(2, t.students.v.name),
        phone: z.string().trim(),
        birth_date: z.string(),
        username: z.string().trim().toLowerCase(),
        password: z.string(),
        parents: z.array(makeParentSchema(t.parents.v)),
      }),
    [t],
  )
  type FormValues = z.infer<typeof schema>

  const form = useForm<FormValues>({
    resolver: zodResolver(schema),
    defaultValues: { full_name: "", phone: "+998", birth_date: "", username: "", password: "", parents: [emptyParent(lang)] },
  })
  const { errors } = form.formState
  const [created, setCreated] = useState<{ id: string; login: string; password: string } | null>(null)

  const create = useMutation({
    mutationFn: (v: FormValues) =>
      api
        .post<StudentDetail>("/students", {
          full_name: v.full_name,
          phone: v.phone.replace(/\D/g, "").length >= 9 ? v.phone : null,
          birth_date: v.birth_date || null,
          username: v.username || null,
          password: v.password || null,
          parents: v.parents.map((p) => ({ ...p, telegram_username: p.telegram_username || null })),
        })
        .then((r) => r.data),
    onSuccess: (s, v) => {
      toast.success(t.students.created(s.full_name))
      // Kirish ma'lumoti berilgan bo'lsa — nusxalash oynasi, yopilgach o'quvchi sahifasiga o'tadi
      if (v.password) setCreated({ id: s.id, login: v.username || s.phone || "", password: v.password })
      else navigate({ to: "/students/$id", params: { id: s.id } })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <form
      onSubmit={form.handleSubmit((v) => {
        const phoneOk = v.phone.replace(/\D/g, "").length >= 9
        if (v.username && !v.password) return form.setError("password", { message: t.access.v.passwordNeeded })
        if (v.password && !v.username && !phoneOk) return form.setError("username", { message: t.access.v.loginOrPhone })
        create.mutate(v)
      })}
      className="flex max-w-3xl flex-col gap-6"
    >
      <PageHeader title={t.students.newTitle} description={t.students.newDesc} />

      <Card>
        <CardHeader>
          <CardTitle>{t.students.card}</CardTitle>
          <CardDescription>{t.students.cardDesc}</CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <Field data-invalid={!!errors.full_name}>
              <LabelInfo htmlFor="full_name" help={t.help.studentFullName}>
                {t.students.fullName}
              </LabelInfo>
              <Input
                id="full_name"
                placeholder="Karimov Aziz"
                aria-invalid={!!errors.full_name}
                {...form.register("full_name")}
              />
              <FieldError>{errors.full_name?.message}</FieldError>
            </Field>
            <div className="grid gap-6 md:grid-cols-2">
              <Field>
                <LabelInfo htmlFor="phone" help={t.help.studentPhone}>
                  {t.students.phone} ({t.common.optional})
                </LabelInfo>
                <Input id="phone" type="tel" {...form.register("phone")} />
              </Field>
              <Field>
                <LabelInfo htmlFor="birth_date" help={t.help.studentBirthDate}>
                  {t.students.birthDate}
                </LabelInfo>
                <Input id="birth_date" type="date" {...form.register("birth_date")} />
              </Field>
            </div>
          </FieldGroup>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t.access.title}</CardTitle>
          <CardDescription>{t.access.newDesc}</CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <div className="grid gap-6 md:grid-cols-2">
              <Field data-invalid={!!errors.username}>
                <LabelInfo htmlFor="username" help={t.help.accessLogin}>
                  {t.access.login} ({t.common.optional})
                </LabelInfo>
                <Input id="username" autoComplete="off" placeholder="aziz.karimov" aria-invalid={!!errors.username} {...form.register("username")} />
                <FieldError>{errors.username?.message}</FieldError>
              </Field>
              <Field data-invalid={!!errors.password}>
                <LabelInfo htmlFor="password" help={t.help.accessPassword}>
                  {t.access.password} ({t.common.optional})
                </LabelInfo>
                <InputGroup>
                  <InputGroupInput id="password" autoComplete="off" className="font-mono" aria-invalid={!!errors.password} {...form.register("password")} />
                  <InputGroupAddon align="inline-end">
                    <InputGroupButton size="xs" onClick={() => form.setValue("password", generatePassword(), { shouldValidate: true })}>
                      <RefreshCwIcon data-icon="inline-start" />
                      {t.staff.generate}
                    </InputGroupButton>
                  </InputGroupAddon>
                </InputGroup>
                <FieldError>{errors.password?.message}</FieldError>
              </Field>
            </div>
          </FieldGroup>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t.students.parentControl}</CardTitle>
          <CardDescription>{t.students.parentsCardDesc}</CardDescription>
        </CardHeader>
        <CardContent>
          <ParentsFields control={form.control as never} register={form.register as never} errors={errors.parents as never} />
        </CardContent>
        <CardFooter className="justify-end gap-2 border-t">
          <Button type="button" variant="outline" onClick={() => navigate({ to: "/students" })}>
            {t.common.cancel}
          </Button>
          <Button type="submit" disabled={create.isPending}>
            {create.isPending && <Spinner data-icon="inline-start" />}
            {t.common.save}
          </Button>
        </CardFooter>
      </Card>
      <CredentialsDialog
        creds={created}
        onClose={() => {
          const id = created?.id
          setCreated(null)
          if (id) navigate({ to: "/students/$id", params: { id } })
        }}
      />
    </form>
  )
}
