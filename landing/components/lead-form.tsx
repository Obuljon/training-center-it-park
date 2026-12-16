"use client"

import { useCallback, useEffect, useState, type FormEvent } from "react"

import type { Dict, Lang } from "@/lib/i18n"

type Option = { id: string; name: string }
type Challenge = { id: string; image: string; length: number }

export function LeadForm({
  t,
  lang,
  courses,
  courseId,
  groupId,
}: {
  t: Dict["form"]
  lang: Lang
  courses?: Option[]
  courseId?: string
  groupId?: string
}) {
  const [state, setState] = useState<"idle" | "sending" | "done" | "error">("idle")
  const [message, setMessage] = useState("")
  const [captchaError, setCaptchaError] = useState("")
  const [challenge, setChallenge] = useState<Challenge | null>(null)
  const [answer, setAnswer] = useState("")

  const refresh = useCallback(async () => {
    setChallenge(null)
    setAnswer("")
    try {
      setChallenge(await (await fetch("/api/captcha")).json())
    } catch {
      /* ↻ bilan qayta urinish mumkin */
    }
  }, [])
  useEffect(() => {
    void refresh()
  }, [refresh])

  async function onSubmit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault()
    const fd = new FormData(e.currentTarget)
    setState("sending")
    setCaptchaError("")
    try {
      const r = await fetch("/api/public/leads", {
        method: "POST",
        headers: { "Content-Type": "application/json", "Accept-Language": lang },
        body: JSON.stringify({
          full_name: fd.get("full_name"),
          phone: fd.get("phone"),
          course_id: fd.get("course_id") || courseId || null,
          group_id: groupId ?? null,
          website: fd.get("website") ?? "",
          captcha_id: challenge?.id ?? null,
          captcha: answer,
        }),
      })
      const data = await r.json()
      if (r.ok) {
        setMessage(data.message ?? "")
        setState("done")
        return
      }
      if (data.error === "captcha") setCaptchaError(data.message)
      else setMessage(data.message ?? t.error)
      setState("error")
      // Captcha bir martalik — yangisini olamiz
      void refresh()
    } catch {
      setMessage(t.network)
      setState("error")
      void refresh()
    }
  }

  if (state === "done") {
    return (
      <div className="rounded-2xl bg-brand-50 p-6 text-brand-900 dark:bg-brand-900/40 dark:text-brand-100">
        <p className="text-lg font-semibold">{t.done}</p>
        <p className="mt-1">{message}</p>
      </div>
    )
  }

  const input =
    "w-full rounded-xl border border-black/10 bg-white px-4 py-3 text-ink outline-brand focus:border-brand dark:border-white/15 dark:bg-brand-950 dark:text-white"

  return (
    <form onSubmit={onSubmit} className="grid gap-4">
      <input name="full_name" required minLength={2} placeholder={t.name} aria-label={t.name} className={input} />
      <input
        name="phone"
        required
        type="tel"
        defaultValue="+998"
        placeholder={t.phone}
        aria-label={t.phone}
        className={input}
      />
      {courses && (
        <select name="course_id" className={input} defaultValue="" aria-label={t.course}>
          <option value="">{t.course}</option>
          {courses.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
            </option>
          ))}
        </select>
      )}
      <div className="flex items-center gap-2">
        {challenge ? (
          // eslint-disable-next-line @next/next/no-img-element
          <img src={challenge.image} alt="captcha" width={240} height={90} className="h-12 w-32 shrink-0 rounded-lg border border-black/10 bg-white object-cover" />
        ) : (
          <div className="h-12 w-32 shrink-0 animate-pulse rounded-lg bg-black/5 dark:bg-white/10" />
        )}
        <button
          type="button"
          onClick={() => void refresh()}
          aria-label={t.refresh}
          title={t.refresh}
          className="flex size-12 shrink-0 items-center justify-center rounded-xl border border-black/10 text-lg hover:bg-brand-50 dark:border-white/15 dark:hover:bg-white/10"
        >
          ↻
        </button>
        <input
          value={answer}
          onChange={(e) => setAnswer(e.target.value)}
          required
          maxLength={challenge?.length ?? 5}
          placeholder={t.captcha}
          aria-label={t.captcha}
          aria-invalid={!!captchaError}
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          className={`${input} font-mono tracking-widest ${captchaError ? "border-red-500" : ""}`}
        />
      </div>
      {captchaError && <p className="-mt-2 text-sm text-red-600">{captchaError}</p>}
      {/* Botlar uchun tuzoq — odamlar ko'rmaydi */}
      <input name="website" tabIndex={-1} autoComplete="off" className="hidden" aria-hidden />
      <button
        disabled={state === "sending" || !challenge}
        className="rounded-xl bg-brand px-6 py-3 font-semibold text-white shadow-lg shadow-brand/25 hover:bg-brand-700 disabled:opacity-60"
      >
        {state === "sending" ? t.sending : t.submit}
      </button>
      {state === "error" && !captchaError && <p className="text-sm text-red-600">{message || t.error}</p>}
    </form>
  )
}
