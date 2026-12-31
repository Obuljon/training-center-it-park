import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { BookOpenIcon, GlobeIcon, PencilIcon, PlusIcon, Trash2Icon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { ImageUpload } from "@/components/image-upload"
import { InfoHint, LabelInfo } from "@/components/info-hint"
import { EmptyState, PageHeader, TableSkeleton } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldContent, FieldDescription, FieldGroup, FieldLabel, FieldLegend, FieldSet } from "@/components/ui/field"
import { useT } from "@/i18n"
import { Input } from "@/components/ui/input"
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from "@/components/ui/sheet"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { api, errorMessage, type Course, type CourseDetail, type CourseModule } from "@/lib/api"
import { useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/courses")({ component: Courses })

const LEVELS = ["beginner", "intermediate", "advanced"] as const
const STUDY_LANGS = ["none", "en", "ru", "tr", "ko"] as const

function Courses() {
  const t = useT()
  const { money } = useFmt()
  const { data, isLoading } = useQuery({
    queryKey: ["courses"],
    queryFn: () => api.get<Course[]>("/courses").then((r) => r.data),
  })
  const [editing, setEditing] = useState<string | "new" | null>(null)

  return (
    <>
      <PageHeader
        title={t.courses.title}
        description={t.courses.desc}
        actions={
          <Button onClick={() => setEditing("new")}>
            <PlusIcon data-icon="inline-start" />
            {t.courses.add}
          </Button>
        }
      />
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<BookOpenIcon />} title={t.courses.empty} description={t.courses.emptyDesc} />
      ) : (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {data.map((c) => (
            <Card key={c.id}>
              <CardHeader>
                <CardTitle>{c.name}</CardTitle>
                <CardDescription>{c.short_desc || t.courses.noDesc}</CardDescription>
                <CardAction>
                  {c.is_published ? (
                    <Badge>
                      <GlobeIcon />
                      {t.courses.onLanding}
                    </Badge>
                  ) : (
                    <Badge variant="outline">{t.courses.hidden}</Badge>
                  )}
                </CardAction>
              </CardHeader>
              <CardContent className="flex flex-wrap gap-2 text-sm">
                <Badge variant="secondary">{t.levels[c.level]}</Badge>
                {c.study_language && <Badge variant="secondary">{t.courses.studyLangs[c.study_language]}</Badge>}
                <Badge variant="secondary">{t.common.lessons(c.total_lessons)}</Badge>
                <Badge variant="secondary">
                  {money(c.price)} / {t.common.perMonth}
                </Badge>
              </CardContent>
              <CardFooter>
                <Button variant="outline" className="w-full" onClick={() => setEditing(c.id)}>
                  <PencilIcon data-icon="inline-start" />
                  {t.common.edit}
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
  study_language: (typeof STUDY_LANGS)[number]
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
  study_language: "none",
}

function CourseSheet({ id, onClose }: { id: string; onClose: () => void }) {
  const t = useT()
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
        study_language: c.study_language ?? "none",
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
        study_language: f!.study_language === "none" ? null : f!.study_language,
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
      toast.success(t.courses.saved)
      qc.invalidateQueries({ queryKey: ["courses"] })
      onClose()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const remove = useMutation({
    mutationFn: () => api.delete(`/courses/${id}`),
    onSuccess: () => {
      toast.success(t.courses.deleted)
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
      <SheetContent className="w-full overflow-y-auto sm:max-w-xl">
        <SheetHeader>
          <SheetTitle>{isNew ? t.courses.newTitle : t.courses.editTitle}</SheetTitle>
          <SheetDescription>{t.courses.sheetDesc}</SheetDescription>
        </SheetHeader>
        {!f ? (
          <div className="px-4">
            <TableSkeleton rows={6} />
          </div>
        ) : (
          <form onSubmit={onSubmit} className="flex flex-col gap-6">
            <FieldGroup className="px-4">
              <Field>
                <LabelInfo htmlFor="c-name" help={t.help.courseName}>
                  {t.courses.name}
                </LabelInfo>
                <Input id="c-name" value={f.name} onChange={(e) => set("name", e.target.value)} required />
              </Field>
              <Field>
                <LabelInfo htmlFor="c-slug" help={t.help.courseSlug}>
                  {t.courses.slug}
                </LabelInfo>
                <Input
                  id="c-slug"
                  placeholder={t.courses.slugPlaceholder}
                  value={f.slug}
                  onChange={(e) => set("slug", e.target.value)}
                />
                <FieldDescription>{t.courses.slugDesc(f.slug || "frontend-react")}</FieldDescription>
              </Field>
              <Field>
                <LabelInfo htmlFor="c-short" help={t.help.courseShort}>
                  {t.courses.shortDesc}
                </LabelInfo>
                <Input id="c-short" value={f.short_desc} onChange={(e) => set("short_desc", e.target.value)} />
              </Field>
              <Field>
                <LabelInfo htmlFor="c-desc" help={t.help.courseDescription}>
                  {t.courses.description}
                </LabelInfo>
                <Textarea id="c-desc" rows={4} value={f.description} onChange={(e) => set("description", e.target.value)} />
              </Field>
              <Field>
                <LabelInfo help={t.help.courseLevel}>{t.courses.level}</LabelInfo>
                <ToggleGroup
                  type="single"
                  variant="outline"
                  value={f.level}
                  onValueChange={(v) => v && set("level", v as Form["level"])}
                >
                  {LEVELS.map((k) => (
                    <ToggleGroupItem key={k} value={k}>
                      {t.levels[k]}
                    </ToggleGroupItem>
                  ))}
                </ToggleGroup>
              </Field>
              <Field>
                <LabelInfo help={t.help.courseStudyLang}>{t.courses.studyLang}</LabelInfo>
                <ToggleGroup
                  type="single"
                  variant="outline"
                  className="flex-wrap"
                  value={f.study_language}
                  onValueChange={(v) => v && set("study_language", v as Form["study_language"])}
                >
                  {STUDY_LANGS.map((k) => (
                    <ToggleGroupItem key={k} value={k}>
                      {t.courses.studyLangs[k]}
                    </ToggleGroupItem>
                  ))}
                </ToggleGroup>
              </Field>
              <div className="grid gap-6 sm:grid-cols-2">
                <Field>
                  <LabelInfo htmlFor="c-price" help={t.help.coursePrice}>
                    {t.courses.price}
                  </LabelInfo>
                  <Input id="c-price" type="number" min={0} value={f.price} onChange={(e) => set("price", e.target.value)} />
                </Field>
                <Field>
                  <LabelInfo htmlFor="c-lessons" help={t.help.courseLessons}>
                    {t.courses.lessons}
                  </LabelInfo>
                  <Input
                    id="c-lessons"
                    type="number"
                    min={1}
                    value={f.total_lessons}
                    onChange={(e) => set("total_lessons", e.target.value)}
                  />
                </Field>
              </div>
              <ImageUpload
                id="c-img"
                purpose="course"
                label={t.courses.image}
                help={t.help.courseImage}
                hint={t.courses.imageDesc}
                value={f.image_url}
                onChange={(url) => set("image_url", url)}
              />
              <Field orientation="horizontal" className="rounded-lg border p-3">
                <FieldContent>
                  <div className="flex items-center gap-1">
                    <FieldLabel htmlFor="c-pub">{t.courses.publish}</FieldLabel>
                    <InfoHint help={t.help.coursePublish} />
                  </div>
                  <FieldDescription>{t.courses.publishDesc}</FieldDescription>
                </FieldContent>
                <Switch id="c-pub" checked={f.is_published} onCheckedChange={(v) => set("is_published", v)} />
              </Field>
              <FieldSet>
                <div className="flex items-center gap-1">
                  <FieldLegend className="mb-0">{t.courses.modules}</FieldLegend>
                  <InfoHint help={t.help.courseModules} />
                </div>
                <FieldGroup>
                  {f.modules.map((m, i) => (
                    <div key={i} className="flex flex-col gap-2 rounded-lg border p-3">
                      <div className="flex gap-2">
                        <Input
                          aria-label={t.courses.moduleName(i + 1)}
                          placeholder={t.courses.modulePlaceholder(i + 1)}
                          value={m.title}
                          onChange={(e) =>
                            set(
                              "modules",
                              f.modules.map((x, j) => (j === i ? { ...x, title: e.target.value } : x)),
                            )
                          }
                        />
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          aria-label={t.courses.removeModule}
                          onClick={() =>
                            set(
                              "modules",
                              f.modules.filter((_, j) => j !== i),
                            )
                          }
                        >
                          <Trash2Icon />
                        </Button>
                      </div>
                      <Input
                        aria-label={t.courses.topics}
                        placeholder={t.courses.topicsPlaceholder}
                        value={m.topics}
                        onChange={(e) =>
                          set(
                            "modules",
                            f.modules.map((x, j) => (j === i ? { ...x, topics: e.target.value } : x)),
                          )
                        }
                      />
                    </div>
                  ))}
                  <Button
                    type="button"
                    variant="outline"
                    onClick={() => set("modules", [...f.modules, { title: "", topics: "" }])}
                  >
                    <PlusIcon data-icon="inline-start" />
                    {t.courses.addModule}
                  </Button>
                </FieldGroup>
              </FieldSet>
            </FieldGroup>
            <SheetFooter className="flex-row justify-between">
              {!isNew ? (
                <Button type="button" variant="ghost" onClick={() => remove.mutate()}>
                  <Trash2Icon data-icon="inline-start" />
                  {t.common.delete}
                </Button>
              ) : (
                <span />
              )}
              <Button type="submit" disabled={save.isPending}>
                {save.isPending && <Spinner data-icon="inline-start" />}
                {t.common.save}
              </Button>
            </SheetFooter>
          </form>
        )}
      </SheetContent>
    </Sheet>
  )
}
