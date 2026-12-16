import type { CenterInfo } from "./api"

/** "@itpark_uz" yoki "https://t.me/itpark_uz" → to'liq URL (env'da ikkalasi ham bo'lishi mumkin) */
export function socialUrl(kind: "telegram" | "instagram", v: string | null): string | null {
  if (!v) return null
  if (/^https?:\/\//.test(v)) return v
  const handle = v.replace(/^@/, "")
  return kind === "telegram" ? `https://t.me/${handle}` : `https://instagram.com/${handle}`
}

export const telHref = (phone: string) => `tel:${phone.replace(/[^\d+]/g, "")}`

export function sameAs(info: CenterInfo): string[] {
  return [socialUrl("telegram", info.telegram), socialUrl("instagram", info.instagram)].filter((x): x is string => !!x)
}
