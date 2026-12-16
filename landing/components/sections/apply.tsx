import type { Content } from "@/content"
import type { Course } from "@/lib/api"
import type { Lang } from "@/lib/i18n"

import { LeadForm } from "../lead-form"

export function Apply({ lang, t, courses }: { lang: Lang; t: Content; courses: Course[] }) {
  return (
    <section id="apply" aria-labelledby="apply-title" className="scroll-mt-20 bg-brand-800 text-white dark:bg-brand-900">
      <div className="mx-auto grid max-w-6xl gap-10 px-4 py-16 sm:px-6 md:grid-cols-2 md:py-20">
        <div>
          <h2 id="apply-title" className="text-3xl font-bold tracking-tight md:text-4xl">
            {t.apply.title}
          </h2>
          <p className="mt-4 max-w-md text-lg text-white/90">{t.apply.text}</p>
        </div>
        <div className="rounded-2xl bg-white p-6 text-ink dark:bg-brand-950 dark:text-brand-50">
          <LeadForm t={t.form} lang={lang} courses={courses.map((c) => ({ id: c.id, name: c.name }))} />
        </div>
      </div>
    </section>
  )
}
