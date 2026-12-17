import { BellRingIcon, MessageSquareTextIcon, MicIcon, PlusIcon, Trash2Icon } from "lucide-react"
import { Controller, useFieldArray, type Control, type FieldErrors, type UseFormRegister } from "react-hook-form"
import { z } from "zod"

import { InfoHint, LabelInfo } from "@/components/info-hint"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSeparator,
  FieldSet,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { LANGS, useI18n, type Dict } from "@/i18n"
import type { Lang, ParentInput, Relation } from "@/lib/api"

export function makeParentSchema(v: Dict["parents"]["v"]) {
  return z.object({
    full_name: z.string().trim().min(2, v.name),
    relation: z.enum(["mother", "father", "guardian", "parent"]),
    phone: z
      .string()
      .trim()
      .refine((x) => x.replace(/\D/g, "").length >= 9, v.phone),
    telegram_username: z
      .string()
      .trim()
      .refine((x) => x === "" || /^@?[A-Za-z0-9_]{5,32}$/.test(x.replace(/^https?:\/\/t\.me\//, "")), v.username),
    notify_text: z.boolean(),
    notify_voice: z.boolean(),
    language: z.enum(["uz", "ru", "en"]),
  })
}

export const emptyParent = (language: Lang = "uz"): ParentInput => ({
  full_name: "",
  relation: "mother",
  phone: "+998",
  telegram_username: "",
  notify_text: true,
  notify_voice: true,
  language,
})

type FormWithParents = { parents: ParentInput[] }

/**
 * "Ota-ona nazorati" bo'limi. O'quvchi darsga kelmasa, shu kontaktlarning Telegram akkauntiga
 * ota-onaning o'z tilida matn va/yoki ovozli xabar yuboriladi (backend notifier, TDLib orqali).
 */
export function ParentsFields({
  control,
  register,
  errors,
}: {
  control: Control<FormWithParents>
  register: UseFormRegister<FormWithParents>
  errors?: FieldErrors<FormWithParents>["parents"]
}) {
  const { t, lang } = useI18n()
  const { fields, append, remove } = useFieldArray({ control, name: "parents" })

  return (
    <FieldGroup>
      <Alert>
        <BellRingIcon />
        <AlertTitle>{t.parents.alertTitle}</AlertTitle>
        <AlertDescription>{t.parents.alertBody}</AlertDescription>
      </Alert>

      {fields.map((field, index) => {
        const err = errors?.[index]
        return (
          <div key={field.id} className="flex flex-col gap-6">
            {index > 0 && <FieldSeparator />}
            <FieldSet>
              <div className="flex items-center justify-between gap-2">
                <FieldLegend>{fields.length > 1 ? t.parents.legendN(index + 1) : t.parents.legend}</FieldLegend>
                <Button type="button" variant="ghost" size="sm" onClick={() => remove(index)}>
                  <Trash2Icon data-icon="inline-start" />
                  {t.common.delete}
                </Button>
              </div>
              <FieldGroup>
                <div className="grid gap-6 md:grid-cols-2">
                  <Field>
                    <LabelInfo help={t.help.parentRelation}>{t.parents.who}</LabelInfo>
                    <Controller
                      control={control}
                      name={`parents.${index}.relation`}
                      render={({ field: f }) => (
                        <ToggleGroup
                          type="single"
                          variant="outline"
                          value={f.value}
                          onValueChange={(v) => v && f.onChange(v as Relation)}
                        >
                          {(["mother", "father", "guardian"] as const).map((r) => (
                            <ToggleGroupItem key={r} value={r}>
                              {t.relation[r]}
                            </ToggleGroupItem>
                          ))}
                        </ToggleGroup>
                      )}
                    />
                  </Field>
                  <Field>
                    <LabelInfo help={t.help.parentLanguage}>{t.parents.language}</LabelInfo>
                    <Controller
                      control={control}
                      name={`parents.${index}.language`}
                      render={({ field: f }) => (
                        <ToggleGroup
                          type="single"
                          variant="outline"
                          value={f.value}
                          onValueChange={(v) => v && f.onChange(v as Lang)}
                        >
                          {LANGS.map((l) => (
                            <ToggleGroupItem key={l} value={l} aria-label={t.lang[l]}>
                              {l.toUpperCase()}
                            </ToggleGroupItem>
                          ))}
                        </ToggleGroup>
                      )}
                    />
                  </Field>
                </div>
                <div className="grid gap-6 md:grid-cols-2">
                  <Field data-invalid={!!err?.full_name}>
                    <LabelInfo htmlFor={`p-${index}-name`} help={t.help.parentName}>
                      {t.parents.fullName}
                    </LabelInfo>
                    <Input
                      id={`p-${index}-name`}
                      placeholder={t.parents.fullNamePlaceholder}
                      aria-invalid={!!err?.full_name}
                      {...register(`parents.${index}.full_name`)}
                    />
                    <FieldError>{err?.full_name?.message}</FieldError>
                  </Field>
                  <Field data-invalid={!!err?.phone}>
                    <LabelInfo htmlFor={`p-${index}-phone`} help={t.help.parentPhone}>
                      {t.parents.phone}
                    </LabelInfo>
                    <Input
                      id={`p-${index}-phone`}
                      type="tel"
                      placeholder="+998 90 123 45 67"
                      aria-invalid={!!err?.phone}
                      {...register(`parents.${index}.phone`)}
                    />
                    <FieldError>{err?.phone?.message}</FieldError>
                  </Field>
                </div>
                <Field data-invalid={!!err?.telegram_username}>
                  <LabelInfo htmlFor={`p-${index}-tg`} help={t.help.parentTelegram}>
                    {t.parents.telegram} ({t.common.optional})
                  </LabelInfo>
                  <InputGroup>
                    <InputGroupAddon>@</InputGroupAddon>
                    <InputGroupInput
                      id={`p-${index}-tg`}
                      placeholder="username"
                      aria-invalid={!!err?.telegram_username}
                      {...register(`parents.${index}.telegram_username`)}
                    />
                  </InputGroup>
                  <FieldDescription>{t.parents.telegramDesc}</FieldDescription>
                  <FieldError>{err?.telegram_username?.message}</FieldError>
                </Field>
                <div className="grid gap-4 md:grid-cols-2">
                  <Controller
                    control={control}
                    name={`parents.${index}.notify_text`}
                    render={({ field: f }) => (
                      <Field orientation="horizontal" className="rounded-lg border p-3">
                        <MessageSquareTextIcon className="size-4 text-muted-foreground" />
                        <FieldContent>
                          <div className="flex items-center gap-1">
                            <FieldLabel htmlFor={`p-${index}-text`}>{t.parents.notifyText}</FieldLabel>
                            <InfoHint help={t.help.notifyText} />
                          </div>
                          <FieldDescription>{t.parents.notifyTextDesc}</FieldDescription>
                        </FieldContent>
                        <Switch id={`p-${index}-text`} checked={f.value} onCheckedChange={f.onChange} />
                      </Field>
                    )}
                  />
                  <Controller
                    control={control}
                    name={`parents.${index}.notify_voice`}
                    render={({ field: f }) => (
                      <Field orientation="horizontal" className="rounded-lg border p-3">
                        <MicIcon className="size-4 text-muted-foreground" />
                        <FieldContent>
                          <div className="flex items-center gap-1">
                            <FieldLabel htmlFor={`p-${index}-voice`}>{t.parents.notifyVoice}</FieldLabel>
                            <InfoHint help={t.help.notifyVoice} />
                          </div>
                          <FieldDescription>{t.parents.notifyVoiceDesc}</FieldDescription>
                        </FieldContent>
                        <Switch id={`p-${index}-voice`} checked={f.value} onCheckedChange={f.onChange} />
                      </Field>
                    )}
                  />
                </div>
              </FieldGroup>
            </FieldSet>
          </div>
        )
      })}

      <Button type="button" variant="outline" onClick={() => append(emptyParent(lang))}>
        <PlusIcon data-icon="inline-start" />
        {fields.length === 0 ? t.parents.add : t.parents.addMore}
      </Button>
    </FieldGroup>
  )
}
