import type { Content } from "@/content"
import type { Course } from "@/lib/api"
import { money, type Lang } from "@/lib/i18n"

/** Joylashuv (% bo'yicha), harakat tezligi va kechikish: bir-biriga o'xshamasin */
const SPOTS = [
  { left: "46%", top: "4%", dur: 9, delay: 0 },
  { left: "74%", top: "3%", dur: 11, delay: -3 },
  { left: "46%", top: "84%", dur: 12, delay: -8 },
  { left: "68%", top: "87%", dur: 9, delay: -5 },
  { left: "2%", top: "88%", dur: 11, delay: -4 },
]

/**
 * Hero orqasida suzib yuradigan kurs kartalari (haqiqiy kurslar: nomi, daraja, narx).
 * Bezak: ekran o'qigichlar uchun yashirin, telefonda ko'rsatilmaydi, harakat kamaytirilganda to'xtaydi.
 */
export function HeroFloaters({ lang, t, courses }: { lang: Lang; t: Content; courses: Course[] }) {
  const items = courses.slice(0, SPOTS.length)
  return (
    <div aria-hidden className="pointer-events-none absolute inset-0 hidden overflow-hidden lg:block">
      {items.map((c, i) => {
        const s = SPOTS[i]
        return (
          <div
            key={c.id}
            className="absolute animate-float"
            style={{ left: s.left, top: s.top, animationDuration: `${s.dur}s`, animationDelay: `${s.delay}s` }}
          >
            <div className="flex max-w-60 items-center gap-3 rounded-2xl border border-white/25 bg-brand-950/35 px-4 py-3 shadow-lg shadow-black/20 backdrop-blur-md">
              <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-brand-400 text-sm font-bold text-ink">
                {c.name.trim().charAt(0).toUpperCase()}
              </span>
              <span className="flex min-w-0 flex-col">
                <span className="truncate text-sm font-semibold text-white">{c.name}</span>
                <span className="truncate text-xs text-white/85">
                  {t.levels[c.level]} · {money(lang, c.price)}
                </span>
              </span>
            </div>
          </div>
        )
      })}
    </div>
  )
}
