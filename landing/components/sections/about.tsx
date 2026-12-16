import type { Content } from "@/content"

/** IT Park haqida — faqat SOURCES.md dagi tasdiqlangan faktlar, manbasi bilan */
export function About({ t }: { t: Content["about"] }) {
  return (
    <section id="about" aria-labelledby="about-title" className="band scroll-mt-20">
      <div className="mx-auto max-w-6xl px-4 py-16 sm:px-6 md:py-20">
        <div className="grid gap-10 lg:grid-cols-[1.2fr_1fr]">
          <div>
            <h2 id="about-title" className="text-3xl font-bold tracking-tight md:text-4xl">
              {t.title}
            </h2>
            <p className="muted mt-4 max-w-2xl text-lg">{t.lead}</p>
            <h3 className="mt-8 font-semibold">{t.prioritiesTitle}</h3>
            <ul className="mt-3 flex flex-col gap-2">
              {t.priorities.map((p) => (
                <li key={p} className="flex gap-3">
                  <span aria-hidden className="mt-2 size-2 shrink-0 rounded-sm bg-brand-500" />
                  <span>{p}</span>
                </li>
              ))}
            </ul>
          </div>
          <div>
            <dl className="grid grid-cols-2 gap-px overflow-hidden rounded-2xl border border-brand-700/20 bg-brand-700/20 dark:border-white/15 dark:bg-white/15">
              {t.facts.map(([value, label]) => (
                <div key={label} className="flex flex-col-reverse bg-white p-5 dark:bg-brand-950">
                  <dt className="muted text-sm">{label}</dt>
                  <dd className="text-3xl font-bold tracking-tight text-brand-800 dark:text-brand-300">{value}</dd>
                </div>
              ))}
            </dl>
            <p className="muted mt-3 text-xs">
              <a
                href="https://gov.uz/en/digital/activity_page/it-park-uzbekistan"
                className="underline underline-offset-2 hover:text-brand-800 dark:hover:text-white"
                rel="noopener"
              >
                {t.source}
              </a>
            </p>
          </div>
        </div>

        <h3 className="mt-16 text-2xl font-bold tracking-tight">{t.whyTitle}</h3>
        <ul className="mt-6 grid gap-8 md:grid-cols-3">
          {t.why.map(([title, text]) => (
            <li key={title} className="border-t-4 border-brand-500 pt-4">
              <h4 className="text-lg font-semibold">{title}</h4>
              <p className="muted mt-2">{text}</p>
            </li>
          ))}
        </ul>
      </div>
    </section>
  )
}
