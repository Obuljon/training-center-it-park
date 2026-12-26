"use client"

import { usePathname } from "next/navigation"
import { useEffect, useRef } from "react"

import type { Lang } from "@/lib/i18n"

/** Sessiya serverda 15 daqiqa yashaydi — faol tashrifchida undan oldinroq uzaytiramiz */
const PING_MS = 5 * 60 * 1000

/**
 * Tashrifni belgilaydi (HttpOnly cookie'larni server qo'yadi). Sahifa ochilganda va o'tishda — "view",
 * keyin faqat foydalanuvchi faol bo'lsa sessiya uzaytiriladi: tashlab qo'yilgan tab sessiyani tirik tutmaydi.
 */
export function VisitTracker({ lang }: { lang: Lang }) {
  const path = usePathname()
  const lastSent = useRef(0)
  const sentPath = useRef("")

  useEffect(() => {
    const send = (view: boolean) => {
      lastSent.current = Date.now()
      void fetch("/api/public/visit", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ path, lang, view, referrer: document.referrer || null }),
        keepalive: true,
      }).catch(() => {
        /* backend o'chiq bo'lsa sahifaga ta'sir qilmaydi */
      })
    }
    // Ishlab chiqish rejimida effekt ikki marta ishlaydi — bitta sahifa ikki marta sanalmasin
    if (sentPath.current !== path) {
      sentPath.current = path
      send(true)
    }
    const onActivity = () => {
      if (document.visibilityState === "visible" && Date.now() - lastSent.current > PING_MS) send(false)
    }
    const events = ["pointerdown", "keydown", "scroll", "visibilitychange"] as const
    events.forEach((e) => window.addEventListener(e, onActivity, { passive: true, capture: true }))
    return () => events.forEach((e) => window.removeEventListener(e, onActivity, { capture: true }))
  }, [path, lang])

  return null
}
