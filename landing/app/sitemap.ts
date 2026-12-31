import type { MetadataRoute } from "next"

import { getCourses } from "@/lib/api"
import { LANGS, SITE_URL } from "@/lib/i18n"

export const revalidate = 3600

/** Har bir sahifa uch tilda, hreflang alternates bilan */
export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  const courses = await getCourses()
  const entry = (path: string, priority: number): MetadataRoute.Sitemap =>
    LANGS.map((l) => ({
      url: `${SITE_URL}/${l}${path}`,
      lastModified: new Date(),
      changeFrequency: "weekly",
      priority,
      alternates: { languages: Object.fromEntries(LANGS.map((x) => [x, `${SITE_URL}/${x}${path}`])) },
    }))
  return [...entry("", 1), ...courses.flatMap((c) => entry(`/courses/${c.slug}`, 0.8))]
}
