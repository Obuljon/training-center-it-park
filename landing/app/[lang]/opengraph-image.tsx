import { ImageResponse } from "next/og"

import { getContent } from "@/content"
import { LANGS, isLang } from "@/lib/i18n"

export const alt = "IT Park"
export const size = { width: 1200, height: 630 }
export const contentType = "image/png"

export function generateStaticParams() {
  return LANGS.map((lang) => ({ lang }))
}

/** OpenGraph rasmi: yashil fon, markaz nomi va qisqa taklif. Logo fayllari qo'shilgach — logo bilan. */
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
          background: "#14532d",
          color: "white",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 20 }}>
          <div style={{ display: "flex", flexWrap: "wrap", width: 72, height: 72, gap: 6, padding: 12, background: "white", borderRadius: 16 }}>
            {[1, 1, 1, 0.4].map((o, i) => (
              <div key={i} style={{ width: 21, height: 21, borderRadius: 4, background: "#15803d", opacity: o }} />
            ))}
          </div>
          <div style={{ display: "flex", flexDirection: "column" }}>
            <div style={{ fontSize: 44, fontWeight: 700 }}>IT Park</div>
            <div style={{ fontSize: 28, opacity: 0.85 }}>{t.brandSub}</div>
          </div>
        </div>
        <div style={{ fontSize: 64, fontWeight: 700, lineHeight: 1.1, maxWidth: 980 }}>{t.hero.title}</div>
        <div style={{ display: "flex", fontSize: 28, opacity: 0.85 }}>{`${t.hero.ctaApply} · uz / ru / en`}</div>
      </div>
    ),
    size,
  )
}
