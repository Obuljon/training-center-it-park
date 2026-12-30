"use client"

import Link from "next/link"
import { usePathname } from "next/navigation"

import { LANGS, type Lang } from "@/lib/i18n"

const NAMES: Record<Lang, string> = { uz: "O'zbekcha", ru: "Русский", en: "English" }

/** Joriy sahifaning boshqa tildagi manzili; tanlov cookie'ga yoziladi (proxy.ts uni o'qiydi) */
export function LangSwitcher({ current, label }: { current: Lang; label: string }) {
  const pathname = usePathname()
  const rest = pathname.replace(/^\/(uz|ru|en)(?=\/|$)/, "")
  return (
    <nav aria-label={label} className="flex rounded-full border border-ink/15 p-0.5 text-xs font-semibold dark:border-white/20">
      {LANGS.map((l) => (
        <Link
          key={l}
          href={`/${l}${rest}`}
          hrefLang={l}
          lang={l}
          title={NAMES[l]}
          onClick={() => (document.cookie = `lang=${l};path=/;max-age=31536000;samesite=lax`)}
          aria-current={l === current ? "page" : undefined}
          className={
            l === current
              ? "rounded-full bg-brand-700 px-2.5 py-1.5 max-[359px]:px-1.5 text-white"
              : "rounded-full px-2.5 py-1.5 max-[359px]:px-1.5 text-ink/75 hover:text-brand-800 dark:text-white/75 dark:hover:text-white"
          }
        >
          {l.toUpperCase()}
        </Link>
      ))}
    </nav>
  )
}
