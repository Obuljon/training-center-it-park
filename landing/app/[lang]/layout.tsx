import type { Metadata } from "next"
import Link from "next/link"
import { notFound } from "next/navigation"

import { LangSwitcher } from "@/components/lang-switcher"
import { ThemeToggle } from "@/components/theme-toggle"
import { DICTS, LANGS, isLang } from "@/lib/i18n"
import "../globals.css"

export function generateStaticParams() {
  return LANGS.map((lang) => ({ lang }))
}

export async function generateMetadata({ params }: LayoutProps<"/[lang]">): Promise<Metadata> {
  const { lang } = await params
  const t = DICTS[isLang(lang) ? lang : "uz"]
  return {
    title: t.meta.title,
    description: t.meta.description,
    alternates: { languages: Object.fromEntries(LANGS.map((l) => [l, `/${l}`])) },
  }
}

// Rejimni bo'yashdan oldin qo'yamiz — sahifa "miltillamasligi" uchun
const themeScript = `try{var t=localStorage.getItem("tc_theme");if(t==="dark"||(!t&&matchMedia("(prefers-color-scheme: dark)").matches))document.documentElement.classList.add("dark")}catch(e){}`

export default async function RootLayout({ children, params }: LayoutProps<"/[lang]">) {
  const { lang } = await params
  if (!isLang(lang)) notFound()
  const t = DICTS[lang]

  return (
    // suppressHydrationWarning: "dark" klassini va brauzer kengaytmalari (Grammarly...) qo'shadigan atributlarni
    // React tekshirmasin. Faqat shu ikki tegning atributlariga taalluqli.
    <html lang={lang} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: themeScript }} />
      </head>
      <body suppressHydrationWarning>
        <header className="sticky top-0 z-10 border-b border-brand/10 bg-white/85 backdrop-blur dark:border-white/10 dark:bg-brand-950/85">
          <nav className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-6 py-3">
            <Link href={`/${lang}`} className="flex items-center gap-2 text-lg font-bold">
              <span className="flex size-8 items-center justify-center rounded-lg bg-brand text-sm text-white">IT</span>
              <span>
                IT Park <span className="text-brand">{t.brand}</span>
              </span>
            </Link>
            <div className="flex items-center gap-3 text-sm md:gap-5">
              <Link href={`/${lang}#kurslar`} className="hidden hover:text-brand md:inline">
                {t.nav.courses}
              </Link>
              <Link href={`/${lang}#afzalliklar`} className="hidden hover:text-brand md:inline">
                {t.nav.why}
              </Link>
              <Link href={`/${lang}#ustozlar`} className="hidden hover:text-brand md:inline">
                {t.nav.teachers}
              </Link>
              <LangSwitcher current={lang} />
              <ThemeToggle labels={t.theme} />
              <Link
                href={`/${lang}#ariza`}
                className="hidden rounded-full bg-brand px-4 py-2 font-semibold text-white shadow-sm shadow-brand/30 hover:bg-brand-700 sm:inline"
              >
                {t.nav.apply}
              </Link>
            </div>
          </nav>
        </header>
        {children}
        <footer className="mt-24 bg-brand-950 text-brand-100">
          <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-6 py-10 text-sm">
            <span className="flex items-center gap-2">
              <span className="flex size-7 items-center justify-center rounded-md bg-brand text-xs font-bold text-white">IT</span>©{" "}
              {new Date().getFullYear()} {t.footer.rights}
            </span>
            <span className="text-brand-300">{t.footer.address}</span>
          </div>
        </footer>
      </body>
    </html>
  )
}
