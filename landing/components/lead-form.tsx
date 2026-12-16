"use client"

import { useId, useState, type FormEvent } from "react"

import type { Content } from "@/content"
import type { Lang } from "@/lib/i18n"

import { CaptchaField } from "./captcha-field"
import { sendLead, useCaptcha } from "./use-captcha"

type Option = { id: string; name: string }

export function LeadForm({
  t,
  lang,
  courses,
  courseId,
  groupId,
}: {
  t: Content["form"]
  lang: Lang
  courses?: Option[]
  courseId?: string
  groupId?: string
}) {
  const uid = useId()
  const [state, setState] = useState<"idle" | "sending" | "done" | "error">("idle")
  const [message, setMessage] = useState("")
  const [captchaError, setCaptchaError] = useState("")
  const { challenge, answer, setAnswer, refresh } = useCaptcha()

  async function onSubmit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault()
    const fd = new FormData(e.currentTarget)
    setState("sending")
    setCaptchaError("")
    try {
      const res = await sendLead(lang, {
        full_name: String(fd.get("full_name") ?? ""),
        phone: String(fd.get("phone") ?? ""),
        course_id: (fd.get("course_id") as string) || courseId || null,
        group_id: groupId ?? null,
        website: String(fd.get("website") ?? ""),
        source: "landing",
        captcha_id: challenge?.id,
        captcha: answer,
      })
      if (res.ok) {
        setMessage(res.message)
        setState("done")
        return
      }
      if (res.captcha) setCaptchaError(res.message)
      else setMessage(res.message || t.error)
      setState("error")
    } catch {
      setMessage(t.network)
      setState("error")
    }
    // Captcha bir martalik — yangisini olamiz
    void refresh()
  }

  if (state === "done") {
    return (
      <div role="status" className="rounded-2xl bg-brand-50 p-6 text-brand-900 dark:bg-brand-900/50 dark:text-brand-50">
        <p className="text-lg font-semibold">{t.done}</p>
        <p className="mt-1">{message}</p>
      </div>
    )
  }

  return (
    <form onSubmit={onSubmit} className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <label htmlFor={`${uid}-name`} className="text-sm font-medium">
          {t.name}
        </label>
        <input id={`${uid}-name`} name="full_name" required minLength={2} maxLength={100} autoComplete="name" className="field" />
      </div>
      <div className="flex flex-col gap-1">
        <label htmlFor={`${uid}-phone`} className="text-sm font-medium">
          {t.phone}
        </label>
        <input id={`${uid}-phone`} name="phone" required type="tel" defaultValue="+998" autoComplete="tel" className="field" />
      </div>
      {courses && courses.length > 0 && (
        <div className="flex flex-col gap-1">
          <label htmlFor={`${uid}-course`} className="text-sm font-medium">
            {t.course}
          </label>
          <select id={`${uid}-course`} name="course_id" className="field" defaultValue={courseId ?? ""}>
            <option value="">—</option>
            {courses.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
        </div>
      )}
      <CaptchaField
        t={t}
        id={`${uid}-captcha`}
        challenge={challenge}
        answer={answer}
        setAnswer={setAnswer}
        refresh={() => void refresh()}
        error={captchaError}
      />
      {/* Botlar uchun tuzoq — odamlar ko'rmaydi */}
      <input name="website" tabIndex={-1} autoComplete="off" className="hidden" aria-hidden />
      <button disabled={state === "sending" || !challenge} className="btn-primary">
        {state === "sending" ? t.sending : t.submit}
      </button>
      {state === "error" && !captchaError && (
        <p role="alert" className="text-sm text-red-700 dark:text-red-300">
          {message || t.error}
        </p>
      )}
    </form>
  )
}
