import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { BookOpenIcon, GlobeIcon, PencilIcon, PlusIcon, Trash2Icon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { EmptyState, PageHeader, TableSkeleton } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldContent, FieldDescription, FieldGroup, FieldLabel, FieldLegend, FieldSet } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from "@/components/ui/sheet"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { api, errorMessage, type Course, type CourseDetail, type CourseModule } from "@/lib/api"
import { money } from "@/lib/format"

export const Route = createFileRoute("/_app/courses")({ component: Courses })

const LEVELS = { beginner: "Boshlang'ich", intermediate: "O'rta", advanced: "Yuqori" } as const

function Courses() {
  const { data, isLoading } = useQuery({ queryKey: ["courses"], queryFn: () => api.get<Course[]>("/courses").then((r) => r.data) })
  const [editing, setEditing] = useState<string | "new" | null>(null)

  return (
    <>
      <PageHeader
        title="Kurslar"
        description="Kurs dasturi, narxi va landing sahifada ko'rinishi"
        actions={
          <Button onClick={() => setEditing("new")}>
            <PlusIcon data-icon="inline-start" />
            Kurs qo'shish
          </Button>
        }
      />
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<BookOpenIcon />} title="Hali kurs yo'q" description="Birinchi kursni yarating" />
      ) : (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {data.map((c) => (
            <Card key={c.id}>
              <CardHeader>
                <CardTitle>{c.name}</CardTitle>
                <CardDescription>{c.short_desc || "Tavsif yo'q"}</CardDescription>
                <CardAction>
                  {c.is_published ? (
                    <Badge>
                      <GlobeIcon />
                      Landingda
                    </Badge>
                  ) : (
                    <Badge variant="outline">Yashirin</Badge>
                  )}
                </CardAction>
              </CardHeader>
              <CardContent className="flex flex-wrap gap-2 text-sm">
                <Badge variant="secondary">{LEVELS[c.level]}</Badge>
                <Badge variant="secondary">{c.total_lessons} dars</Badge>
                <Badge variant="secondary">{money(c.price)} / oy</Badge>
              </CardContent>
              <CardFooter>
                <Button variant="outline" className="w-full" onClick={() => setEditing(c.id)}>
                  <PencilIcon data-icon="inline-start" />
                  Tahrirlash
                </Button>
              </CardFooter>
            </Card>
          ))}
        </div>
      )}
      {editing && <CourseSheet id={editing} onClose={() => setEditing(null)} />}
    </>
  )
}

type Form = {
  name: string
  slug: string
  short_desc: string
  description: string
  level: Course["level"]
  price: string
  total_lessons: string
  image_url: string
  is_published: boolean
  modules: { title: string; topics: string }[]
}

const empty: Form = {
  name: "",
  slug: "",
  short_desc: "",
  description: "",
  level: "beginner",
  price: "0",
  total_lessons: "36",
  image_url: "",
  is_published: false,
  modules: [{ title: "", topics: "" }],
}

function CourseSheet({ id, onClose }: { id: string; onClose: () => void }) {
  const qc = useQueryClient()
  const isNew = id === "new"
  const [f, setF] = useState<Form | null>(isNew ? empty : null)

  useQuery({
    queryKey: ["course", id],
    enabled: !isNew,
    queryFn: async () => {
      const c = (await api.get<CourseDetail>(`/courses/${id}`)).data
      setF({
        name: c.name,
        slug: c.slug,
        short_desc: c.short_desc,
        description: c.description,
        level: c.level,
        price: String(c.price),
        total_lessons: String(c.total_lessons),
        image_url: c.image_url ?? "",
        is_published: c.is_published,
        modules: c.modules.map((m) => ({ title: m.title, topics: m.topics.join(", ") })),
      })
      return c
    },
  })

  const save = useMutation({
    mutationFn: () => {
      const body = {
        ...f!,
        price: Number(f!.price),
        total_lessons: Number(f!.total_lessons),
        image_url: f!.image_url || null,
        modules: f!.modules
          .filter((m) => m.title.trim())
          .map<CourseModule>((m) => ({
            title: m.title.trim(),
            topics: m.topics
              .split(",")
              .map((t) => t.trim())
              .filter(Boolean),
          })),
      }
      return isNew ? api.post("/courses", body) : api.put(`/courses/${id}`, body)
    },
    onSuccess: () => {
      toast.success("Kurs saqlandi")
      qc.invalidateQueries({ queryKey: ["courses"] })
      onClose()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const remove = useMutation({
    mutationFn: () => api.delete(`/courses/${id}`),
    onSuccess: () => {
      toast.success("Kurs o'chirildi")
      qc.invalidateQueries({ queryKey: ["courses"] })
      onClose()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const set = <K extends keyof Form>(k: K, v: Form[K]) => setF((s) => (s ? { ...s, [k]: v } : s))
  const onSubmit = (e: FormEvent) => {
    e.preventDefault()
    save.mutate()
  }

  return (
    <Sheet open onOpenChange={(o) => !o && onClose()}>
      <SheetContent className="overflow-y-auto sm:max-w-xl">
        <SheetHeader>
          <SheetTitle>{isNew ? "Yangi kurs" : "Kursni tahrirlash"}</SheetTitle>
          <SheetDescription>Nashr qilingan kurslar landing sahifada ko'rinadi</SheetDescription>
        </SheetHeader>
        {!f ? (
          <div className="px-4">
            <TableSkeleton rows={6} />
          </div>
        ) : (
          <form onSubmit={onSubmit} className="flex flex-col gap-6">
            <FieldGroup className="px-4">
              <Field>
                <FieldLabel htmlFor="c-name">Nomi</FieldLabel>
                <Input id="c-name" value={f.name} onChange={(e) => set("name", e.target.value)} required />
              </Field>
              <Field>
                <FieldLabel htmlFor="c-slug">URL (slug)</FieldLabel>
                <Input id="c-slug" placeholder="avtomatik" value={f.slug} onChange={(e) => set("slug", e.target.value)} />
                <FieldDescription>Landingda: /courses/{f.slug || "frontend-react"}</FieldDescription>
              </Field>
              <Field>
                <FieldLabel htmlFor="c-short">Qisqa tavsif</FieldLabel>
                <Input id="c-short" value={f.short_desc} onChange={(e) => set("short_desc", e.target.value)} />
              </Field>
              <Field>
                <FieldLabel htmlFor="c-desc">To'liq tavsif</FieldLabel>
                <Textarea id="c-desc" rows={4} value={f.description} onChange={(e) => set("description", e.target.value)} />
              </Field>
              <Field>
                <FieldLabel>Daraja</FieldLabel>
                <ToggleGroup type="single" variant="outline" value={f.level} onValueChange={(v) => v && set("level", v as Form["level"])}>
                  {Object.entries(LEVELS).map(([k, v]) => (
                    <ToggleGroupItem key={k} value={k}>
                      {v}
                    </ToggleGroupItem>
                  ))}
                </ToggleGroup>
              </Field>
              <div className="grid gap-6 sm:grid-cols-2">
                <Field>
                  <FieldLabel htmlFor="c-price">Oylik narx (so'm)</FieldLabel>
                  <Input id="c-price" type="number" min={0} value={f.price} onChange={(e) => set("price", e.target.value)} />
                </Field>
                <Field>
                  <FieldLabel htmlFor="c-lessons">Darslar soni</FieldLabel>
                  <Input id="c-lessons" type="number" min={1} value={f.total_lessons} onChange={(e) => set("total_lessons", e.target.value)} />
                </Field>
              </div>
              <Field>
                <FieldLabel htmlFor="c-img">Rasm URL</FieldLabel>
                <Input id="c-img" value={f.image_url} onChange={(e) => set("image_url", e.target.value)} />
              </Field>
              <Field orientation="horizontal" className="rounded-lg border p-3">
                <FieldContent>
                  <FieldLabel htmlFor="c-pub">Landingda ko'rsatish</FieldLabel>
                  <FieldDescription>O'qishga kirmoqchi bo'lganlar ko'radi</FieldDescription>
                </FieldContent>
                <Switch id="c-pub" checked={f.is_published} onCheckedChange={(v) => set("is_published", v)} />
              </Field>
              <FieldSet>
                <FieldLegend>Kurs dasturi (modullar)</FieldLegend>
                <FieldGroup>
                  {f.modules.map((m, i) => (
                    <div key={i} className="flex flex-col gap-2 rounded-lg border p-3">
                      <div className="flex gap-2">
                        <Input
                          aria-label={`${i + 1}-modul nomi`}
                          placeholder={`${i + 1}-modul: HTML va CSS`}
                          value={m.title}
                          onChange={(e) => set("modules", f.modules.map((x, j) => (j === i ? { ...x, title: e.target.value } : x)))}
                        />
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          aria-label="Modulni o'chirish"
                          onClick={() => set("modules", f.modules.filter((_, j) => j !== i))}
                        >
                          <Trash2Icon />
                        </Button>
                      </div>
                      <Input
                        aria-label="Mavzular"
                        placeholder="Mavzular vergul bilan: Flexbox, Grid, Responsive"
                        value={m.topics}
                        onChange={(e) => set("modules", f.modules.map((x, j) => (j === i ? { ...x, topics: e.target.value } : x)))}
                      />
                    </div>
                  ))}
                  <Button type="button" variant="outline" onClick={() => set("modules", [...f.modules, { title: "", topics: "" }])}>
                    <PlusIcon data-icon="inline-start" />
                    Modul qo'shish
                  </Button>
                </FieldGroup>
              </FieldSet>
            </FieldGroup>
            <SheetFooter className="flex-row justify-between">
              {!isNew ? (
                <Button type="button" variant="ghost" onClick={() => remove.mutate()}>
                  <Trash2Icon data-icon="inline-start" />
                  O'chirish
                </Button>
              ) : (
                <span />
              )}
              <Button type="submit" disabled={save.isPending}>
                {save.isPending && <Spinner data-icon="inline-start" />}
                Saqlash
              </Button>
            </SheetFooter>
          </form>
        )}
      </SheetContent>
    </Sheet>
  )
}
