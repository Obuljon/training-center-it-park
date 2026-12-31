import Link from "next/link"

import { HeroFloaters } from "@/components/hero-floaters"
import { HeroHologram } from "@/components/hero-hologram"
import type { Content } from "@/content"
import type { Course } from "@/lib/api"
import { money, type Lang } from "@/lib/i18n"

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

/** Chatbot ishlashining jonli namunasi: xabarlar ketma-ket paydo bo'ladi (faqat CSS), kurs kartasi esa haqiqiy kursdan */
function ChatDemo({ t, lang, course }: { t: Content["hero"]; lang: Lang; course?: Course }) {
  const step = (s: number) => ({ animationDelay: `${s}s` })
  return (
    <figure className="relative mx-auto w-full max-w-sm animate-float lg:mr-0 lg:ml-auto lg:max-w-[21rem] lg:translate-x-10" style={{ animationDuration: "12s" }}>
      <div aria-hidden className="absolute -inset-6 -z-10 rounded-[2.5rem] bg-brand-300/25 blur-2xl" />
      <div className="overflow-hidden rounded-3xl border border-white/30 bg-white/95 text-ink shadow-2xl shadow-black/30 backdrop-blur dark:bg-brand-950/90 dark:text-brand-50">
        <div className="flex items-center gap-3 bg-linear-to-r from-brand-700 to-brand-600 px-4 py-3 text-white">
          <span aria-hidden className="relative flex size-10 items-center justify-center rounded-full bg-white/20 text-sm font-bold">
            IT
            <span className="absolute -right-0.5 -bottom-0.5 size-3 rounded-full border-2 border-brand-700 bg-brand-300" />
          </span>
          <span className="flex flex-col leading-tight">
            <span className="font-semibold">{t.demoTitle}</span>
            <span className="text-xs text-white/85">{t.demoOnline}</span>
          </span>
        </div>
        <div className="flex flex-col gap-2.5 bg-brand-50/70 p-4 dark:bg-white/[0.04]">
          <p className="ml-auto max-w-[85%] animate-pop-in rounded-2xl rounded-br-md bg-linear-to-br from-brand-600 to-brand-800 px-3.5 py-2.5 text-[15px] text-white shadow-md" style={step(0.6)}>
            {t.demoUser}
          </p>
          <div className="flex animate-pop-in flex-col gap-2" style={step(1.8)}>
            <p className="max-w-[88%] rounded-2xl rounded-bl-md bg-white px-3.5 py-2.5 text-[15px] shadow-sm dark:bg-white/10">{t.demoBot}</p>
            {course && (
              <div className="max-w-[88%] rounded-2xl border border-brand-700/25 bg-white p-3 shadow-sm dark:bg-white/10">
                <div className="flex items-center gap-3">
                  <span aria-hidden className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-brand-500 font-bold text-ink">
                    {course.name.trim().charAt(0).toUpperCase()}
                  </span>
                  <span className="flex min-w-0 flex-col leading-tight">
                    <span className="truncate font-semibold">{course.name}</span>
                    <span className="text-xs text-ink/70 dark:text-brand-100/75">
                      {course.total_lessons} {t.demoLessons} · {money(lang, course.price)}
                    </span>
                  </span>
                </div>
              </div>
            )}
          </div>
          <p className="max-w-[88%] animate-pop-in rounded-2xl rounded-bl-md bg-white px-3.5 py-2.5 text-[15px] shadow-sm dark:bg-white/10" style={step(3.2)}>
            {t.demoAsk}
          </p>
          <div className="flex animate-pop-in flex-wrap gap-2" style={step(4)}>
            {t.demoChips.map((c, i) => (
              <span key={c} className={`rounded-full border px-3 py-1 text-sm ${i === 0 ? "border-brand-700 bg-brand-700 text-white" : "border-brand-700/40 text-brand-800 dark:text-brand-200"}`}>
                {c}
              </span>
            ))}
          </div>
        </div>
      </div>
      <figcaption className="mt-4 text-center text-sm text-white/90">{t.demoCaption}</figcaption>
    </figure>
  )
}

/** Harakatlanuvchi yorug' dog'lar: fon jonli ko'rinadi (faqat CSS, JS yo'q) */
function Aurora() {
  return (
    <div aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden">
      <div className="absolute -top-24 -left-24 size-[28rem] animate-blob-a rounded-full bg-brand-600/30 blur-3xl" />
      <div className="absolute top-1/4 -right-20 size-[32rem] animate-blob-b rounded-full bg-brand-600/25 blur-3xl" />
      <div className="absolute -bottom-32 left-1/3 size-[26rem] animate-blob-c rounded-full bg-brand-700/40 blur-3xl" />
    </div>
  )
}

export function Hero({ lang, t, courses }: { lang: Lang; t: Content; courses: Course[] }) {
  return (
    <section aria-labelledby="hero-title" className="relative overflow-hidden bg-linear-to-br from-brand-900 via-brand-800 to-brand-900 text-white dark:from-brand-950 dark:via-brand-900 dark:to-brand-950">
      <Aurora />
      <Pattern />
      <HeroHologram />
      <HeroFloaters lang={lang} t={t} courses={courses} />
      <div className="relative z-10 mx-auto grid max-w-6xl grid-cols-1 items-center gap-12 px-4 py-16 sm:px-6 md:py-24 lg:grid-cols-[1.15fr_1fr]">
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
        <ChatDemo t={t.hero} lang={lang} course={courses.find((c) => c.level === "beginner") ?? courses[0]} />
      </div>
    </section>
  )
}
