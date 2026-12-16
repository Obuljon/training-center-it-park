import { zodResolver } from "@hookform/resolvers/zod"
import { useMutation, useQuery } from "@tanstack/react-query"
import { createFileRoute, useNavigate } from "@tanstack/react-router"
import { Controller, useForm } from "react-hook-form"
import { toast } from "sonner"
import { z } from "zod"

import { PageHeader } from "@/components/page"
import { ParentsFields, emptyParent, parentSchema } from "@/components/parents-fields"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { api, errorMessage, type Group, type StudentDetail } from "@/lib/api"

export const Route = createFileRoute("/_app/students/new")({ component: NewStudent })

const schema = z.object({
  full_name: z.string().trim().min(2, "Ismni kiriting"),
  phone: z.string().trim(),
  birth_date: z.string(),
  group_id: z.string(),
  parents: z.array(parentSchema),
})
type FormValues = z.infer<typeof schema>

function NewStudent() {
  const navigate = useNavigate()
  const groups = useQuery({ queryKey: ["groups"], queryFn: () => api.get<Group[]>("/groups").then((r) => r.data) })
  const form = useForm<FormValues>({
    resolver: zodResolver(schema),
    defaultValues: { full_name: "", phone: "+998", birth_date: "", group_id: "", parents: [emptyParent()] },
  })
  const { errors } = form.formState

  const create = useMutation({
    mutationFn: (v: FormValues) =>
      api
        .post<StudentDetail>("/students", {
          full_name: v.full_name,
          phone: v.phone.replace(/\D/g, "").length >= 9 ? v.phone : null,
          birth_date: v.birth_date || null,
          group_id: v.group_id || null,
          parents: v.parents.map((p) => ({ ...p, telegram_username: p.telegram_username || null })),
        })
        .then((r) => r.data),
    onSuccess: (s) => {
      toast.success(`${s.full_name} qo'shildi`)
      navigate({ to: "/students/$id", params: { id: s.id } })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const openGroups = groups.data?.filter((g) => g.status === "draft" || g.status === "active") ?? []

  return (
    <form onSubmit={form.handleSubmit((v) => create.mutate(v))} className="flex max-w-3xl flex-col gap-6">
      <PageHeader title="Yangi o'quvchi" description="O'quvchi ma'lumotlari va ota-ona nazorati" />

      <Card>
        <CardHeader>
          <CardTitle>O'quvchi</CardTitle>
          <CardDescription>Asosiy ma'lumotlar</CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <Field data-invalid={!!errors.full_name}>
              <FieldLabel htmlFor="full_name">F.I.Sh.</FieldLabel>
              <Input id="full_name" placeholder="Karimov Aziz" aria-invalid={!!errors.full_name} {...form.register("full_name")} />
              <FieldError>{errors.full_name?.message}</FieldError>
            </Field>
            <div className="grid gap-6 md:grid-cols-2">
              <Field>
                <FieldLabel htmlFor="phone">Telefon (ixtiyoriy)</FieldLabel>
                <Input id="phone" type="tel" {...form.register("phone")} />
              </Field>
              <Field>
                <FieldLabel htmlFor="birth_date">Tug'ilgan sana</FieldLabel>
                <Input id="birth_date" type="date" {...form.register("birth_date")} />
              </Field>
            </div>
            <Field>
              <FieldLabel>Guruhga qo'shish</FieldLabel>
              <Controller
                control={form.control}
                name="group_id"
                render={({ field }) => (
                  <Select value={field.value} onValueChange={field.onChange}>
                    <SelectTrigger className="w-full">
                      <SelectValue placeholder="Keyinroq qo'shaman" />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectGroup>
                        {openGroups.map((g) => (
                          <SelectItem key={g.id} value={g.id}>
                            {g.name} — {g.course_name} ({g.students_count}/{g.capacity})
                          </SelectItem>
                        ))}
                      </SelectGroup>
                    </SelectContent>
                  </Select>
                )}
              />
              <FieldDescription>Faqat qoralama va faol guruhlar ko'rsatiladi</FieldDescription>
            </Field>
          </FieldGroup>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Ota-ona nazorati</CardTitle>
          <CardDescription>Davomat haqida xabar oladigan ota-ona yoki vasiy</CardDescription>
        </CardHeader>
        <CardContent>
          <ParentsFields
            control={form.control as never}
            register={form.register as never}
            errors={errors.parents as never}
          />
        </CardContent>
        <CardFooter className="justify-end gap-2 border-t">
          <Button type="button" variant="outline" onClick={() => navigate({ to: "/students" })}>
            Bekor qilish
          </Button>
          <Button type="submit" disabled={create.isPending}>
            {create.isPending && <Spinner data-icon="inline-start" />}
            Saqlash
          </Button>
        </CardFooter>
      </Card>
    </form>
  )
}
