"use client"

import Link from "next/link"
import { useId, useMemo, useState } from "react"

import { getContent } from "@/content"
import type { Course, Level } from "@/lib/api"
import { money, type Lang } from "@/lib/i18n"

import { CourseDeck } from "./course-deck"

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
        <div className="mt-10">
          <CourseDeck lang={lang} courses={shown} />
        </div>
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
