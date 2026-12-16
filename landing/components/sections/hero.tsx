import Link from "next/link"

import type { Content } from "@/content"
import type { Lang } from "@/lib/i18n"

/** Hero naqshi: belgi shakllaridan (kvadratlar to'ri) olingan yengil SVG */
function Pattern() {
  return (
    <svg aria-hidden className="pointer-events-none absolute inset-0 size-full text-white" preserveAspectRatio="xMidYMid slice">
      <defs>
        <pattern id="hero-grid" width="56" height="56" patternUnits="userSpaceOnUse">
          <rect x="6" y="6" width="20" height="20" rx="4" fill="currentColor" opacity="0.06" />
          <rect x="30" y="6" width="20" height="20" rx="4" fill="none" stroke="currentColor" strokeOpacity="0.08" />
          <rect x="6" y="30" width="20" height="20" rx="4" fill="none" stroke="currentColor" strokeOpacity="0.08" />
          <rect x="30" y="30" width="20" height="20" rx="4" fill="currentColor" opacity="0.03" />
        </pattern>
        <linearGradient id="hero-fade" x1="0" x2="1">
          <stop offset="0" stopColor="white" stopOpacity="0" />
          <stop offset="1" stopColor="white" stopOpacity="1" />
        </linearGradient>
        <mask id="hero-mask">
          <rect width="100%" height="100%" fill="url(#hero-fade)" />
        </mask>
      </defs>
      <rect width="100%" height="100%" fill="url(#hero-grid)" mask="url(#hero-mask)" />
    </svg>
  )
}

/** Ota-onaga boradigan Telegram xabari namunasi — tizimning o'ziga xos jihati */
function NotifyPreview({ t }: { t: Content["hero"] }) {
  const bars = [6, 12, 18, 10, 22, 14, 8, 16, 20, 11, 7, 15, 19, 9, 13, 17, 6, 12, 18, 10, 8]
  return (
    <figure className="relative mx-auto w-full max-w-sm">
      <div className="rounded-3xl bg-white p-4 text-ink shadow-2xl shadow-black/25 dark:bg-brand-950 dark:text-brand-50">
        <div className="flex items-center gap-3 border-b border-ink/10 pb-3 dark:border-white/10">
          <span aria-hidden className="flex size-10 items-center justify-center rounded-full bg-brand-700 text-sm font-bold text-white">
            IT
          </span>
          <span className="flex flex-col">
            <span className="font-semibold">{t.notifyFrom}</span>
            <span className="text-xs text-ink/70 dark:text-brand-100/75">Telegram</span>
          </span>
        </div>
        <div className="mt-4 flex flex-col gap-2">
          <p className="max-w-[92%] rounded-2xl rounded-tl-md bg-brand-50 px-4 py-3 text-[15px] leading-snug dark:bg-white/10">
            {t.notifyText}
            <span className="mt-1 block text-right text-xs text-ink/65 dark:text-brand-100/70">{t.notifyTime}</span>
          </p>
          <div className="flex max-w-[80%] items-center gap-3 rounded-2xl rounded-tl-md bg-brand-50 px-3 py-2.5 dark:bg-white/10">
            <span aria-hidden className="flex size-9 shrink-0 items-center justify-center rounded-full bg-brand-700 text-white">
              <svg viewBox="0 0 24 24" className="ml-0.5 size-4" fill="currentColor">
                <path d="M8 5v14l11-7z" />
              </svg>
            </span>
            <span aria-hidden className="flex h-6 items-center gap-[3px]">
              {bars.map((h, i) => (
                <span key={i} className="w-[3px] rounded-full bg-brand-700/70 dark:bg-brand-300/80" style={{ height: h }} />
              ))}
            </span>
            <span className="sr-only">{t.notifyVoice}</span>
            <span className="text-xs text-ink/70 dark:text-brand-100/75">0:12</span>
          </div>
        </div>
      </div>
      <figcaption className="mt-4 text-center text-sm text-white/90">{t.notifyCaption}</figcaption>
    </figure>
  )
}

export function Hero({ lang, t }: { lang: Lang; t: Content }) {
  return (
    <section aria-labelledby="hero-title" className="relative overflow-hidden bg-brand-800 text-white dark:bg-brand-900">
      <Pattern />
      <div className="relative mx-auto grid max-w-6xl items-center gap-12 px-4 py-16 sm:px-6 md:py-24 lg:grid-cols-[1.15fr_1fr]">
        <div>
          <p className="inline-flex items-center gap-2 rounded-full bg-white/15 px-3 py-1 text-sm font-medium">
            <span aria-hidden className="size-2 rounded-full bg-brand-300" />
            {t.hero.eyebrow}
          </p>
          <h1 id="hero-title" className="mt-5 text-4xl leading-[1.08] font-bold tracking-tight text-balance sm:text-5xl lg:text-6xl">
            {t.hero.title}
          </h1>
          <p className="mt-6 max-w-xl text-lg text-white/90">{t.hero.text}</p>
          <div className="mt-8 flex flex-wrap gap-3">
            <Link href={`/${lang}#courses`} className="btn-primary bg-white text-brand-900 hover:bg-brand-50">
              {t.hero.ctaCourses}
            </Link>
            <Link
              href={`/${lang}#apply`}
              className="inline-flex items-center justify-center rounded-xl border-2 border-white px-5 py-3 font-semibold text-white hover:bg-white/10"
            >
              {t.hero.ctaApply}
            </Link>
          </div>
        </div>
        <NotifyPreview t={t.hero} />
      </div>
    </section>
  )
}
