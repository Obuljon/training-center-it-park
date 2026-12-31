import type { Metadata } from "next"
import { notFound } from "next/navigation"

import Link from "next/link"

import { JsonLd } from "@/components/json-ld"
import { LeadForm } from "@/components/lead-form"
import { getContent } from "@/content"
import { getCourse } from "@/lib/api"
import { LANGS, SITE_URL, fmtDate, isLang, money } from "@/lib/i18n"

export const revalidate = 300

export async function generateMetadata({ params }: PageProps<"/[lang]/courses/[slug]">): Promise<Metadata> {
  const { lang, slug } = await params
  const l = isLang(lang) ? lang : "uz"
  const t = getContent(l)
  const data = await getCourse(slug)
  if (!data) return { title: t.course.notFound }
  return {
    title: data.course.name,
    description: data.course.short_desc || t.meta.description,
    alternates: {
      canonical: `/${l}/courses/${slug}`,
      languages: { ...Object.fromEntries(LANGS.map((x) => [x, `/${x}/courses/${slug}`])), "x-default": `/uz/courses/${slug}` },
    },
    openGraph: { title: data.course.name, description: data.course.short_desc, url: `/${l}/courses/${slug}` },
  }
}

export default async function CoursePage({ params }: PageProps<"/[lang]/courses/[slug]">) {
  const { lang, slug } = await params
  if (!isLang(lang)) notFound()
  const t = getContent(lang)
  const data = await getCourse(slug)
  if (!data) notFound()
  const { course, modules, groups } = data
  const ld = {
    "@context": "https://schema.org",
    "@type": "Course",
    name: course.name,
    description: course.short_desc || course.name,
    url: `${SITE_URL}/${lang}/courses/${course.slug}`,
    inLanguage: lang,
    educationalLevel: course.level,
    provider: { "@type": "EducationalOrganization", "@id": `${SITE_URL}/#org`, name: "IT Park", url: `${SITE_URL}/${lang}` },
    offers: { "@type": "Offer", price: course.price, priceCurrency: "UZS", category: "Paid" },
    ...(groups.length > 0 && {
      hasCourseInstance: groups.map((g) => ({
        "@type": "CourseInstance",
        courseMode: "onsite",
        startDate: g.start_date,
        instructor: { "@type": "Person", name: g.teacher_name },
      })),
    }),
  }

  return (
    <main>
      <JsonLd data={ld} />
      <section className="bg-brand-800 text-white dark:bg-brand-900">
        <div className="mx-auto max-w-6xl px-4 py-14 sm:px-6">
          <Link href={`/${lang}#courses`} className="text-sm font-medium text-white/90 underline-offset-2 hover:underline">
            ← {t.course.back}
          </Link>
          <p className="mt-6 text-sm font-medium text-brand-200">
            {t.levels[course.level]}, {t.courses.lessons(course.total_lessons)}
          </p>
          <h1 className="mt-2 text-4xl font-bold tracking-tight md:text-5xl">{course.name}</h1>
          <p className="mt-4 max-w-2xl text-lg text-white/90">{course.short_desc}</p>
        </div>
      </section>

      <div className="mx-auto grid max-w-6xl gap-12 px-4 py-12 sm:px-6 lg:grid-cols-[1fr_380px]">
        <div>
          {course.description && <p className="whitespace-pre-line muted">{course.description}</p>}

          {modules.length > 0 && (
            <>
              <h2 className="mt-10 text-2xl font-bold">{t.course.syllabus}</h2>
              <ol className="mt-6 grid gap-4">
                {modules.map((m) => (
                  <li key={m.position} className="rounded-2xl border border-brand/15 p-5 dark:border-white/10 dark:bg-white/5">
                    <div className="flex items-center gap-3 font-semibold">
                      <span className="flex size-8 items-center justify-center rounded-full bg-brand-700 text-sm text-white">{m.position}</span>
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
            <p className="mt-4 muted">{t.course.noGroups}</p>
          ) : (
            <div className="mt-6 grid gap-4 sm:grid-cols-2">
              {groups.map((g) => (
                <div key={g.id} className="rounded-2xl border border-brand/15 p-5 dark:border-white/10 dark:bg-white/5">
                  <div className="flex items-center justify-between">
                    <span className="font-semibold">{g.name}</span>
                    <span
                      className={
                        g.seats_left > 0
                          ? "rounded-full bg-brand-50 px-2.5 py-0.5 text-sm text-brand-800 dark:bg-brand-900 dark:text-brand-200"
                          : "text-sm text-red-700 dark:text-red-300"
                      }
                    >
                      {t.course.seats(g.seats_left)}
                    </span>
                  </div>
                  <div className="mt-3 text-sm muted">
                    <div>
                      {t.course.start}: {fmtDate(t, g.start_date)}
                    </div>
                    <div>
                      {g.week_days.map((d) => t.days[d]).join(", ")}, {g.start_time.slice(0, 5)}–{g.end_time.slice(0, 5)}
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

        <aside id="apply" className="h-fit scroll-mt-24 rounded-3xl border-2 border-brand/30 p-6 shadow-xl shadow-brand/10 lg:sticky lg:top-24 dark:bg-white/5">
          <div className="text-3xl font-bold text-brand-800 dark:text-brand-300">{money(lang, course.price)}</div>
          <div className="text-sm muted">{t.courses.perMonth}</div>
          <div className="mt-6">
            <LeadForm t={t.form} lang={lang} courseId={course.id} />
          </div>
        </aside>
      </div>
    </main>
  )
}
