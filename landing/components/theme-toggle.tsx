"use client"

import { useEffect, useState } from "react"

/** Yorug' / qorong'i rejim. Tanlov localStorage'da; birinchi marta — tizim sozlamasi. */
export function ThemeToggle({ labels }: { labels: { light: string; dark: string } }) {
  const [dark, setDark] = useState<boolean | null>(null)
  useEffect(() => setDark(document.documentElement.classList.contains("dark")), [])
  const toggle = () => {
    const next = !dark
    document.documentElement.classList.toggle("dark", next)
    localStorage.setItem("tc_theme", next ? "dark" : "light")
    setDark(next)
  }
  return (
    <button
      type="button"
      onClick={toggle}
      aria-label={dark ? labels.light : labels.dark}
      title={dark ? labels.light : labels.dark}
      className="flex size-9 items-center justify-center rounded-full border border-black/10 text-lg hover:bg-brand-50 dark:border-white/15 dark:hover:bg-white/10"
    >
      {dark === null ? "" : dark ? "☀" : "☾"}
    </button>
  )
}
