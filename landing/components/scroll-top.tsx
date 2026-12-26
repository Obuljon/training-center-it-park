"use client"

import { useEffect, useState } from "react"

const SHOW_AFTER = 500

/** Sahifani pastga aylantirganda chiqadigan "tepaga qaytish" strelkasi (chat tugmasi va taklif pufagidan yuqorida, ular bilan aralashmasin) */
export function ScrollTop({ label }: { label: string }) {
  const [show, setShow] = useState(false)
  useEffect(() => {
    const onScroll = () => setShow(window.scrollY > SHOW_AFTER)
    onScroll()
    window.addEventListener("scroll", onScroll, { passive: true })
    return () => window.removeEventListener("scroll", onScroll)
  }, [])
  return (
    <button
      type="button"
      onClick={() => window.scrollTo({ top: 0, behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" })}
      aria-label={label}
      title={label}
      tabIndex={show ? 0 : -1}
      aria-hidden={!show}
      className={`fixed right-4 bottom-[5.75rem] z-40 flex size-12 items-center justify-center rounded-full border-2 border-brand-700 bg-white text-brand-800 shadow-lg shadow-brand-900/20 transition duration-300 hover:-translate-y-1 hover:bg-brand-700 hover:text-white sm:right-6 sm:bottom-[11.5rem] dark:border-brand-300 dark:bg-brand-900 dark:text-brand-200 dark:hover:bg-brand-300 dark:hover:text-brand-950 ${
        show ? "translate-y-0 opacity-100" : "pointer-events-none translate-y-4 opacity-0"
      }`}
    >
      <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round">
        <path d="M12 19V5M5 12l7-7 7 7" />
      </svg>
    </button>
  )
}
