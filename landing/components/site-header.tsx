import Link from "next/link"

import type { Content } from "@/content"
import type { Lang } from "@/lib/i18n"

import { BrandMark } from "./brand-mark"
import { LangSwitcher } from "./lang-switcher"
import { ThemeToggle } from "./theme-toggle"

export const SECTIONS = ["about", "courses", "groups", "process", "faq"] as const

export function SiteHeader({ lang, t }: { lang: Lang; t: Content }) {
  const links = SECTIONS.map((s) => ({ href: `/${lang}#${s}`, label: t.nav[s] }))
  return (
    <header className="sticky top-0 z-30 border-b border-line bg-white/90 backdrop-blur dark:border-white/10 dark:bg-brand-950/90">
      <div className="mx-auto flex max-w-6xl items-center justify-between gap-3 px-4 py-3 max-[359px]:gap-2 max-[359px]:px-3 sm:px-6">
        <Link href={`/${lang}`} className="shrink-0 rounded-lg" aria-label={`IT Park ${t.brandSub} — ${t.nav.home}`}>
          <BrandMark sub={t.brandSub} showSub subClassName="max-xl:hidden" />
        </Link>
        <nav aria-label={t.nav.label} className="hidden lg:block">
          <ul className="flex items-center gap-6 text-sm font-medium">
            {links.map((l) => (
              <li key={l.href}>
                <Link href={l.href} className="text-ink/80 hover:text-brand-800 dark:text-brand-50/85 dark:hover:text-white">
                  {l.label}
                </Link>
              </li>
            ))}
          </ul>
        </nav>
        <div className="flex items-center gap-2 max-[359px]:gap-1">
          <LangSwitcher current={lang} label={t.lang} />
          <ThemeToggle labels={t.theme} />
          <Link href={`/${lang}#apply`} className="btn-primary hidden px-4 py-2 text-sm sm:inline-flex">
            {t.nav.apply}
          </Link>
          {/* Mobil menyu — JS'siz <details> */}
          <details className="group relative lg:hidden">
            <summary
              aria-label={t.nav.label}
              className="flex size-9 cursor-pointer list-none items-center justify-center rounded-full border border-ink/15 dark:border-white/20 [&::-webkit-details-marker]:hidden"
            >
              <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2">
                <path d="M4 7h16M4 12h16M4 17h16" strokeLinecap="round" />
              </svg>
            </summary>
            <nav
              aria-label={t.nav.label}
              className="absolute right-0 mt-2 w-60 rounded-2xl border border-ink/10 bg-white p-2 shadow-lg dark:border-white/10 dark:bg-brand-950"
            >
              <ul className="flex flex-col">
                {[...links, { href: `/${lang}#apply`, label: t.nav.apply }].map((l) => (
                  <li key={l.href}>
                    <Link href={l.href} className="block rounded-xl px-3 py-2.5 hover:bg-brand-50 dark:hover:bg-white/5">
                      {l.label}
                    </Link>
                  </li>
                ))}
              </ul>
            </nav>
          </details>
        </div>
      </div>
    </header>
  )
}
