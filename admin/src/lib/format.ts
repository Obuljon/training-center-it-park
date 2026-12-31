import { useI18n } from "@/i18n"

export const hhmm = (t: string) => t.slice(0, 5)

/** Tilga bog'liq formatlash: sana, pul, hafta kunlari */
export function useFmt() {
  const { t, lang } = useI18n()
  const date = (d: string) => {
    const [y, m, day] = d.slice(0, 10).split("-").map(Number)
    return t.formatDate(day, t.months[m - 1], y)
  }
  const dateTime = (d: string) => {
    const dt = new Date(d)
    const pad = (n: number) => String(n).padStart(2, "0")
    return `${t.formatDate(dt.getDate(), t.months[dt.getMonth()], dt.getFullYear())} ${pad(dt.getHours())}:${pad(dt.getMinutes())}`
  }
  const money = (n: number) => `${new Intl.NumberFormat(lang === "en" ? "en-US" : "ru-RU").format(n)} ${t.common.sum}`
  const weekDays = (days: number[]) => days.map((d) => t.weekDays.short[d - 1] ?? d).join(", ")
  return { date, dateTime, money, weekDays, hhmm }
}
