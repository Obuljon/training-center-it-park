import type { Metadata } from "next"
import { notFound } from "next/navigation"

import { LeadForm } from "@/components/lead-form"
import { getCourse } from "@/lib/api"
import { DICTS, fmtDate, isLang, money } from "@/lib/i18n"

export const revalidate = 300

export async function generateMetadata({ params }: PageProps<"/[lang]/courses/[slug]">): Promise<Metadata> {
  const { lang, slug } = await params
  const t = DICTS[isLang(lang) ? lang : "uz"]
  const data = await getCourse(slug)
  return data ? { title: `${data.course.name} — ${t.meta.title.split(" — ")[0]}`, description: data.course.short_desc } : { title: t.course.notFound }
}

export default async function CoursePage({ params }: PageProps<"/[lang]/courses/[slug]">) {
  const { lang, slug } = await params
  if (!isLang(lang)) notFound()
  const t = DICTS[lang]
  const data = await getCourse(slug)
  if (!data) notFound()
  const { course, modules, groups } = data

  return (
    <main>
      <section className="bg-gradient-to-br from-brand-50 to-white dark:from-brand-900 dark:to-brand-950">
        <div className="mx-auto max-w-6xl px-6 py-14">
          <p className="inline-flex gap-2 rounded-full bg-brand px-3 py-1 text-sm font-medium text-white">
            {t.levels[course.level]} · {t.courses.lessons(course.total_lessons)}
          </p>
          <h1 className="mt-4 text-4xl font-bold md:text-5xl">{course.name}</h1>
          <p className="mt-4 max-w-2xl text-lg text-ink/70 dark:text-brand-100/80">{course.short_desc}</p>
        </div>
      </section>

      <div className="mx-auto grid max-w-6xl gap-12 px-6 py-12 lg:grid-cols-[1fr_380px]">
        <div>
          {course.description && <p className="whitespace-pre-line text-ink/80 dark:text-brand-100/80">{course.description}</p>}

          {modules.length > 0 && (
            <>
              <h2 className="mt-10 text-2xl font-bold">{t.course.syllabus}</h2>
              <ol className="mt-6 grid gap-4">
                {modules.map((m) => (
                  <li key={m.position} className="rounded-2xl border border-brand/15 p-5 dark:border-white/10 dark:bg-white/5">
                    <div className="flex items-center gap-3 font-semibold">
                      <span className="flex size-8 items-center justify-center rounded-full bg-brand text-sm text-white">{m.position}</span>
                      {m.title}
                    </div>
                    {m.topics.length > 0 && (
                      <div className="mt-3 flex flex-wrap gap-2 pl-11">
                        {m.topics.map((tp) => (
                          <span key={tp} className="rounded-full bg-brand-50 px-3 py-1 text-sm text-brand-800 dark:bg-brand-900 dark:text-brand-200">
                            {tp}
                          </span>
                        ))}
                      </div>
                    )}
                  </li>
                ))}
              </ol>
            </>
          )}

          <h2 className="mt-12 text-2xl font-bold">{t.course.groups}</h2>
          {groups.length === 0 ? (
            <p className="mt-4 text-ink/60 dark:text-brand-100/70">{t.course.noGroups}</p>
          ) : (
            <div className="mt-6 grid gap-4 sm:grid-cols-2">
              {groups.map((g) => (
                <div key={g.id} className="rounded-2xl border border-brand/15 p-5 dark:border-white/10 dark:bg-white/5">
                  <div className="flex items-center justify-between">
                    <span className="font-semibold">{g.name}</span>
                    <span
                      className={
                        g.seats_left > 0
                          ? "rounded-full bg-brand-50 px-2.5 py-0.5 text-sm text-brand-700 dark:bg-brand-900 dark:text-brand-200"
                          : "text-sm text-red-600"
                      }
                    >
                      {t.course.seats(g.seats_left)}
                    </span>
                  </div>
                  <div className="mt-3 text-sm text-ink/70 dark:text-brand-100/70">
                    <div>
                      {t.course.start}: {fmtDate(t, g.start_date)}
                    </div>
                    <div>
                      {g.week_days.map((d) => t.days[d]).join(", ")} · {g.start_time.slice(0, 5)}–{g.end_time.slice(0, 5)}
                    </div>
                    <div>
                      {t.course.teacher}: {g.teacher_name}
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>

        <aside className="h-fit rounded-3xl border-2 border-brand/30 p-6 shadow-xl shadow-brand/10 lg:sticky lg:top-24 dark:bg-white/5">
          <div className="text-3xl font-bold text-brand-700 dark:text-brand-300">{money(lang, course.price)}</div>
          <div className="text-sm text-ink/50 dark:text-brand-100/60">{t.courses.perMonth}</div>
          <div className="mt-6">
            <LeadForm t={t.form} lang={lang} courseId={course.id} />
          </div>
        </aside>
      </div>
    </main>
  )
}
