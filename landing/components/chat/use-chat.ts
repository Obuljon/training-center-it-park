"use client"

import { useCallback, useEffect, useRef, useState } from "react"

import type { Lang } from "@/lib/i18n"

export type ChatMessage = {
  id: string
  role: "user" | "assistant"
  content: string
  /** Faqat brauzerda (salomlashish, ariza tasdig'i) — serverga yuborilmaydi */
  local?: boolean
  /** Shu javobdan keyin ariza mini-formasi ko'rsatiladi */
  lead?: boolean
}

type Stored = { sessionId: string; messages: ChatMessage[]; leadDone: boolean; suggestions: string[] | null; savedAt?: number }

const KEY = "tc_chat_v2"
/** Suhbat shu qurilmada shuncha vaqt saqlanadi (oxirgi xabardan) */
const KEEP_MS = 7 * 24 * 60 * 60 * 1000
const MAX_HISTORY = 20
export const MAX_CHARS = 1000

const uid = () =>
  typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : `${Date.now().toString(16)}-${Math.random().toString(16).slice(2)}`

function load(greeting: string): Stored {
  try {
    const raw = localStorage.getItem(KEY)
    if (raw) {
      const s = JSON.parse(raw) as Stored
      if (s.sessionId && Array.isArray(s.messages) && Date.now() - (s.savedAt ?? 0) < KEEP_MS) return s
    }
  } catch {
    /* buzilgan saqlov — yangidan */
  }
  return fresh(greeting)
}

const fresh = (greeting: string): Stored => ({
  sessionId: uid(),
  messages: [{ id: uid(), role: "assistant", content: greeting, local: true }],
  leadDone: false,
  suggestions: null,
})

/** Suhbat holati: localStorage'da saqlanadi (7 kun, tab yopilsa ham), xato va qayta urinish bilan */
export function useChat(lang: Lang, greeting: string) {
  const [state, setState] = useState<Stored>(() => fresh(greeting))
  const [status, setStatus] = useState<"idle" | "sending" | "error">("idle")
  const [error, setError] = useState("")
  const loaded = useRef(false)

  useEffect(() => {
    setState(load(greeting))
    loaded.current = true
  }, [greeting])

  useEffect(() => {
    if (!loaded.current) return
    try {
      localStorage.setItem(KEY, JSON.stringify({ ...state, savedAt: Date.now() }))
    } catch {
      /* private rejim — saqlamasdan ishlayveradi */
    }
  }, [state])

  const request = useCallback(
    async (messages: ChatMessage[], sessionId: string) => {
      setStatus("sending")
      setError("")
      const history = messages
        .filter((m) => !m.local)
        .slice(-MAX_HISTORY)
        .map((m) => ({ role: m.role, content: m.content }))
      try {
        const r = await fetch("/api/public/chat", {
          method: "POST",
          headers: { "Content-Type": "application/json", "Accept-Language": lang },
          body: JSON.stringify({ session_id: sessionId, lang, messages: history }),
        })
        const data = await r.json().catch(() => ({}))
        if (!r.ok) {
          setError(typeof data.message === "string" ? data.message : "")
          setStatus("error")
          return
        }
        setState((s) => ({
          ...s,
          suggestions: Array.isArray(data.suggestions) ? data.suggestions : s.suggestions,
          messages: [...s.messages, { id: uid(), role: "assistant", content: String(data.reply ?? ""), lead: data.intent === "lead" }],
        }))
        setStatus("idle")
      } catch {
        setStatus("error")
      }
    },
    [lang],
  )

  const send = useCallback(
    (text: string) => {
      const content = text.trim().slice(0, MAX_CHARS)
      if (!content || status === "sending") return
      const next = [...state.messages, { id: uid(), role: "user" as const, content }]
      setState((s) => ({ ...s, messages: next }))
      void request(next, state.sessionId)
    },
    [request, state, status],
  )

  /** Oxirgi foydalanuvchi xabarini qayta yuborish (javob kelmagan bo'lsa) */
  const retry = useCallback(() => void request(state.messages, state.sessionId), [request, state])

  const addLocal = useCallback((content: string) => {
    setState((s) => ({ ...s, leadDone: true, messages: [...s.messages, { id: uid(), role: "assistant", content, local: true }] }))
  }, [])

  const restart = useCallback(() => {
    setState(fresh(greeting))
    setStatus("idle")
    setError("")
  }, [greeting])

  return { ...state, status, error, send, retry, addLocal, restart }
}
