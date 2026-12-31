"use client"

import { useLayoutEffect } from "react"

/** localStorage'dagi tanlov, bo'lmasa tizim sozlamasi bo'yicha <html> ga "dark" klassini qo'yadi */
function applyTheme() {
  try {
    const t = localStorage.getItem("tc_theme")
    if (t === "dark" || (!t && matchMedia("(prefers-color-scheme: dark)").matches))
      document.documentElement.classList.add("dark")
  } catch {
    /* localStorage yopiq bo'lsa — yorug' rejim */
  }
}

// Rejimni birinchi bo'yalishdan OLDIN qo'yamiz — qorong'i rejim "miltillamasligi" uchun.
// - Serverda (SSR): oddiy inline skript, <head> da darhol ishlaydi.
// - Klientda element yaratilsa (masalan, til almashganda Next <html> ni qayta quradi): type="text/plain" —
//   React 19 "Encountered a script tag" deb ogohlantirmaydi; bunday skript baribir bajarilmaydi,
//   rejimni useLayoutEffect bo'yalishdan oldin qayta qo'yadi.
// - Hidratsiyadagi type farqini suppressHydrationWarning yopadi.
export function ThemeScript() {
  useLayoutEffect(applyTheme, [])
  return (
    <script
      suppressHydrationWarning
      type={typeof window === "undefined" ? undefined : "text/plain"}
      dangerouslySetInnerHTML={{ __html: `(${applyTheme.toString()})()` }}
    />
  )
}
