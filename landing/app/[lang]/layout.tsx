import type { Metadata, Viewport } from "next"
import { Onest } from "next/font/google"
import { notFound } from "next/navigation"

import { ChatWidget } from "@/components/chat/chat-widget"
import { ScrollTop } from "@/components/scroll-top"
import { VisitTracker } from "@/components/visit-tracker"
import { JsonLd } from "@/components/json-ld"
import { SiteFooter } from "@/components/site-footer"
import { SiteHeader } from "@/components/site-header"
import { ThemeScript } from "@/components/theme-script"
import { getContent } from "@/content"
import { getInfo } from "@/lib/api"
import { sameAs } from "@/lib/contacts"
import { LANGS, SITE_URL, isLang } from "@/lib/i18n"
import "../globals.css"

// Kirill va lotin (o'zbekcha ʻ belgilari bilan) — bitta oila, o'zgaruvchan qalinlik
const onest = Onest({ subsets: ["latin", "cyrillic"], display: "swap", variable: "--font-onest" })

export function generateStaticParams() {
  return LANGS.map((lang) => ({ lang }))
}

export const viewport: Viewport = {
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#ffffff" },
    { media: "(prefers-color-scheme: dark)", color: "#1d2c0c" },
  ],
}

export async function generateMetadata({ params }: LayoutProps<"/[lang]">): Promise<Metadata> {
  const { lang } = await params
  const l = isLang(lang) ? lang : "uz"
  const t = getContent(l)
  return {
    metadataBase: new URL(SITE_URL),
    title: { default: t.meta.title, template: `%s — ${t.meta.title.split(" — ")[0]}` },
    description: t.meta.description,
    alternates: {
      canonical: `/${l}`,
      languages: { ...Object.fromEntries(LANGS.map((x) => [x, `/${x}`])), "x-default": "/uz" },
    },
    openGraph: {
      type: "website",
      siteName: t.meta.title.split(" — ")[0],
      title: t.meta.title,
      description: t.meta.description,
      url: `/${l}`,
      locale: t.ogLocale,
      alternateLocale: LANGS.filter((x) => x !== l).map((x) => getContent(x).ogLocale),
    },
    twitter: { card: "summary_large_image", title: t.meta.title, description: t.meta.description },
  }
}

export default async function RootLayout({ children, params }: LayoutProps<"/[lang]">) {
  const { lang } = await params
  if (!isLang(lang)) notFound()
  const t = getContent(lang)
  const info = await getInfo(lang)

  const org = {
    "@context": "https://schema.org",
    "@type": "EducationalOrganization",
    "@id": `${SITE_URL}/#org`,
    name: info.name,
    url: `${SITE_URL}/${lang}`,
    description: t.meta.description,
    ...(info.phone && { telephone: info.phone }),
    ...(info.email && { email: info.email }),
    ...(info.address && { address: { "@type": "PostalAddress", streetAddress: info.address, addressCountry: "UZ" } }),
    ...(sameAs(info).length > 0 && { sameAs: sameAs(info) }),
  }

  return (
    // suppressHydrationWarning: "dark" klassini va brauzer kengaytmalari qo'shadigan atributlarni React tekshirmasin
    // data-scroll-behavior: Next sahifa almashganda smooth scroll'ni vaqtincha o'chiradi (yuqoriga sakrash sekinlashmasin)
    <html lang={lang} className={onest.variable} data-scroll-behavior="smooth" suppressHydrationWarning>
      <head>
        <ThemeScript />
      </head>
      <body suppressHydrationWarning>
        <a
          href="#main"
          className="sr-only z-50 rounded-lg bg-brand-700 px-4 py-2 font-semibold text-white focus:not-sr-only focus:fixed focus:top-3 focus:left-3"
        >
          {t.skip}
        </a>
        <SiteHeader lang={lang} t={t} />
        <div id="main" tabIndex={-1} className="outline-none">
          {children}
        </div>
        <SiteFooter lang={lang} t={t} info={info} />
        <ChatWidget lang={lang} />
        <VisitTracker lang={lang} />
        <ScrollTop label={getContent(lang).toTop} />
        <JsonLd data={org} />
      </body>
    </html>
  )
}
