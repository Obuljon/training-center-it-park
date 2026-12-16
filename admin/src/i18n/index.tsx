import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react"

import { en } from "./en"
import { ru } from "./ru"
import { uz, type Dict } from "./uz"

export type Lang = "uz" | "ru" | "en"
export const LANGS: Lang[] = ["uz", "ru", "en"]
const DICTS: Record<Lang, Dict> = { uz, ru, en }
const KEY = "tc_lang"

function detect(): Lang {
  const saved = localStorage.getItem(KEY) as Lang | null
  if (saved && LANGS.includes(saved)) return saved
  const nav = navigator.language.slice(0, 2) as Lang
  return LANGS.includes(nav) ? nav : "uz"
}

/** React tashqarisidagi kod uchun (axios Accept-Language) */
let current: Lang = detect()
export const currentLang = () => current

const Ctx = createContext<{ lang: Lang; t: Dict; setLang: (l: Lang) => void }>({
  lang: current,
  t: DICTS[current],
  setLang: () => {},
})

export function I18nProvider({ children }: { children: ReactNode }) {
  const [lang, setLangState] = useState<Lang>(current)
  const setLang = useCallback((l: Lang) => {
    current = l
    localStorage.setItem(KEY, l)
    setLangState(l)
  }, [])
  useEffect(() => {
    document.documentElement.lang = lang
  }, [lang])
  return <Ctx.Provider value={{ lang, t: DICTS[lang], setLang }}>{children}</Ctx.Provider>
}

export const useI18n = () => useContext(Ctx)
export const useT = () => useContext(Ctx).t

export type { Dict }
