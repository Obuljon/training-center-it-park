import { BellRingIcon, MicIcon, PlusIcon, Trash2Icon, MessageSquareTextIcon } from "lucide-react"
import { Controller, useFieldArray, type Control, type FieldErrors, type UseFormRegister } from "react-hook-form"
import { z } from "zod"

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
import type { ParentInput, Relation } from "@/lib/api"
import { RELATION_LABEL } from "@/lib/format"

export const parentSchema = z
  .object({
    full_name: z.string().trim().min(2, "Ismni kiriting"),
    relation: z.enum(["mother", "father", "guardian", "parent"]),
    phone: z
      .string()
      .trim()
      .refine((v) => v.replace(/\D/g, "").length >= 9, "Telefon raqam to'liq emas"),
    telegram_username: z
      .string()
      .trim()
      .refine(
        (v) => v === "" || /^@?[A-Za-z0-9_]{5,32}$/.test(v.replace(/^https?:\/\/t\.me\//, "")),
        "Username 5–32 ta harf, raqam yoki _ bo'lishi kerak"
      ),
    notify_text: z.boolean(),
    notify_voice: z.boolean(),
  })

export const emptyParent = (): ParentInput => ({
  full_name: "",
  relation: "mother",
  phone: "+998",
  telegram_username: "",
  notify_text: true,
  notify_voice: true,
})

type FormWithParents = { parents: ParentInput[] }

/**
 * "Ota-ona nazorati" bo'limi. O'quvchi darsga kelmasa, shu kontaktlarning Telegram akkauntiga
 * matn va/yoki ovozli xabar yuboriladi (backend notifier, TDLib orqali).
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
  const { fields, append, remove } = useFieldArray({ control, name: "parents" })

  return (
    <FieldGroup>
      <Alert>
        <BellRingIcon />
        <AlertTitle>O'quvchi darsga kelmasa ota-onaga avtomatik xabar boradi</AlertTitle>
        <AlertDescription>
          O'qituvchi yo'qlamada "Kelmadi" deb belgilagach, ota-onaning Telegram akkauntiga matn va ovozli xabar
          yuboriladi. Username bo'lmasa, telefon raqam orqali topishga harakat qilinadi.
        </AlertDescription>
      </Alert>

      {fields.map((field, index) => {
        const err = errors?.[index]
        return (
          <div key={field.id} className="flex flex-col gap-6">
            {index > 0 && <FieldSeparator />}
            <FieldSet>
              <div className="flex items-center justify-between gap-2">
                <FieldLegend>Ota-ona {fields.length > 1 ? `#${index + 1}` : ""}</FieldLegend>
                <Button type="button" variant="ghost" size="sm" onClick={() => remove(index)}>
                  <Trash2Icon data-icon="inline-start" />
                  O'chirish
                </Button>
              </div>
              <FieldGroup>
                <Field>
                  <FieldLabel>Kim bo'ladi</FieldLabel>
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
                            {RELATION_LABEL[r]}
                          </ToggleGroupItem>
                        ))}
                      </ToggleGroup>
                    )}
                  />
                </Field>
                <div className="grid gap-6 md:grid-cols-2">
                  <Field data-invalid={!!err?.full_name}>
                    <FieldLabel htmlFor={`p-${index}-name`}>F.I.Sh.</FieldLabel>
                    <Input
                      id={`p-${index}-name`}
                      placeholder="Karimova Dilnoza"
                      aria-invalid={!!err?.full_name}
                      {...register(`parents.${index}.full_name`)}
                    />
                    <FieldError>{err?.full_name?.message}</FieldError>
                  </Field>
                  <Field data-invalid={!!err?.phone}>
                    <FieldLabel htmlFor={`p-${index}-phone`}>Telefon raqam</FieldLabel>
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
                  <FieldLabel htmlFor={`p-${index}-tg`}>Telegram akkaunt</FieldLabel>
                  <InputGroup>
                    <InputGroupAddon>@</InputGroupAddon>
                    <InputGroupInput
                      id={`p-${index}-tg`}
                      placeholder="username"
                      aria-invalid={!!err?.telegram_username}
                      {...register(`parents.${index}.telegram_username`)}
                    />
                  </InputGroup>
                  <FieldDescription>Telegram → Sozlamalar → Username. t.me/... havolasini ham qo'yish mumkin.</FieldDescription>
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
                          <FieldLabel htmlFor={`p-${index}-text`}>Matnli xabar</FieldLabel>
                          <FieldDescription>Kelmagan kuni yoziladi</FieldDescription>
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
                          <FieldLabel htmlFor={`p-${index}-voice`}>Ovozli xabar</FieldLabel>
                          <FieldDescription>Xuddi shu matn o'zbekcha o'qiladi</FieldDescription>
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

      <Button type="button" variant="outline" onClick={() => append(emptyParent())}>
        <PlusIcon data-icon="inline-start" />
        {fields.length === 0 ? "Ota-ona qo'shish" : "Yana bir ota-ona qo'shish"}
      </Button>
    </FieldGroup>
  )
}
