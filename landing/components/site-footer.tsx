import Link from "next/link"

import type { Content } from "@/content"
import type { CenterInfo } from "@/lib/api"
import { socialUrl, telHref } from "@/lib/contacts"
import type { Lang } from "@/lib/i18n"

import { BrandMark } from "./brand-mark"
import { SECTIONS } from "./site-header"

/** Kontaktlar faqat CENTER_* env'dan (API /public/info) — kiritilmaganlari ko'rsatilmaydi */
export function SiteFooter({ lang, t, info }: { lang: Lang; t: Content; info: CenterInfo }) {
  const tg = socialUrl("telegram", info.telegram)
  const ig = socialUrl("instagram", info.instagram)
  const hasContacts = info.address || info.phone || info.email || info.map_url
  return (
    <footer className="bg-brand-950 text-brand-50 dark:bg-[oklch(0.2_0.045_153)]">
      <div className="mx-auto grid max-w-6xl gap-10 px-4 py-14 sm:px-6 md:grid-cols-[1.3fr_1fr_1fr]">
        <div>
          <BrandMark sub={t.brandSub} inverted />
          <p className="mt-4 max-w-sm text-sm text-brand-100/85">{info.name}</p>
        </div>
        <div>
          <h2 className="font-semibold">{t.footer.sections}</h2>
          <ul className="mt-3 flex flex-col gap-2 text-sm">
            {SECTIONS.map((s) => (
              <li key={s}>
                <Link href={`/${lang}#${s}`} className="text-brand-100/85 hover:text-white hover:underline">
                  {t.nav[s]}
                </Link>
              </li>
            ))}
          </ul>
        </div>
        {(hasContacts || tg || ig) && (
          <div>
            <h2 className="font-semibold">{t.footer.contacts}</h2>
            <dl className="mt-3 flex flex-col gap-3 text-sm">
              {info.address && (
                <div>
                  <dt className="text-brand-200">{t.footer.address}</dt>
                  <dd>{info.address}</dd>
                </div>
              )}
              {info.phone && (
                <div>
                  <dt className="text-brand-200">{t.footer.phone}</dt>
                  <dd>
                    <a href={telHref(info.phone)} className="hover:underline">
                      {info.phone}
                    </a>
                  </dd>
                </div>
              )}
              {info.email && (
                <div>
                  <dt className="text-brand-200">{t.footer.email}</dt>
                  <dd>
                    <a href={`mailto:${info.email}`} className="hover:underline">
                      {info.email}
                    </a>
                  </dd>
                </div>
              )}
              {(tg || ig) && (
                <div>
                  <dt className="text-brand-200">{t.footer.social}</dt>
                  <dd className="flex gap-4">
                    {tg && (
                      <a href={tg} rel="noopener" className="hover:underline">
                        Telegram
                      </a>
                    )}
                    {ig && (
                      <a href={ig} rel="noopener" className="hover:underline">
                        Instagram
                      </a>
                    )}
                  </dd>
                </div>
              )}
              {info.map_url && (
                <div>
                  <a href={info.map_url} rel="noopener" className="font-medium text-brand-200 underline underline-offset-2 hover:text-white">
                    {t.footer.map}
                  </a>
                </div>
              )}
            </dl>
          </div>
        )}
      </div>
      <div className="border-t border-white/10">
        <div className="mx-auto flex max-w-6xl flex-wrap justify-between gap-2 px-4 py-5 text-xs text-brand-100/80 sm:px-6">
          <span>
            © {new Date().getFullYear()} {info.name}. {t.footer.rights}
          </span>
          <span>{t.footer.sources}</span>
        </div>
      </div>
    </footer>
  )
}
