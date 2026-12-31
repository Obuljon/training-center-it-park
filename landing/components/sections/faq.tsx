import type { Content } from "@/content"
import type { Faq as FaqItem } from "@/lib/api"

/** Accordion — <details>, JS'siz va klaviatura bilan ishlaydi. Ma'lumot paneldan tahrirlanadi. */
export function Faq({ t, items }: { t: Content["faq"]; items: FaqItem[] }) {
  if (items.length === 0) return null
  return (
    <section id="faq" aria-labelledby="faq-title" className="band scroll-mt-20">
      <div className="mx-auto max-w-3xl px-4 py-16 sm:px-6 md:py-20">
        <h2 id="faq-title" className="text-3xl font-bold tracking-tight md:text-4xl">
          {t.title}
        </h2>
        <div className="mt-8 divide-y divide-ink/12 border-y border-ink/12 dark:divide-white/15 dark:border-white/15">
          {items.map((f) => (
            <details key={f.id} className="group">
              <summary className="flex cursor-pointer list-none items-center justify-between gap-4 py-5 text-lg font-semibold [&::-webkit-details-marker]:hidden">
                {f.question}
                <svg
                  aria-hidden
                  viewBox="0 0 24 24"
                  className="size-5 shrink-0 text-brand-700 transition-transform group-open:rotate-45 dark:text-brand-300"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="2.5"
                >
                  <path d="M12 5v14M5 12h14" strokeLinecap="round" />
                </svg>
              </summary>
              <p className="muted pb-5 whitespace-pre-line">{f.answer}</p>
            </details>
          ))}
        </div>
        <p className="muted mt-6">{t.more}</p>
      </div>
    </section>
  )
}
