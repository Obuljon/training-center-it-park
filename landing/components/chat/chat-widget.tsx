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
        className={`fixed right-4 bottom-4 z-40 items-center gap-2 rounded-full bg-brand-700 p-4 sm:py-3.5 sm:pr-5 sm:pl-4 font-semibold text-white shadow-lg shadow-brand-900/30 transition-colors hover:bg-brand-800 sm:right-6 sm:bottom-6 ${open ? "hidden sm:flex" : "flex"}`}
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
