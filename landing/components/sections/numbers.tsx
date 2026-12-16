import type { Content } from "@/content"
import type { Stats } from "@/lib/api"

/** Faqat API'dan keladigan haqiqiy raqamlar. Ma'lumot yo'q bo'lsa bo'lim ko'rsatilmaydi. */
export function Numbers({ t, stats }: { t: Content["numbers"]; stats: Stats | null }) {
  if (!stats || stats.courses === 0) return null
  const items: [number, string][] = [
    [stats.courses, t.courses],
    [stats.active_groups, t.activeGroups],
    [stats.open_groups, t.openGroups],
    [stats.teachers, t.teachers],
  ]
  return (
    <section aria-labelledby="numbers-title" className="band">
      <div className="mx-auto max-w-6xl px-4 py-12 sm:px-6">
        <h2 id="numbers-title" className="text-xl font-semibold">
          {t.title}
        </h2>
        <dl className="mt-6 grid grid-cols-2 gap-6 md:grid-cols-4">
          {items.map(([n, label]) => (
            <div key={label} className="flex flex-col-reverse gap-1">
              <dt className="muted">{label}</dt>
              <dd className="text-5xl font-bold tracking-tight text-brand-800 tabular-nums dark:text-brand-300">{n}</dd>
            </div>
          ))}
        </dl>
        <p className="muted mt-6 text-sm">{t.note}</p>
      </div>
    </section>
  )
}
