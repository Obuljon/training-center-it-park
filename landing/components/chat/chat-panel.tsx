"use client"

import { useEffect, useId, useRef, useState, type FormEvent, type KeyboardEvent } from "react"

import { getContent } from "@/content"
import type { Lang } from "@/lib/i18n"

import { CaptchaField } from "../captcha-field"
import { sendLead, useCaptcha } from "../use-captcha"
import { MAX_CHARS, useChat } from "./use-chat"

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])'

/** Chat ichidagi ariza: ism, telefon, captcha → POST /api/public/leads (source = chatbot) */
function ChatLeadForm({ lang, sessionId, onDone }: { lang: Lang; sessionId: string; onDone: (msg: string) => void }) {
  const t = getContent(lang)
  const uid = useId()
  const { challenge, answer, setAnswer, refresh } = useCaptcha()
  const [sending, setSending] = useState(false)
  const [err, setErr] = useState("")
  const [captchaErr, setCaptchaErr] = useState("")

  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault()
    const fd = new FormData(e.currentTarget)
    setSending(true)
    setErr("")
    setCaptchaErr("")
    try {
      const res = await sendLead(lang, {
        full_name: String(fd.get("full_name") ?? ""),
        phone: String(fd.get("phone") ?? ""),
        website: String(fd.get("website") ?? ""),
        source: "chatbot",
        chat_session_id: sessionId,
        captcha_id: challenge?.id,
        captcha: answer,
      })
      if (res.ok) {
        onDone(t.chat.leadDone)
        return
      }
      if (res.captcha) setCaptchaErr(res.message)
      else setErr(res.message || t.form.error)
    } catch {
      setErr(t.form.network)
    } finally {
      setSending(false)
    }
    void refresh()
  }

  return (
    <form
      onSubmit={submit}
      aria-labelledby={`${uid}-title`}
      className="mr-6 flex flex-col gap-3 rounded-2xl border border-brand-700/30 bg-white p-4 dark:border-white/15 dark:bg-brand-950"
    >
      <h3 id={`${uid}-title`} className="font-semibold">
        {t.chat.leadTitle}
      </h3>
      <div className="flex flex-col gap-1">
        <label htmlFor={`${uid}-n`} className="text-sm font-medium">
          {t.form.name}
        </label>
        <input id={`${uid}-n`} name="full_name" required minLength={2} maxLength={100} autoComplete="name" className="field py-2" />
      </div>
      <div className="flex flex-col gap-1">
        <label htmlFor={`${uid}-p`} className="text-sm font-medium">
          {t.form.phone}
        </label>
        <input id={`${uid}-p`} name="phone" type="tel" required defaultValue="+998" autoComplete="tel" className="field py-2" />
      </div>
      <CaptchaField
        t={t.form}
        id={`${uid}-c`}
        challenge={challenge}
        answer={answer}
        setAnswer={setAnswer}
        refresh={() => void refresh()}
        error={captchaErr}
        compact
      />
      <input name="website" tabIndex={-1} autoComplete="off" className="hidden" aria-hidden />
      <button disabled={sending || !challenge} className="btn-primary py-2.5">
        {sending ? t.form.sending : t.form.submit}
      </button>
      {err && (
        <p role="alert" className="text-sm text-red-700 dark:text-red-300">
          {err}
        </p>
      )}
    </form>
  )
}

export default function ChatPanel({ lang, open, onClose }: { lang: Lang; open: boolean; onClose: () => void }) {
  const t = getContent(lang).chat
  const titleId = useId()
  const panel = useRef<HTMLDivElement>(null)
  const input = useRef<HTMLTextAreaElement>(null)
  const log = useRef<HTMLDivElement>(null)
  const [text, setText] = useState("")
  const chat = useChat(lang, t.greeting)
  const showLeadForm = !chat.leadDone && chat.messages.some((m) => m.lead)
  const chips = chat.suggestions ?? [...t.quick, t.leadTitle]

  useEffect(() => {
    if (open) input.current?.focus()
  }, [open])
  // Esc — fokus qayerda bo'lishidan qat'i nazar (masalan, bosilgan tugma vaqtincha o'chirilganda)
  useEffect(() => {
    if (!open) return
    const onEsc = (e: globalThis.KeyboardEvent) => e.key === "Escape" && onClose()
    document.addEventListener("keydown", onEsc)
    return () => document.removeEventListener("keydown", onEsc)
  }, [open, onClose])
  // Yangi xabarda pastga
  useEffect(() => {
    log.current?.scrollTo({ top: log.current.scrollHeight, behavior: "smooth" })
  }, [chat.messages.length, chat.status, showLeadForm])

  // Tab — fokus panel ichida aylanadi (fokus tuzog'i)
  function onKeyDown(e: KeyboardEvent<HTMLDivElement>) {
    if (e.key !== "Tab" || !panel.current) return
    const items = Array.from(panel.current.querySelectorAll<HTMLElement>(FOCUSABLE)).filter((el) => el.offsetParent !== null)
    if (items.length === 0) return
    const first = items[0]
    const last = items[items.length - 1]
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault()
      last.focus()
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault()
      first.focus()
    }
  }

  function submit(e?: FormEvent) {
    e?.preventDefault()
    if (!text.trim()) return
    chat.send(text)
    setText("")
  }

  return (
    <div
      ref={panel}
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      onKeyDown={onKeyDown}
      hidden={!open}
      className="fixed inset-0 z-50 flex-col [&:not([hidden])]:flex bg-white text-ink sm:inset-auto sm:right-6 sm:bottom-24 sm:h-[min(38rem,calc(100dvh-8rem))] sm:w-[24rem] sm:overflow-hidden sm:rounded-3xl sm:border sm:border-ink/10 sm:shadow-2xl dark:bg-brand-950 dark:text-brand-50 sm:dark:border-white/15"
    >
      <div className="flex items-center gap-3 bg-brand-800 px-4 py-3 text-white dark:bg-brand-900">
        <span aria-hidden className="flex size-9 items-center justify-center rounded-full bg-white/15 text-sm font-bold">
          IT
        </span>
        <div className="min-w-0 flex-1">
          <h2 id={titleId} className="font-semibold">
            {t.title}
          </h2>
          <p className="truncate text-xs text-white/85">{t.subtitle}</p>
        </div>
        <button
          type="button"
          onClick={chat.restart}
          className="rounded-lg px-2 py-1 text-xs font-medium text-white/90 hover:bg-white/10"
        >
          {t.restart}
        </button>
        <button type="button" onClick={onClose} aria-label={t.close} className="flex size-9 items-center justify-center rounded-full hover:bg-white/10">
          <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2">
            <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
          </svg>
        </button>
      </div>

      <div ref={log} role="log" aria-live="polite" aria-relevant="additions" className="flex flex-1 flex-col gap-3 overflow-y-auto bg-brand-50/60 px-4 py-4 dark:bg-white/[0.03]">
        {chat.messages.map((m) => (
          <div key={m.id} data-msg={m.role} className={m.role === "user" ? "flex justify-end" : "flex justify-start"}>
            <p
              className={
                m.role === "user"
                  ? "max-w-[85%] rounded-2xl rounded-br-md bg-brand-700 px-3.5 py-2.5 whitespace-pre-line text-white"
                  : "max-w-[85%] rounded-2xl rounded-bl-md bg-white px-3.5 py-2.5 whitespace-pre-line shadow-sm dark:bg-white/10"
              }
            >
              <span className="sr-only">{m.role === "user" ? t.you : t.bot}: </span>
              {m.content}
            </p>
          </div>
        ))}
        {showLeadForm && <ChatLeadForm lang={lang} sessionId={chat.sessionId} onDone={chat.addLocal} />}
        {chat.status === "sending" && (
          <p role="status" className="flex items-center gap-2 text-sm text-ink/70 dark:text-brand-100/75">
            <span aria-hidden className="flex gap-1">
              {[0, 1, 2].map((i) => (
                <span key={i} className="size-1.5 animate-bounce rounded-full bg-brand-700" style={{ animationDelay: `${i * 120}ms` }} />
              ))}
            </span>
            {t.typing}
          </p>
        )}
        {chat.status === "error" && (
          <div role="alert" className="flex flex-col items-start gap-2 rounded-2xl border border-red-300 bg-red-50 px-3.5 py-3 text-sm text-red-800 dark:border-red-400/40 dark:bg-red-950/40 dark:text-red-200">
            <p>{chat.error || t.error}</p>
            <button type="button" onClick={chat.retry} className="font-semibold underline underline-offset-2">
              {t.retry}
            </button>
          </div>
        )}
      </div>

      <div className="border-t border-ink/10 px-3 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] dark:border-white/10">
        <div role="group" aria-label={t.quickLabel} className="mb-3 flex gap-2 overflow-x-auto pb-1">
          {chips.map((q) => (
            <button
              key={q}
              type="button"
              disabled={chat.status === "sending"}
              onClick={() => {
                chat.send(q)
                // Tugma "yuborilmoqda" paytida o'chiriladi — fokus yo'qolmasin
                input.current?.focus()
              }}
              className="shrink-0 rounded-full border border-brand-700/40 px-3 py-1.5 text-sm text-brand-800 hover:bg-brand-50 disabled:opacity-50 dark:border-brand-300/40 dark:text-brand-200 dark:hover:bg-white/5"
            >
              {q}
            </button>
          ))}
        </div>
        <form onSubmit={submit} className="flex items-end gap-2">
          <label htmlFor={`${titleId}-input`} className="sr-only">
            {t.placeholder}
          </label>
          <textarea
            id={`${titleId}-input`}
            ref={input}
            rows={1}
            value={text}
            maxLength={MAX_CHARS}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault()
                submit()
              }
            }}
            placeholder={t.placeholder}
            aria-describedby={`${titleId}-count`}
            className="field max-h-32 min-h-11 resize-none py-2.5"
          />
          <button
            type="submit"
            disabled={!text.trim() || chat.status === "sending"}
            aria-label={t.send}
            className="flex size-11 shrink-0 items-center justify-center rounded-xl bg-brand-700 text-white hover:bg-brand-800 disabled:opacity-50"
          >
            <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="currentColor">
              <path d="M3 20.5 21 12 3 3.5 3 10l12 2-12 2z" />
            </svg>
          </button>
        </form>
        <p id={`${titleId}-count`} className={`mt-1 text-right text-xs ${text.length > MAX_CHARS - 100 ? "" : "sr-only"} text-ink/70 dark:text-brand-100/75`}>
          {t.limit(text.length)}
        </p>
      </div>
    </div>
  )
}
