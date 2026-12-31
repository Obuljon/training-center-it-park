import type { Content } from "@/content"
import type { Teacher } from "@/lib/api"

const MIN_CARDS = 6

function initials(name: string) {
  return name
    .split(/\s+/)
    .map((s) => s[0])
    .slice(0, 2)
    .join("")
}

function Card({ tc, role }: { tc: Teacher; role: string }) {
  return (
    <li className="w-64 shrink-0 rounded-3xl border border-ink/10 bg-white p-5 shadow-sm transition duration-300 hover:-translate-y-1 hover:shadow-xl hover:shadow-brand-700/15 sm:w-72 dark:border-white/15 dark:bg-white/[0.04]">
      <div className="relative mx-auto size-32 overflow-hidden rounded-full bg-linear-to-br from-brand-500 to-brand-800 ring-4 ring-brand-100 dark:ring-white/15">
        {tc.photo_url ? (
          // eslint-disable-next-line @next/next/no-img-element
          <img src={tc.photo_url} alt="" loading="lazy" className="size-full object-cover" />
        ) : (
          <span aria-hidden className="flex size-full items-center justify-center text-4xl font-bold text-white">
            {initials(tc.full_name)}
          </span>
        )}
      </div>
      <div className="mt-4 text-center">
        <p className="text-xs font-semibold tracking-wide text-brand-800 uppercase dark:text-brand-300">{role}</p>
        <h3 className="mt-1 text-lg font-semibold">{tc.full_name}</h3>
        {tc.bio && <p className="muted mt-2 line-clamp-2 text-sm">{tc.bio}</p>}
      </div>
    </li>
  )
}

/**
 * Mentorlar tasmasi: kartalar o'ngdan chapga sekin suzib o'tadi, tugamaydi (ikki nusxa, -50% siljish).
 * Ro'yxat qisqa bo'lsa, tasma bo'sh qolmasligi uchun takrorlanadi. Ustiga borilsa to'xtaydi.
 */
export function Teachers({ t, teachers }: { t: Content["teachers"]; teachers: Teacher[] }) {
  if (teachers.length === 0) return null
  const reps = Math.max(1, Math.ceil(MIN_CARDS / teachers.length))
  const set = Array.from({ length: reps }, () => teachers).flat()
  // Har bir kartaga ~8 soniya: ko'p bo'lsa ham bir xil, sekin tezlik
  const duration = `${set.length * 8}s`
  return (
    <section id="teachers" aria-labelledby="teachers-title" className="band scroll-mt-20 overflow-hidden">
      <div className="mx-auto max-w-6xl px-4 pt-16 sm:px-6 md:pt-20">
        <h2 id="teachers-title" className="text-3xl font-bold tracking-tight md:text-4xl">
          {t.title}
        </h2>
        <p className="muted mt-3 text-lg">{t.lead}</p>
      </div>
      <div
        className="marquee mt-5 flow-root pb-16 [mask-image:linear-gradient(to_right,transparent,black_8%,black_92%,transparent)] md:pb-20"
        tabIndex={0}
        role="region"
        aria-label={t.title}
      >
        <div className="marquee-track mt-5 flex w-max animate-marquee gap-6 pr-6" style={{ animationDuration: duration }}>
          <ul className="flex gap-6">
            {set.map((tc, i) => (
              <Card key={`${tc.id}-${i}`} tc={tc} role={t.role} />
            ))}
          </ul>
          <ul aria-hidden="true" className="flex gap-6">
            {set.map((tc, i) => (
              <Card key={`d-${tc.id}-${i}`} tc={tc} role={t.role} />
            ))}
          </ul>
        </div>
      </div>
    </section>
  )
}
