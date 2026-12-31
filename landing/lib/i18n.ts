// Til yordamchilari. Matnlarning o'zi — content/{uz,ru,en}.ts da.
import type { Content } from "@/content"

export const LANGS = ["uz", "ru", "en"] as const
export type Lang = (typeof LANGS)[number]
export const isLang = (s: string): s is Lang => (LANGS as readonly string[]).includes(s)

/** Saytning ommaviy manzili (sitemap, canonical, OpenGraph). Production'da SITE_URL ni bering. */
export const SITE_URL = (process.env.SITE_URL ?? "http://localhost:3000").replace(/\/$/, "")

/** "2027-01-11" → "11-yanvar" / "11 января" / "January 11" */
export function fmtDate(t: Content, iso: string) {
  const [, m, d] = iso.split("-").map(Number)
  return t.date(d, t.months[m - 1])
}

export const money = (lang: Lang, n: number) =>
  `${new Intl.NumberFormat(lang === "en" ? "en-US" : "ru-RU").format(n)} ${lang === "en" ? "UZS" : lang === "ru" ? "сум" : "so'm"}`
