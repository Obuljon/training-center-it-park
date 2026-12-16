"use client"

import type { Content } from "@/content"

import type { Challenge } from "./use-captcha"

/** Rasm + yangilash tugmasi + javob maydoni (forma va chat formasi uchun umumiy) */
export function CaptchaField({
  t,
  id,
  challenge,
  answer,
  setAnswer,
  refresh,
  error,
  compact,
}: {
  t: Content["form"]
  id: string
  challenge: Challenge | null
  answer: string
  setAnswer: (v: string) => void
  refresh: () => void
  error?: string
  compact?: boolean
}) {
  const h = compact ? "h-10" : "h-12"
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-sm font-medium">
        {t.captcha}
      </label>
      <div className="flex items-center gap-2">
        {challenge ? (
          // eslint-disable-next-line @next/next/no-img-element
          <img
            src={challenge.image}
            alt={t.captchaImg}
            width={240}
            height={90}
            className={`${h} w-28 shrink-0 rounded-lg border border-ink/15 bg-white object-cover`}
          />
        ) : (
          <div className={`${h} w-28 shrink-0 animate-pulse rounded-lg bg-ink/10 dark:bg-white/10`} />
        )}
        <button
          type="button"
          onClick={refresh}
          aria-label={t.refresh}
          title={t.refresh}
          className={`flex ${compact ? "size-10" : "size-12"} shrink-0 items-center justify-center rounded-xl border border-ink/20 hover:bg-brand-50 dark:border-white/20 dark:hover:bg-white/10`}
        >
          <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2">
            <path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </button>
        <input
          id={id}
          value={answer}
          onChange={(e) => setAnswer(e.target.value)}
          required
          maxLength={challenge?.length ?? 5}
          aria-invalid={!!error}
          aria-describedby={error ? `${id}-err` : undefined}
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          className={`field min-w-0 font-mono tracking-widest ${compact ? "py-2" : ""} ${error ? "border-red-600" : ""}`}
        />
      </div>
      {error && (
        <p id={`${id}-err`} className="text-sm text-red-700 dark:text-red-300">
          {error}
        </p>
      )}
    </div>
  )
}
