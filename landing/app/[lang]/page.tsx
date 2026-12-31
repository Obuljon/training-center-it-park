import { notFound } from "next/navigation"

import { JsonLd } from "@/components/json-ld"
import { About } from "@/components/sections/about"
import { Apply } from "@/components/sections/apply"
import { Courses } from "@/components/sections/courses"
import { Faq } from "@/components/sections/faq"
import { Groups } from "@/components/sections/groups"
import { Hero } from "@/components/sections/hero"
import { Numbers } from "@/components/sections/numbers"
import { Process } from "@/components/sections/process"
import { Teachers } from "@/components/sections/teachers"
import { getContent } from "@/content"
import { getCourses, getFaq, getStats, getTeachers, getUpcomingGroups } from "@/lib/api"
import { SITE_URL, isLang } from "@/lib/i18n"

export const revalidate = 300

export default async function Home({ params }: PageProps<"/[lang]">) {
  const { lang } = await params
  if (!isLang(lang)) notFound()
  const t = getContent(lang)
  const [courses, teachers, groups, stats, faq] = await Promise.all([
    getCourses(),
    getTeachers(),
    getUpcomingGroups(),
    getStats(),
    getFaq(lang),
  ])

  const courseLd = {
    "@context": "https://schema.org",
    "@type": "ItemList",
    itemListElement: courses.map((c, i) => ({
      "@type": "ListItem",
      position: i + 1,
      item: {
        "@type": "Course",
        name: c.name,
        description: c.short_desc || c.name,
        url: `${SITE_URL}/${lang}/courses/${c.slug}`,
        inLanguage: lang,
        educationalLevel: c.level,
        provider: { "@id": `${SITE_URL}/#org` },
        offers: { "@type": "Offer", price: c.price, priceCurrency: "UZS", category: "Paid" },
      },
    })),
  }
  const faqLd = faq.length > 0 && {
    "@context": "https://schema.org",
    "@type": "FAQPage",
    mainEntity: faq.map((f) => ({ "@type": "Question", name: f.question, acceptedAnswer: { "@type": "Answer", text: f.answer } })),
  }

  return (
    <main>
      <Hero lang={lang} t={t} courses={courses} />
      <About t={t.about} />
      <Numbers t={t.numbers} stats={stats} />
      <Courses lang={lang} t={t.courses} courses={courses} />
      <Groups lang={lang} t={t} groups={groups} />
      <Teachers t={t.teachers} teachers={teachers} />
      <Process t={t.process} />
      <Faq t={t.faq} items={faq} />
      <Apply lang={lang} t={t} courses={courses} />
      {courses.length > 0 && <JsonLd data={courseLd} />}
      {faqLd && <JsonLd data={faqLd} />}
    </main>
  )
}
