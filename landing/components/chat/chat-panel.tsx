"use client"

import { useEffect, useId, useRef, useState, type FormEvent, type KeyboardEvent } from "react"

import { getContent } from "@/content"
import type { Lang } from "@/lib/i18n"

import { CaptchaField } from "../captcha-field"
import { sendLead, useCaptcha } from "../use-captcha"
import { MAX_CHARS, useChat } from "./use-chat"

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])'

/** To'liq sahifada mazmun markazda (≈48rem) turadi, chetlar bo'sh qoladi */
const SIDE = "px-4 sm:px-[max(1rem,calc((100%-48rem)/2))]"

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
  // Butun sahifa rejimi (kompyuterda); telefonda panel doim butun ekran
  const [full, setFull] = useState(false)
  const chat = useChat(lang, t.greeting)
  const showLeadForm = !chat.leadDone && chat.messages.some((m) => m.lead)
  const chips = chat.suggestions ?? [...t.quick, t.leadTitle]

  useEffect(() => {
    if (open) input.current?.focus()
  }, [open])
  // To'liq sahifada orqadagi sahifa aylanmasin
  useEffect(() => {
    if (!open || !full) return
    const prev = document.body.style.overflow
    document.body.style.overflow = "hidden"
    return () => {
      document.body.style.overflow = prev
    }
  }, [open, full])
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
      data-full={full || undefined}
      className={`fixed inset-0 z-50 flex-col [&:not([hidden])]:flex [&:not([hidden])]:animate-panel-in bg-white text-ink dark:bg-brand-950 dark:text-brand-50 ${
        full
          ? ""
          : "sm:inset-auto sm:right-6 sm:bottom-24 sm:h-[min(38rem,calc(100dvh-8rem))] sm:w-[24rem] sm:overflow-hidden sm:rounded-3xl sm:border sm:border-ink/10 sm:shadow-2xl sm:dark:border-white/15"
      }`}
    >
      <div className={`relative flex items-center gap-3 overflow-hidden bg-linear-to-r from-brand-800 via-brand-600 to-brand-800 bg-[length:200%_100%] py-3 text-white animate-sheen dark:from-brand-900 dark:via-brand-700 dark:to-brand-900 ${full ? SIDE : "px-4"}`}>
        <span aria-hidden className="relative flex size-9 items-center justify-center rounded-full bg-white/20 text-sm font-bold">
          IT
          <span className="absolute -right-0.5 -bottom-0.5 size-3 rounded-full border-2 border-brand-800 bg-brand-300" />
        </span>
        <div className="min-w-0 flex-1">
          <h2 id={titleId} className="truncate font-semibold">
            {t.title}
          </h2>
          <p className="truncate text-xs text-white/85">{t.subtitle}</p>
        </div>
        <button
          type="button"
          onClick={chat.restart}
          aria-label={t.restart}
          title={t.restart}
          className="flex size-9 shrink-0 items-center justify-center rounded-full hover:bg-white/10"
        >
          <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <path d="M4 12a8 8 0 1 0 2.6-5.9M4 4v5h5" />
          </svg>
        </button>
        <button
          type="button"
          onClick={() => setFull((v) => !v)}
          aria-pressed={full}
          aria-label={full ? t.collapse : t.expand}
          title={full ? t.collapse : t.expand}
          className="hidden size-9 items-center justify-center rounded-full hover:bg-white/10 sm:flex"
        >
          <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            {full ? (
              <path d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5" />
            ) : (
              <path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" />
            )}
          </svg>
        </button>
        <button type="button" onClick={onClose} aria-label={t.close} className="flex size-9 items-center justify-center rounded-full hover:bg-white/10">
          <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2">
            <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
          </svg>
        </button>
      </div>

      <div className="relative flex min-h-0 flex-1 flex-col overflow-hidden bg-brand-50/70 dark:bg-white/[0.03]">
      <div aria-hidden className="pointer-events-none absolute inset-0">
        <div className="absolute -top-10 -left-10 size-56 animate-blob-a rounded-full bg-brand-300/40 blur-3xl dark:bg-brand-500/15" />
        <div className="absolute -right-12 bottom-0 size-64 animate-blob-b rounded-full bg-brand-400/30 blur-3xl dark:bg-brand-400/10" />
      </div>
      <div ref={log} role="log" aria-live="polite" aria-relevant="additions" className={`relative flex flex-1 flex-col gap-3 overflow-y-auto py-4 ${full ? SIDE : "px-4"}`}>
        {chat.messages.map((m) => (
          <div key={m.id} data-msg={m.role} className={`animate-pop-in ${m.role === "user" ? "flex justify-end" : "flex justify-start"}`}>
            <p
              className={
                m.role === "user"
                  ? "max-w-[85%] rounded-2xl rounded-br-md bg-linear-to-br from-brand-600 to-brand-800 px-3.5 py-2.5 whitespace-pre-line text-white shadow-md shadow-brand-900/20"
                  : "max-w-[85%] rounded-2xl rounded-bl-md border border-white/60 bg-white/85 px-3.5 py-2.5 whitespace-pre-line shadow-sm backdrop-blur dark:border-white/10 dark:bg-white/10"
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
      </div>

      <div className={`border-t border-ink/10 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] dark:border-white/10 ${full ? SIDE : "px-3"}`}>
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
              className="shrink-0 rounded-full border border-brand-700/40 px-3 py-1.5 text-sm text-brand-800 transition hover:-translate-y-0.5 hover:bg-brand-50 disabled:opacity-50 dark:border-brand-300/40 dark:text-brand-200 dark:hover:bg-white/5"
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
            className="flex size-11 shrink-0 items-center justify-center rounded-xl bg-linear-to-br from-brand-600 to-brand-800 text-white transition hover:scale-105 hover:shadow-lg active:scale-95 disabled:opacity-50 disabled:hover:scale-100"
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
