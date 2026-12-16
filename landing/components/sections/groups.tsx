import Link from "next/link"

import type { Content } from "@/content"
import type { UpcomingGroup } from "@/lib/api"
import { fmtDate, type Lang } from "@/lib/i18n"

export function Groups({ lang, t, groups }: { lang: Lang; t: Content; groups: UpcomingGroup[] }) {
  const g = t.groups
  return (
    <section id="groups" aria-labelledby="groups-title" className="band scroll-mt-20">
      <div className="mx-auto max-w-6xl px-4 py-16 sm:px-6 md:py-20">
        <h2 id="groups-title" className="text-3xl font-bold tracking-tight md:text-4xl">
          {g.title}
        </h2>
        <p className="muted mt-3 text-lg">{g.lead}</p>
        {groups.length === 0 ? (
          <p className="muted mt-8">{g.empty}</p>
        ) : (
          <>
          {/* Mobil: kartochkalar */}
          <ul className="mt-8 flex flex-col gap-3 md:hidden">
            {groups.map((r) => (
              <li key={r.id} className="rounded-2xl border border-ink/12 bg-white p-4 dark:border-white/15 dark:bg-white/[0.03]">
                <Link href={`/${lang}/courses/${r.course_slug}`} className="font-semibold hover:underline">
                  {r.course_name}
                </Link>
                <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
                  <dt className="muted">{g.start}</dt>
                  <dd className="tabular-nums">{fmtDate(t, r.start_date)}</dd>
                  <dt className="muted">{g.schedule}</dt>
                  <dd>
                    {r.week_days.map((d) => t.days[d]).join(", ")}, <span className="tabular-nums">{r.start_time.slice(0, 5)}–{r.end_time.slice(0, 5)}</span>
                  </dd>
                  <dt className="muted">{g.seats}</dt>
                  <dd className={r.seats_left > 0 ? "font-semibold text-brand-800 dark:text-brand-300" : "font-semibold text-red-700 dark:text-red-300"}>
                    {g.seatsLeft(r.seats_left)}
                  </dd>
                </dl>
                {r.seats_left > 0 && (
                  <Link href={`/${lang}/courses/${r.course_slug}#apply`} className="btn-secondary mt-4 w-full py-2 text-sm">
                    {g.apply}
                  </Link>
                )}
              </li>
            ))}
          </ul>
          <div className="relative mt-8 hidden overflow-x-auto rounded-2xl border border-ink/12 md:block dark:border-white/15">
            <table className="w-full text-left">
              <thead className="bg-brand-50 text-sm dark:bg-white/5">
                <tr>
                  <th scope="col" className="px-5 py-3 font-semibold">{g.course}</th>
                  <th scope="col" className="px-5 py-3 font-semibold">{g.start}</th>
                  <th scope="col" className="px-5 py-3 font-semibold">{g.schedule}</th>
                  <th scope="col" className="px-5 py-3 font-semibold">{g.seats}</th>
                  <th scope="col" className="px-5 py-3"><span className="sr-only">{g.apply}</span></th>
                </tr>
              </thead>
              <tbody className="divide-y divide-ink/10 dark:divide-white/10">
                {groups.map((r) => (
                  <tr key={r.id}>
                    <th scope="row" className="px-5 py-4 font-semibold">
                      <Link href={`/${lang}/courses/${r.course_slug}`} className="hover:text-brand-800 hover:underline dark:hover:text-white">
                        {r.course_name}
                      </Link>
                    </th>
                    <td className="px-5 py-4 tabular-nums">{fmtDate(t, r.start_date)}</td>
                    <td className="px-5 py-4">
                      {r.week_days.map((d) => t.days[d]).join(", ")}{" "}
                      <span className="tabular-nums">
                        {r.start_time.slice(0, 5)}–{r.end_time.slice(0, 5)}
                      </span>
                    </td>
                    <td className="px-5 py-4">
                      <span
                        className={
                          r.seats_left > 0
                            ? "font-semibold text-brand-800 tabular-nums dark:text-brand-300"
                            : "font-semibold text-red-700 dark:text-red-300"
                        }
                      >
                        {g.seatsLeft(r.seats_left)}
                      </span>
                    </td>
                    <td className="px-5 py-4 text-right">
                      {r.seats_left > 0 && (
                        <Link href={`/${lang}/courses/${r.course_slug}#apply`} className="btn-secondary px-3 py-1.5 text-sm">
                          {g.apply}
                        </Link>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          </>
        )}
      </div>
    </section>
  )
}
