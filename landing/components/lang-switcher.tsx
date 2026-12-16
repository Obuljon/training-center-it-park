"use client"

import Link from "next/link"
import { usePathname } from "next/navigation"

import { LANGS, type Lang } from "@/lib/i18n"

/** Joriy sahifaning boshqa tildagi manzili; tanlov cookie'ga yoziladi (proxy.ts uni o'qiydi) */
export function LangSwitcher({ current }: { current: Lang }) {
  const pathname = usePathname()
  const rest = pathname.replace(/^\/(uz|ru|en)(?=\/|$)/, "")
  return (
    <div className="flex rounded-full border border-black/10 p-0.5 text-xs font-semibold dark:border-white/15">
      {LANGS.map((l) => (
        <Link
          key={l}
          href={`/${l}${rest}`}
          onClick={() => (document.cookie = `lang=${l};path=/;max-age=31536000`)}
          aria-current={l === current ? "true" : undefined}
          className={
            l === current
              ? "rounded-full bg-brand px-2.5 py-1 text-white"
              : "rounded-full px-2.5 py-1 text-ink/60 hover:text-brand dark:text-white/60"
          }
        >
          {l.toUpperCase()}
        </Link>
      ))}
    </div>
  )
}
