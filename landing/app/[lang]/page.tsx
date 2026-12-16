import Link from "next/link"
import { notFound } from "next/navigation"

import { LeadForm } from "@/components/lead-form"
import { getCourses, getTeachers } from "@/lib/api"
import { DICTS, fmtDate, isLang, money } from "@/lib/i18n"

export const revalidate = 300

const ICONS = ["🛠️", "👨‍👩‍👧", "🏢", "👥"]

export default async function Home({ params }: PageProps<"/[lang]">) {
  const { lang } = await params
  if (!isLang(lang)) notFound()
  const t = DICTS[lang]
  const [courses, teachers] = await Promise.all([getCourses(), getTeachers()])

  return (
    <main>
      {/* HERO — IT Park yashil */}
      <section className="relative overflow-hidden bg-gradient-to-br from-brand-50 via-white to-brand-100 dark:from-brand-950 dark:via-brand-950 dark:to-brand-900">
        <div className="pointer-events-none absolute -top-32 -right-32 size-[28rem] rounded-full bg-brand-300/40 blur-3xl dark:bg-brand-700/30" />
        <div className="pointer-events-none absolute -bottom-40 -left-20 size-96 rounded-full bg-brand-200/50 blur-3xl dark:bg-brand-800/30" />
        <div className="relative mx-auto grid max-w-6xl items-center gap-12 px-6 py-20 md:grid-cols-2 md:py-28">
          <div>
            <p className="mb-5 inline-flex items-center gap-2 rounded-full bg-brand px-3 py-1 text-sm font-medium text-white">
              <span className="size-2 animate-pulse rounded-full bg-white" />
              {t.hero.badge}
            </p>
            <h1 className="text-4xl leading-tight font-bold md:text-5xl">
              {t.hero.title1} <span className="text-brand">{t.hero.title2}</span>
              {t.hero.title3}
            </h1>
            <p className="mt-6 text-lg text-ink/70 dark:text-brand-100/80">{t.hero.text}</p>
            <div className="mt-8 flex flex-wrap gap-3">
              <Link
                href={`/${lang}#kurslar`}
                className="rounded-full bg-brand px-6 py-3 font-semibold text-white shadow-lg shadow-brand/30 hover:bg-brand-700"
              >
                {t.hero.ctaCourses}
              </Link>
              <Link
                href={`/${lang}#ariza`}
                className="rounded-full border-2 border-brand px-6 py-3 font-semibold text-brand-700 hover:bg-brand-50 dark:text-brand-300 dark:hover:bg-brand-900"
              >
                {t.hero.ctaConsult}
              </Link>
            </div>
          </div>
          <div className="grid grid-cols-2 gap-4">
            {t.stats.map(([a, b], i) => (
              <div
                key={b}
                className={
                  i === 0
                    ? "rounded-3xl bg-brand p-6 text-white shadow-xl shadow-brand/25"
                    : "rounded-3xl border border-brand/15 bg-white/80 p-6 backdrop-blur dark:border-white/10 dark:bg-white/5"
                }
              >
                <div className={i === 0 ? "text-3xl font-bold" : "text-3xl font-bold text-brand-700 dark:text-brand-300"}>
                  {a === "COURSES" ? courses.length || "—" : a}
                </div>
                <div className={i === 0 ? "text-sm text-brand-50" : "text-sm text-ink/60 dark:text-brand-100/70"}>{b}</div>
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* AFZALLIKLAR */}
      <section id="afzalliklar" className="mx-auto max-w-6xl scroll-mt-20 px-6 py-16">
        <h2 className="text-3xl font-bold">{t.why.title}</h2>
        <div className="mt-8 grid gap-6 sm:grid-cols-2 lg:grid-cols-4">
          {t.why.items.map(([title, text], i) => (
            <div key={title} className="rounded-3xl border border-brand/15 bg-brand-50/60 p-6 dark:border-white/10 dark:bg-white/5">
              <div className="flex size-12 items-center justify-center rounded-2xl bg-brand text-2xl">{ICONS[i]}</div>
              <h3 className="mt-4 font-semibold">{title}</h3>
              <p className="mt-2 text-sm text-ink/70 dark:text-brand-100/70">{text}</p>
            </div>
          ))}
        </div>
      </section>

      {/* KURSLAR */}
      <section id="kurslar" className="mx-auto max-w-6xl scroll-mt-20 px-6 py-12">
        <h2 className="text-3xl font-bold">{t.courses.title}</h2>
        {courses.length === 0 ? (
          <p className="mt-6 text-ink/60 dark:text-brand-100/70">{t.courses.empty}</p>
        ) : (
          <div className="mt-8 grid gap-6 md:grid-cols-2 lg:grid-cols-3">
            {courses.map((c) => (
              <Link
                key={c.id}
                href={`/${lang}/courses/${c.slug}`}
                className="group flex flex-col overflow-hidden rounded-3xl border border-brand/15 bg-white transition hover:-translate-y-1 hover:border-brand hover:shadow-xl hover:shadow-brand/15 dark:border-white/10 dark:bg-white/5"
              >
                <div className="h-2 bg-gradient-to-r from-brand to-brand-400" />
                <div className="flex flex-1 flex-col p-6">
                  <div className="flex items-center justify-between text-xs">
                    <span className="rounded-full bg-brand-50 px-2.5 py-1 font-medium text-brand-700 dark:bg-brand-900 dark:text-brand-200">
                      {t.levels[c.level]}
                    </span>
                    <span className="text-ink/50 dark:text-brand-100/60">{t.courses.lessons(c.total_lessons)}</span>
                  </div>
                  <h3 className="mt-4 text-xl font-semibold group-hover:text-brand">{c.name}</h3>
                  <p className="mt-2 flex-1 text-ink/70 dark:text-brand-100/70">{c.short_desc}</p>
                  <div className="mt-6 flex items-end justify-between">
                    <div>
                      <div className="text-lg font-bold text-brand-700 dark:text-brand-300">{money(lang, c.price)}</div>
                      <div className="text-xs text-ink/50 dark:text-brand-100/60">{t.courses.perMonth}</div>
                    </div>
                    {c.next_start && (
                      <div className="rounded-full bg-brand px-3 py-1 text-xs font-medium text-white">
                        {t.courses.start(fmtDate(t, c.next_start))}
                      </div>
                    )}
                  </div>
                </div>
              </Link>
            ))}
          </div>
        )}
      </section>

      {/* USTOZLAR */}
      {teachers.length > 0 && (
        <section id="ustozlar" className="mx-auto max-w-6xl scroll-mt-20 px-6 py-12">
          <h2 className="text-3xl font-bold">{t.teachers.title}</h2>
          <div className="mt-8 grid gap-6 sm:grid-cols-2 lg:grid-cols-4">
            {teachers.map((tc) => (
              <div key={tc.id} className="rounded-3xl border border-brand/15 p-6 dark:border-white/10 dark:bg-white/5">
                <div className="flex size-14 items-center justify-center rounded-full bg-gradient-to-br from-brand to-brand-700 text-lg font-bold text-white">
                  {tc.full_name
                    .split(" ")
                    .map((s) => s[0])
                    .slice(0, 2)
                    .join("")}
                </div>
                <div className="mt-4 font-semibold">{tc.full_name}</div>
                {tc.bio && <p className="mt-1 text-sm text-ink/60 dark:text-brand-100/70">{tc.bio}</p>}
              </div>
            ))}
          </div>
        </section>
      )}

      {/* ARIZA */}
      <section id="ariza" className="mx-auto max-w-6xl scroll-mt-20 px-6 py-12">
        <div className="grid gap-10 rounded-3xl bg-gradient-to-br from-brand-700 to-brand-900 p-8 text-white shadow-2xl shadow-brand/30 md:grid-cols-2 md:p-12">
          <div>
            <h2 className="text-3xl font-bold">{t.apply.title}</h2>
            <p className="mt-4 text-brand-100">{t.apply.text}</p>
          </div>
          <div className="rounded-2xl bg-white p-6 text-ink dark:bg-brand-950 dark:text-white">
            <LeadForm t={t.form} lang={lang} courses={courses.map((c) => ({ id: c.id, name: c.name }))} />
          </div>
        </div>
      </section>
    </main>
  )
}
