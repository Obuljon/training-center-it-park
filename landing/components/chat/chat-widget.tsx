"use client"

import { lazy, Suspense, useCallback, useRef, useState } from "react"

import { getContent } from "@/content"
import type { Lang } from "@/lib/i18n"

// Panel kodi faqat birinchi ochilganda yuklanadi (sahifa tezligi uchun)
const ChatPanel = lazy(() => import("./chat-panel"))

/** O'ng pastki burchakdagi suzuvchi tugma + chat paneli */
export function ChatWidget({ lang }: { lang: Lang }) {
  const t = getContent(lang).chat
  const [open, setOpen] = useState(false)
  // Bir marta ochilgach panel yopilganda ham saqlanadi (yashirin) — javob kutilayotgan bo'lsa yo'qolmaydi
  const [mounted, setMounted] = useState(false)
  const button = useRef<HTMLButtonElement>(null)
  const close = useCallback(() => {
    setOpen(false)
    // Fokus panelni ochgan tugmaga qaytadi
    requestAnimationFrame(() => button.current?.focus())
  }, [])

  return (
    <>
      {mounted && (
        <Suspense fallback={null}>
          <ChatPanel lang={lang} open={open} onClose={close} />
        </Suspense>
      )}
      {!open && (
        <p
          aria-hidden
          className="fixed right-6 bottom-24 z-40 hidden max-w-60 animate-teaser rounded-2xl rounded-br-md bg-white px-4 py-2.5 text-sm font-medium text-ink shadow-xl shadow-brand-900/20 sm:block dark:bg-brand-900 dark:text-brand-50"
        >
          {t.subtitle}
        </p>
      )}
      {!open && <span aria-hidden className="fixed right-4 bottom-4 z-30 size-14 animate-ring rounded-full bg-brand-500 sm:right-6 sm:bottom-6 sm:h-[3.25rem] sm:w-36" />}
      <button
        ref={button}
        type="button"
        onClick={() => {
          if (open) return close()
          setMounted(true)
          setOpen(true)
        }}
        aria-expanded={open}
        aria-haspopup="dialog"
        aria-label={open ? t.close : t.open}
        className={`fixed right-4 bottom-4 z-40 items-center gap-2 rounded-full bg-linear-to-r from-brand-700 via-brand-600 to-brand-700 bg-[length:200%_100%] p-4 sm:py-3.5 sm:pr-5 sm:pl-4 font-semibold text-white shadow-lg shadow-brand-900/30 transition hover:scale-105 hover:shadow-xl active:scale-95 animate-sheen sm:right-6 sm:bottom-6 ${open ? "hidden sm:flex" : "flex"}`}
      >
        <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2">
          {open ? (
            <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
          ) : (
            <path d="M4 5h16v11H9l-5 4V5Z" strokeLinejoin="round" />
          )}
        </svg>
        <span className={open ? "sr-only" : "sr-only sm:not-sr-only"}>{open ? t.close : t.open}</span>
      </button>
    </>
  )
}
