import type { Content } from "@/content"
import type { Teacher } from "@/lib/api"

export function Teachers({ t, teachers }: { t: Content["teachers"]; teachers: Teacher[] }) {
  if (teachers.length === 0) return null
  return (
    <section id="teachers" aria-labelledby="teachers-title" className="band scroll-mt-20">
      <div className="mx-auto max-w-6xl px-4 py-16 sm:px-6 md:py-20">
        <h2 id="teachers-title" className="text-3xl font-bold tracking-tight md:text-4xl">
          {t.title}
        </h2>
        <ul className="mt-8 grid gap-x-8 gap-y-6 sm:grid-cols-2 lg:grid-cols-3">
          {teachers.map((tc) => (
            <li key={tc.id} className="flex gap-4">
              <span
                aria-hidden
                className="flex size-14 shrink-0 items-center justify-center rounded-2xl bg-brand-700 text-lg font-bold text-white"
              >
                {tc.full_name
                  .split(/\s+/)
                  .map((s) => s[0])
                  .slice(0, 2)
                  .join("")}
              </span>
              <div>
                <div className="font-semibold">{tc.full_name}</div>
                {tc.bio && <p className="muted mt-1 text-sm">{tc.bio}</p>}
              </div>
            </li>
          ))}
        </ul>
      </div>
    </section>
  )
}
