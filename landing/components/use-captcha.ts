"use client"

import { useCallback, useEffect, useRef, useState } from "react"

export type Challenge = { id: string; image: string; length: number }

/** Bir martalik rasmli captcha: har yuborishdan keyin (xato bo'lsa ham) yangisi olinadi */
export function useCaptcha(enabled = true) {
  const [challenge, setChallenge] = useState<Challenge | null>(null)
  const [answer, setAnswer] = useState("")
  // Bir vaqtda bir nechta so'rov bo'lsa (StrictMode, "Boshqa rasm" ketma-ket bosilsa) faqat oxirgisining javobi olinadi —
  // aks holda kech kelgan eski javob rasmni almashtirib, kiritilgan javob boshqa captcha'ga tegishli bo'lib qoladi
  const seq = useRef(0)

  const refresh = useCallback(async () => {
    const my = ++seq.current
    setChallenge(null)
    setAnswer("")
    try {
      const c: Challenge = await (await fetch("/api/captcha")).json()
      if (my === seq.current) setChallenge(c)
    } catch {
      /* ↻ bilan qayta urinish mumkin */
    }
  }, [])

  useEffect(() => {
    if (enabled) void refresh()
  }, [enabled, refresh])

  return { challenge, answer, setAnswer, refresh }
}

export type LeadPayload = {
  full_name: string
  phone: string
  course_id?: string | null
  group_id?: string | null
  website?: string
  source?: "landing" | "chatbot"
  chat_session_id?: string
}

export type LeadResult = { ok: true; message: string } | { ok: false; captcha: boolean; message: string }

export async function sendLead(lang: string, body: LeadPayload & { captcha_id?: string; captcha: string }): Promise<LeadResult> {
  const r = await fetch("/api/public/leads", {
    method: "POST",
    headers: { "Content-Type": "application/json", "Accept-Language": lang },
    body: JSON.stringify(body),
  })
  const data = await r.json().catch(() => ({}))
  if (r.ok) return { ok: true, message: data.message ?? "" }
  return { ok: false, captcha: data.error === "captcha", message: data.message ?? "" }
}
