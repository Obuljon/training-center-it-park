"use client"

import Link from "next/link"
import { useId, useMemo, useState } from "react"

import { getContent } from "@/content"
import type { Course, Level } from "@/lib/api"
import { fmtDate, money, type Lang } from "@/lib/i18n"

const LEVELS: Level[] = ["beginner", "intermediate", "advanced"]

/** Kurslar ro'yxati: daraja va oylik narx bo'yicha filtr (client tomonda, ma'lumot ISR'dan) */
export function CourseExplorer({ lang, courses }: { lang: Lang; courses: Course[] }) {
  const t = getContent(lang)
  const uid = useId()
  const prices = courses.map((c) => c.price)
  const minP = Math.min(...prices)
  const maxP = Math.max(...prices)
  const step = Math.max(10_000, Math.round((maxP - minP) / 20 / 10_000) * 10_000)
  const [level, setLevel] = useState<Level | "all">("all")
  const [limit, setLimit] = useState(maxP)

  const present = LEVELS.filter((l) => courses.some((c) => c.level === l))
  const shown = useMemo(
    () => courses.filter((c) => (level === "all" || c.level === level) && c.price <= limit),
    [courses, level, limit],
  )
  const filtered = level !== "all" || limit < maxP

  return (
    <div>
      <div role="group" aria-label={t.courses.filters} className="flex flex-col gap-5 md:flex-row md:items-end md:justify-between">
        {present.length > 1 && (
          <div className="flex flex-col gap-2">
            <span id={`${uid}-lvl`} className="text-sm font-medium">
              {t.courses.level}
            </span>
            <div role="group" aria-labelledby={`${uid}-lvl`} className="flex flex-wrap gap-2">
              {(["all", ...present] as const).map((l) => (
                <button
                  key={l}
                  type="button"
                  aria-pressed={level === l}
                  onClick={() => setLevel(l)}
                  className={
                    level === l
                      ? "rounded-full bg-brand-700 px-4 py-2 text-sm font-semibold text-white"
                      : "rounded-full border border-ink/20 px-4 py-2 text-sm font-medium hover:border-brand-700 dark:border-white/25"
                  }
                >
                  {l === "all" ? t.courses.allLevels : t.levels[l]}
                </button>
              ))}
            </div>
          </div>
        )}
        {maxP > minP && (
          <div className="flex flex-col gap-2 md:w-72">
            <label htmlFor={`${uid}-price`} className="flex justify-between gap-3 text-sm font-medium">
              <span>{t.courses.price}</span>
              <span className="text-brand-800 tabular-nums dark:text-brand-300">{t.courses.upTo(money(lang, limit))}</span>
            </label>
            <input
              id={`${uid}-price`}
              type="range"
              min={minP}
              max={maxP}
              step={step}
              value={limit}
              onChange={(e) => setLimit(Number(e.target.value) >= maxP - step / 2 ? maxP : Number(e.target.value))}
              aria-valuetext={t.courses.upTo(money(lang, limit))}
              className="w-full accent-brand-700"
            />
          </div>
        )}
      </div>

      <p aria-live="polite" className="sr-only">
        {shown.length}
      </p>

      {shown.length === 0 ? (
        <div className="mt-8 flex flex-wrap items-center gap-4">
          <p className="muted">{t.courses.noMatch}</p>
          <button
            type="button"
            className="btn-secondary px-4 py-2 text-sm"
            onClick={() => {
              setLevel("all")
              setLimit(maxP)
            }}
          >
            {t.courses.reset}
          </button>
        </div>
      ) : (
        <ul className="mt-8 grid gap-5 md:grid-cols-2 lg:grid-cols-3">
          {shown.map((c) => (
            <li key={c.id}>
              <Link
                href={`/${lang}/courses/${c.slug}`}
                className="group flex h-full flex-col rounded-2xl border border-ink/12 bg-white p-6 transition-colors hover:border-brand-700 dark:border-white/15 dark:bg-white/[0.03] dark:hover:border-brand-300"
              >
                <div className="flex items-center justify-between gap-3 text-sm">
                  <span className="font-medium text-brand-800 dark:text-brand-300">{t.levels[c.level]}</span>
                  <span className="muted">{t.courses.lessons(c.total_lessons)}</span>
                </div>
                <h3 className="mt-3 text-xl font-semibold tracking-tight group-hover:text-brand-800 dark:group-hover:text-white">{c.name}</h3>
                <p className="muted mt-2 flex-1">{c.short_desc}</p>
                <div className="mt-6 flex items-end justify-between gap-3 border-t border-ink/10 pt-4 dark:border-white/10">
                  <div>
                    <div className="text-lg font-bold tabular-nums">{money(lang, c.price)}</div>
                    <div className="muted text-xs">{t.courses.perMonth}</div>
                  </div>
                  {c.next_start && <div className="text-sm font-medium text-brand-800 dark:text-brand-300">{t.courses.start(fmtDate(t, c.next_start))}</div>}
                </div>
                <span className="sr-only">{t.courses.more}</span>
              </Link>
            </li>
          ))}
        </ul>
      )}
      {filtered && shown.length > 0 && (
        <button
          type="button"
          className="mt-6 text-sm font-medium text-brand-800 underline underline-offset-2 dark:text-brand-300"
          onClick={() => {
            setLevel("all")
            setLimit(maxP)
          }}
        >
          {t.courses.reset}
        </button>
      )}
    </div>
  )
}
