import { createContext, useContext, useEffect, useState, type ReactNode } from "react"

export type Theme = "light" | "dark" | "system"
export const ACCENTS = ["green", "blue", "sky", "yellow", "pink", "brown", "red", "violet", "orange", "neutral"] as const
export type Accent = (typeof ACCENTS)[number]

/** Rang tanlash tugmalaridagi namuna doiralar uchun (CSS'dagi --primary bilan bir xil) */
export const ACCENT_SWATCH: Record<Accent, string> = {
  green: "oklch(0.627 0.194 149.214)",
  blue: "oklch(0.546 0.245 262.881)",
  sky: "oklch(0.588 0.158 241.966)",
  yellow: "oklch(0.795 0.184 86.047)",
  pink: "oklch(0.592 0.249 0.584)",
  brown: "oklch(0.553 0.135 66.442)",
  red: "oklch(0.577 0.245 27.325)",
  violet: "oklch(0.541 0.281 293.009)",
  orange: "oklch(0.646 0.222 41.116)",
  neutral: "oklch(0.205 0 0)",
}

type Ctx = { theme: Theme; setTheme: (t: Theme) => void; accent: Accent; setAccent: (a: Accent) => void }
const ThemeCtx = createContext<Ctx>({ theme: "system", setTheme: () => {}, accent: "green", setAccent: () => {} })

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [theme, setTheme] = useState<Theme>(() => (localStorage.getItem("tc_theme") as Theme) ?? "system")
  // IT Park firma rangi — yashil (default)
  const [accent, setAccent] = useState<Accent>(() => (localStorage.getItem("tc_accent") as Accent) ?? "green")

  useEffect(() => {
    const media = matchMedia("(prefers-color-scheme: dark)")
    const apply = () => {
      const dark = theme === "dark" || (theme === "system" && media.matches)
      document.documentElement.classList.toggle("dark", dark)
    }
    apply()
    localStorage.setItem("tc_theme", theme)
    media.addEventListener("change", apply)
    return () => media.removeEventListener("change", apply)
  }, [theme])

  useEffect(() => {
    document.documentElement.dataset.accent = accent
    localStorage.setItem("tc_accent", accent)
  }, [accent])

  return <ThemeCtx.Provider value={{ theme, setTheme, accent, setAccent }}>{children}</ThemeCtx.Provider>
}

export const useTheme = () => useContext(ThemeCtx)
