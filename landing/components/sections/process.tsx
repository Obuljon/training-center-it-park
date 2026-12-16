import type { Content } from "@/content"

/** O'qish jarayoni — haqiqiy ketma-ketlik, shuning uchun raqamlangan. Oxirgi qadam (ota-ona nazorati) ajratilgan. */
export function Process({ t }: { t: Content["process"] }) {
  const last = t.steps.length - 1
  return (
    <section id="process" aria-labelledby="process-title" className="band scroll-mt-20">
      <div className="mx-auto max-w-6xl px-4 py-16 sm:px-6 md:py-20">
        <h2 id="process-title" className="text-3xl font-bold tracking-tight md:text-4xl">
          {t.title}
        </h2>
        <ol className="mt-10 grid gap-6 lg:grid-cols-5 lg:gap-4">
          {t.steps.map(([title, text], i) => (
            <li
              key={title}
              className={
                i === last
                  ? "relative rounded-2xl bg-brand-800 p-5 text-white lg:-my-3 lg:py-8 dark:bg-brand-700"
                  : "relative border-l-2 border-brand-500 pl-5 lg:border-t-2 lg:border-l-0 lg:pt-5 lg:pl-0"
              }
            >
              <span
                aria-hidden
                className={`text-sm font-bold tabular-nums ${i === last ? "text-brand-200" : "text-brand-800 dark:text-brand-300"}`}
              >
                {String(i + 1).padStart(2, "0")}
              </span>
              <h3 className="mt-1 text-lg font-semibold">{title}</h3>
              <p className={`mt-2 text-sm ${i === last ? "text-white/90" : "muted"}`}>{text}</p>
            </li>
          ))}
        </ol>
        <p className="mt-10 max-w-3xl rounded-2xl border-l-4 border-brand-500 bg-white/60 py-3 pr-4 pl-5 dark:bg-white/5">{t.highlight}</p>
      </div>
    </section>
  )
}
