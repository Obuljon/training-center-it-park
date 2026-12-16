import type { Content } from "@/content"
import type { Course } from "@/lib/api"
import type { Lang } from "@/lib/i18n"

import { CourseExplorer } from "./course-explorer"

export function Courses({ lang, t, courses }: { lang: Lang; t: Content["courses"]; courses: Course[] }) {
  return (
    <section id="courses" aria-labelledby="courses-title" className="band scroll-mt-20">
      <div className="mx-auto max-w-6xl px-4 py-16 sm:px-6 md:py-20">
        <h2 id="courses-title" className="text-3xl font-bold tracking-tight md:text-4xl">
          {t.title}
        </h2>
        <p className="muted mt-3 text-lg">{t.lead}</p>
        <div className="mt-8">
          {courses.length === 0 ? <p className="muted">{t.empty}</p> : <CourseExplorer lang={lang} courses={courses} />}
        </div>
      </div>
    </section>
  )
}
