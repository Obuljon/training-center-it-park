import { zodResolver } from "@hookform/resolvers/zod"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { CheckIcon, CopyIcon, RefreshCwIcon } from "lucide-react"
import { useEffect, useMemo, useState } from "react"
import { Controller, useForm, useWatch } from "react-hook-form"
import { toast } from "sonner"
import { z } from "zod"

import { ImageUpload } from "@/components/image-upload"
import { InfoHint, LabelInfo } from "@/components/info-hint"
import { Button } from "@/components/ui/button"
import { Field, FieldContent, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from "@/components/ui/input-group"
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from "@/components/ui/sheet"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { LANGS, useI18n, useT, type Dict } from "@/i18n"
import { api, errorMessage, type Lang, type Person, type Role } from "@/lib/api"

/** Tasodifiy vaqtinchalik parol: 10 belgi, adashtiradigan belgilarsiz (0/O, 1/l/I), harf va raqam albatta bor */
export function generatePassword(): string {
  const letters = "abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ"
  const digits = "23456789"
  const all = letters + digits
  const rnd = new Uint32Array(10)
  crypto.getRandomValues(rnd)
  const chars = Array.from(rnd, (n) => all[n % all.length])
  chars[rnd[0] % 5] = letters[rnd[1] % letters.length]
  chars[5 + (rnd[2] % 5)] = digits[rnd[3] % digits.length]
  return chars.join("")
}

const phoneDigits = (p: string) => p.replace(/\D/g, "")
const phoneOk = (p: string) => {
  const d = phoneDigits(p)
  return d.length === 9 || (d.length === 12 && d.startsWith("998"))
}

/** Backend'dagi check_staff_fields, validate_login, validate_password bilan bir xil */
function makeSchema(mode: "create" | "edit", t: Dict) {
  const v = t.staff.v
  const av = t.account.v
  return z
    .object({
      role: z.enum(["admin", "manager", "teacher", "student", "owner"]),
      full_name: z.string().trim().min(2, v.name),
      phone: z.string().trim(),
      username: z.string().trim().toLowerCase(),
      password: z.string(),
      language: z.enum(["uz", "ru", "en"]),
      bio: z.string(),
      photo_url: z.string(),
      show_on_landing: z.boolean(),
    })
    .superRefine((x, ctx) => {
      const staff = x.role === "admin" || x.role === "manager" || x.role === "teacher"
      const needsLogin = x.role === "admin" || x.role === "manager"
      if (staff && !phoneOk(x.phone)) ctx.addIssue({ code: "custom", path: ["phone"], message: v.phone })
      if (!staff && phoneDigits(x.phone).length > 3 && !phoneOk(x.phone))
        ctx.addIssue({ code: "custom", path: ["phone"], message: v.phone })
      if (needsLogin && !x.username) ctx.addIssue({ code: "custom", path: ["username"], message: v.login })
      if (x.username) {
        if (!/^[a-z0-9_.@-]{3,64}$/.test(x.username))
          ctx.addIssue({ code: "custom", path: ["username"], message: av.loginFormat })
        else if (/^\d+$/.test(x.username))
          ctx.addIssue({ code: "custom", path: ["username"], message: av.loginDigits })
      }
      if (mode === "create") {
        if (!x.password) ctx.addIssue({ code: "custom", path: ["password"], message: v.password })
        else if (x.password.length < 8) ctx.addIssue({ code: "custom", path: ["password"], message: av.pwMin })
        else if (!/\d/.test(x.password) || !/\p{L}/u.test(x.password))
          ctx.addIssue({ code: "custom", path: ["password"], message: av.pwMix })
        else if (x.username && x.password.toLowerCase().includes(x.username))
          ctx.addIssue({ code: "custom", path: ["password"], message: av.pwContainsLogin })
      }
    })
}
type FormValues = z.infer<ReturnType<typeof makeSchema>>

/**
 * Xodim qo'shish / tahrirlash formasi (Sheet). Rol faqat yaratishda tanlanadi;
 * parol — faqat yaratishda (keyin — "Parolni tiklash" orqali).
 */
export function StaffSheet({
  open,
  onOpenChange,
  mode,
  roles = [],
  defaultRole = "teacher",
  person,
  onSaved,
}: {
  open: boolean
  onOpenChange: (v: boolean) => void
  mode: "create" | "edit"
  roles?: Role[]
  defaultRole?: Role
  person?: Person
  onSaved?: (p: Person) => void
}) {
  const t = useT()
  const { lang } = useI18n()
  const qc = useQueryClient()
  const schema = useMemo(() => makeSchema(mode, t), [mode, t])
  // Yaratilgandan keyin login + parol bir marta ko'rsatiladi (parol serverda saqlanmaydi, keyin ko'rib bo'lmaydi)
  const [creds, setCreds] = useState<{ login: string; password: string } | null>(null)

  const defaults = (): FormValues => ({
    role: person?.role ?? defaultRole,
    full_name: person?.full_name ?? "",
    phone: person?.phone ?? "+998 ",
    username: person?.username ?? "",
    password: mode === "create" ? generatePassword() : "",
    language: person?.language ?? lang,
    bio: person?.bio ?? "",
    photo_url: person?.photo_url ?? "",
    show_on_landing: person?.show_on_landing ?? false,
  })
  const form = useForm<FormValues>({ resolver: zodResolver(schema), mode: "onTouched", defaultValues: defaults() })
  const { errors } = form.formState
  const role = useWatch({ control: form.control, name: "role" })

  // Har ochilishda formani yangilash (boshqa xodim yoki yangi parol)
  useEffect(() => {
    if (open) form.reset(defaults())
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, person?.id])

  const save = useMutation({
    mutationFn: (v: FormValues) => {
      const common = {
        full_name: v.full_name,
        phone: phoneDigits(v.phone).length > 3 ? v.phone : null,
        username: v.username || null,
        language: v.language,
        bio: v.role === "teacher" ? v.bio || null : null,
        show_on_landing: v.role === "teacher" ? v.show_on_landing : false,
        // tahrirlashda bo'sh qator suratni olib tashlaydi (null — "o'zgartirma")
        photo_url: v.role === "teacher" && (v.photo_url || mode === "edit") ? v.photo_url : null,
      }
      return mode === "create"
        ? api.post<Person>("/persons", { ...common, role: v.role, password: v.password }).then((r) => r.data)
        : api.patch<Person>(`/persons/${person!.id}`, common).then((r) => r.data)
    },
    onSuccess: (p, v) => {
      if (mode === "create") {
        toast.success(t.staff.created(t.roles[p.role]))
        setCreds({ login: p.username ?? p.phone ?? v.username, password: v.password })
      } else toast.success(t.staff.updated)
      qc.invalidateQueries({ queryKey: ["persons"] })
      qc.invalidateQueries({ queryKey: ["person", p.id] })
      onOpenChange(false)
      onSaved?.(p)
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <>
      <CredentialsDialog creds={creds} onClose={() => setCreds(null)} />
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent className="w-full overflow-y-auto sm:max-w-lg">
        <form onSubmit={form.handleSubmit((v) => save.mutate(v))} className="flex h-full flex-col" noValidate>
          <SheetHeader>
            <SheetTitle>{mode === "create" ? t.staff.newTitle : t.staff.editTitle}</SheetTitle>
            <SheetDescription>{mode === "create" ? t.staff.newDesc : t.staff.editDesc}</SheetDescription>
          </SheetHeader>
          <FieldGroup className="px-4">
            {mode === "create" && roles.length > 1 && (
              <Field>
                <LabelInfo help={t.help.staffRole}>{t.staff.role}</LabelInfo>
                <Controller
                  control={form.control}
                  name="role"
                  render={({ field }) => (
                    <ToggleGroup
                      type="single"
                      variant="outline"
                      value={field.value}
                      onValueChange={(v) => v && field.onChange(v)}
                    >
                      {roles.map((r) => (
                        <ToggleGroupItem key={r} value={r}>
                          {t.roles[r]}
                        </ToggleGroupItem>
                      ))}
                    </ToggleGroup>
                  )}
                />
              </Field>
            )}
            <Field data-invalid={!!errors.full_name}>
              <FieldLabel htmlFor="s-name">{t.staff.fullName}</FieldLabel>
              <Input id="s-name" autoComplete="off" aria-invalid={!!errors.full_name} {...form.register("full_name")} />
              <FieldError>{errors.full_name?.message}</FieldError>
            </Field>
            <div className="grid gap-6 sm:grid-cols-2">
              <Field data-invalid={!!errors.phone}>
                <LabelInfo htmlFor="s-phone" help={t.help.staffPhone}>
                  {t.staff.phone}
                </LabelInfo>
                <Input id="s-phone" type="tel" inputMode="tel" aria-invalid={!!errors.phone} {...form.register("phone")} />
                <FieldError>{errors.phone?.message}</FieldError>
              </Field>
              <Field data-invalid={!!errors.username}>
                <LabelInfo htmlFor="s-login" help={t.help.staffLogin}>
                  {t.staff.login}
                  {role === "teacher" && <span className="font-normal text-muted-foreground"> ({t.common.optional})</span>}
                </LabelInfo>
                <Input
                  id="s-login"
                  autoComplete="off"
                  autoCapitalize="none"
                  spellCheck={false}
                  aria-invalid={!!errors.username}
                  {...form.register("username")}
                />
                <FieldError>{errors.username?.message}</FieldError>
              </Field>
            </div>
            {mode === "create" && (
              <Field data-invalid={!!errors.password}>
                <LabelInfo htmlFor="s-pass" help={t.help.staffTempPassword}>
                  {t.staff.tempPassword}
                </LabelInfo>
                <InputGroup>
                  <InputGroupInput
                    id="s-pass"
                    autoComplete="new-password"
                    spellCheck={false}
                    className="font-mono"
                    aria-invalid={!!errors.password}
                    {...form.register("password")}
                  />
                  <InputGroupAddon align="inline-end">
                    <InputGroupButton
                      size="xs"
                      onClick={() => form.setValue("password", generatePassword(), { shouldValidate: true })}
                    >
                      <RefreshCwIcon data-icon="inline-start" />
                      {t.staff.generate}
                    </InputGroupButton>
                  </InputGroupAddon>
                </InputGroup>
                <FieldError>{errors.password?.message}</FieldError>
              </Field>
            )}
            <Field>
              <LabelInfo help={t.help.staffLanguage}>{t.staff.language}</LabelInfo>
              <Controller
                control={form.control}
                name="language"
                render={({ field }) => (
                  <ToggleGroup
                    type="single"
                    variant="outline"
                    value={field.value}
                    onValueChange={(v) => v && field.onChange(v as Lang)}
                  >
                    {LANGS.map((l) => (
                      <ToggleGroupItem key={l} value={l}>
                        {t.lang[l]}
                      </ToggleGroupItem>
                    ))}
                  </ToggleGroup>
                )}
              />
            </Field>
            {role === "teacher" && (
              <Controller
                control={form.control}
                name="photo_url"
                render={({ field }) => (
                  <ImageUpload
                    id="s-photo"
                    purpose="teacher"
                    label={t.staff.photo}
                    help={t.help.staffPhoto}
                    hint={t.staff.photoDesc}
                    value={field.value}
                    onChange={field.onChange}
                  />
                )}
              />
            )}
            {role === "teacher" && (
              <>
                <Field>
                  <LabelInfo htmlFor="s-bio" help={t.help.staffBio}>
                    {t.staff.bio}
                  </LabelInfo>
                  <Textarea id="s-bio" rows={3} {...form.register("bio")} />
                </Field>
                <Controller
                  control={form.control}
                  name="show_on_landing"
                  render={({ field }) => (
                    <Field orientation="horizontal">
                      <FieldContent>
                        <div className="flex items-center gap-1">
                          <FieldLabel htmlFor="s-land">{t.staff.showOnLanding}</FieldLabel>
                          <InfoHint help={t.help.staffLanding} />
                        </div>
                        <FieldDescription>{t.staff.showOnLandingDesc}</FieldDescription>
                      </FieldContent>
                      <Switch id="s-land" checked={field.value} onCheckedChange={field.onChange} />
                    </Field>
                  )}
                />
              </>
            )}
          </FieldGroup>
          <SheetFooter className="mt-auto">
            <Button type="submit" disabled={save.isPending}>
              {save.isPending && <Spinner data-icon="inline-start" />}
              {mode === "create" ? t.common.add : t.common.save}
            </Button>
          </SheetFooter>
        </form>
      </SheetContent>
    </Sheet>
    </>
  )
}

function CredentialsDialog({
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
    await navigator.clipboard.writeText(`${t.staff.credsLogin}: ${creds.login}\n${t.staff.tempPassword}: ${creds.password}`)
    setCopied(true)
    toast.success(t.staffDetail.copied)
    setTimeout(() => setCopied(false), 2000)
  }
  return (
    <Dialog open={!!creds} onOpenChange={(v) => !v && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t.staff.credsTitle}</DialogTitle>
          <DialogDescription>{t.staff.credsOnce}</DialogDescription>
        </DialogHeader>
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor="c-login">{t.staff.credsLogin}</FieldLabel>
            <Input id="c-login" readOnly value={creds?.login ?? ""} className="font-mono" onFocus={(e) => e.target.select()} />
          </Field>
          <Field>
            <FieldLabel htmlFor="c-pass">{t.staff.tempPassword}</FieldLabel>
            <Input id="c-pass" readOnly value={creds?.password ?? ""} className="font-mono" onFocus={(e) => e.target.select()} />
          </Field>
        </FieldGroup>
        <DialogFooter>
          <Button variant="outline" onClick={copy}>
            {copied ? <CheckIcon data-icon="inline-start" /> : <CopyIcon data-icon="inline-start" />}
            {t.staff.credsCopyAll}
          </Button>
          <Button onClick={onClose}>{t.common.close}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
