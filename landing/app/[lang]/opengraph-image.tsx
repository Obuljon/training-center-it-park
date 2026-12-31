import { ImageResponse } from "next/og"

import { getContent } from "@/content"
import { MARK_PATH, WORD_PATH } from "@/lib/brand-paths"
import { LANGS, isLang } from "@/lib/i18n"

export const alt = "IT Park"
export const size = { width: 1200, height: 630 }
export const contentType = "image/png"

export function generateStaticParams() {
  return LANGS.map((lang) => ({ lang }))
}

/** OpenGraph rasmi: yashil fon, markaz nomi va qisqa taklif. Rasmiy logo bilan. */
export default async function Image({ params }: { params: Promise<{ lang: string }> }) {
  const { lang } = await params
  const t = getContent(isLang(lang) ? lang : "uz")
  return new ImageResponse(
    (
      <div
        style={{
          width: "100%",
          height: "100%",
          display: "flex",
          flexDirection: "column",
          justifyContent: "space-between",
          padding: 72,
          background: "#1d2c0c",
          color: "white",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 28 }}>
          <svg width={440} height={152} viewBox="0 0 13837 4766">
            <path fill="#7eba27" transform="translate(-7813 -10742)" d={MARK_PATH} />
            <path fill="#ffffff" transform="translate(-444 -14595.5)" d={WORD_PATH} />
          </svg>
          <div style={{ fontSize: 28, opacity: 0.85, borderLeft: "2px solid rgba(255,255,255,0.35)", paddingLeft: 24 }}>{t.brandSub}</div>
        </div>
        <div style={{ fontSize: 64, fontWeight: 700, lineHeight: 1.1, maxWidth: 980 }}>{t.hero.title}</div>
        <div style={{ display: "flex", fontSize: 28, opacity: 0.85 }}>{`${t.hero.ctaApply} · uz / ru / en`}</div>
      </div>
    ),
    size,
  )
}
