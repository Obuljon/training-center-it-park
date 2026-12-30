"use client"

import Link from "next/link"
import { useCallback, useEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react"

import { CourseArt } from "@/components/course-art"
import { getContent } from "@/content"
import type { Course } from "@/lib/api"
import { fmtDate, money, type Lang } from "@/lib/i18n"

/** Har bir vizitka o'z rangida: bir xillik zerikarli bo'lmasin (hammasi markaz yashilining tuslari) */
const FACES = [
  "from-brand-700 to-brand-900 text-white",
  "from-brand-500 to-brand-700 text-ink",
  "from-brand-900 to-brand-950 text-white",
  "from-brand-300 to-brand-500 text-ink",
  "from-brand-600 to-brand-800 text-white",
]
const VISIBLE = 4 // orqada ko'rinadigan kartalar soni (qolgani yashirin)
const LEAVE_MS = 300
const AUTO_MS = 6000
const SWIPE_PX = 70

type Fly = { id: string; dir: -1 | 1 } | null

/**
 * Kurslar vizitka-dastasi: old tomondagi karta chapga/o'ngga uchib chiqib, dastaning eng orqasiga o'tadi.
 * Sudrash (swipe), tugmalar, klaviatura (← →) va sekin avto-aylanish (ustiga borilsa to'xtaydi) bor.
 */
export function CourseDeck({ lang, courses }: { lang: Lang; courses: Course[] }) {
  const t = getContent(lang)
  const [order, setOrder] = useState(() => courses.map((c) => c.id))
  const [fly, setFly] = useState<Fly>(null)
  const [enter, setEnter] = useState<string | null>(null)
  const [drag, setDrag] = useState(0)
  const [paused, setPaused] = useState(false)
  const busy = useRef(false)
  const start = useRef<{ x: number; moved: boolean } | null>(null)

  // Filtr o'zgarsa, dasta yangidan yig'iladi
  useEffect(() => setOrder(courses.map((c) => c.id)), [courses])

  const byId = new Map(courses.map((c) => [c.id, c]))
  const n = order.length

  const next = useCallback(
    (dir: -1 | 1 = -1) => {
      if (busy.current || n < 2) return
      busy.current = true
      setFly({ id: order[0], dir })
      setTimeout(() => {
        // Old karta uchib chiqib bo'ldi: endi u eng orqaga o'tadi
        setOrder((o) => [...o.slice(1), o[0]])
        setFly(null)
        setDrag(0)
        busy.current = false
      }, LEAVE_MS)
    },
    [n, order],
  )
  const prev = useCallback(() => {
    if (busy.current || n < 2) return
    busy.current = true
    const last = order[n - 1]
    setOrder((o) => [o[o.length - 1], ...o.slice(0, -1)])
    setEnter(last)
    setTimeout(() => {
      setEnter(null)
      busy.current = false
    }, 450)
  }, [n, order])

  // Avto-aylanish: faqat harakat kamaytirilmagan bo'lsa
  useEffect(() => {
    if (paused || n < 2 || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return
    const id = setInterval(() => next(-1), AUTO_MS)
    return () => clearInterval(id)
  }, [paused, n, next])

  function onKey(e: KeyboardEvent<HTMLDivElement>) {
    if (e.key === "ArrowRight") (e.preventDefault(), next(-1))
    else if (e.key === "ArrowLeft") (e.preventDefault(), prev())
  }
  function down(e: PointerEvent<HTMLElement>) {
    if (busy.current) return
    start.current = { x: e.clientX, moved: false }
    e.currentTarget.setPointerCapture(e.pointerId)
  }
  function move(e: PointerEvent<HTMLElement>) {
    const s = start.current
    if (!s) return
    const dx = e.clientX - s.x
    if (Math.abs(dx) > 6) s.moved = true
    setDrag(dx)
  }
  function up() {
    const s = start.current
    start.current = null
    if (!s) return
    if (Math.abs(drag) > SWIPE_PX) next(drag < 0 ? -1 : 1)
    else setDrag(0)
  }

  const front = byId.get(order[0])
  const frontNo = courses.findIndex((c) => c.id === order[0]) + 1
  return (
    <div
      role="group"
      aria-roledescription="carousel"
      aria-label={t.courses.title}
      tabIndex={0}
      onKeyDown={onKey}
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      onFocus={() => setPaused(true)}
      onBlur={() => setPaused(false)}
      className="mx-auto w-full max-w-3xl overflow-x-clip pt-10 [--step:0.5rem] sm:[--step:2.4rem]"
    >
      <p aria-live="polite" className="sr-only">
        {front ? `${t.courses.deckCount(frontNo, n)}: ${front.name}` : ""}
      </p>
      <div className="relative mx-auto h-[25rem] w-[min(100%-4rem,24rem)] select-none [perspective:1200px] sm:h-[26rem] sm:w-96">
        {order.map((id, i) => {
          const c = byId.get(id)
          if (!c) return null
          const isFront = i === 0
          const flying = fly?.id === id
          const shown = i < VISIBLE || flying
          let transform = `translate3d(calc(var(--step) * ${i}), calc(${i} * -0.7rem), 0) scale(${1 - i * 0.055}) rotate(${i * 1.4}deg)`
          if (isFront && drag) transform = `translate3d(${drag}px, 0, 0) rotate(${drag / 22}deg)`
          if (flying && fly) transform = `translate3d(${fly.dir * 135}%, -2rem, 0) rotate(${fly.dir * 16}deg)`
          const style: CSSProperties = {
            transform,
            zIndex: flying ? n + 1 : n - i,
            opacity: shown ? (flying ? 0 : 1) : 0,
            filter: i > 0 && !flying ? `brightness(${1 - i * 0.1})` : undefined,
            transition: start.current && isFront ? "none" : `transform ${flying ? LEAVE_MS : 500}ms cubic-bezier(0.2, 0.8, 0.2, 1), opacity ${LEAVE_MS}ms, filter 400ms`,
            animation: enter === id ? "pop-in 0.45s cubic-bezier(0.2, 0.8, 0.2, 1) both" : undefined,
            pointerEvents: isFront ? "auto" : "none",
            touchAction: "pan-y",
          }
          const face = c.image_url ? FACES[2] : FACES[courses.indexOf(c) % FACES.length]
          return (
            <article
              key={id}
              aria-hidden={!isFront}
              style={style}
              onPointerDown={isFront ? down : undefined}
              onPointerMove={isFront ? move : undefined}
              onPointerUp={isFront ? up : undefined}
              onPointerCancel={isFront ? up : undefined}
              className={`absolute inset-0 flex flex-col overflow-hidden rounded-3xl border border-white/20 bg-linear-to-br shadow-2xl shadow-black/25 ${face} ${isFront ? "cursor-grab active:cursor-grabbing" : ""}`}
            >
              <CourseArt course={c} />
              <div className="relative flex flex-1 flex-col p-6">
                <div className="flex items-center justify-between gap-3 text-sm font-semibold">
                  <span className="rounded-full bg-black/15 px-3 py-1">{t.levels[c.level]}</span>
                  <span className="opacity-90">{t.courses.lessons(c.total_lessons)}</span>
                </div>
                <h3 className="mt-5 text-2xl leading-tight font-bold tracking-tight text-balance">{c.name}</h3>
                <p className="mt-3 line-clamp-3 flex-1 opacity-90">{c.short_desc}</p>
                <div className="mt-4 flex items-end justify-between gap-3 border-t border-current/20 pt-4">
                  <div>
                    <div className="text-xl font-bold whitespace-nowrap tabular-nums">{money(lang, c.price)}</div>
                    <div className="text-xs opacity-80">{t.courses.perMonth}</div>
                  </div>
                  {c.next_start && <div className="text-sm font-semibold">{t.courses.start(fmtDate(t, c.next_start))}</div>}
                </div>
                <Link
                  href={`/${lang}/courses/${c.slug}`}
                  tabIndex={isFront ? 0 : -1}
                  draggable={false}
                  onClick={(e) => {
                    // Sudrash tugaganda tasodifan sahifaga o'tib ketmasin
                    if (start.current?.moved || Math.abs(drag) > 6) e.preventDefault()
                  }}
                  className="mt-4 inline-flex items-center justify-center rounded-xl bg-white px-4 py-2.5 text-center font-semibold text-brand-900 transition hover:bg-brand-50"
                >
                  {t.courses.more}
                </Link>
              </div>
            </article>
          )
        })}
      </div>

      {n > 1 && (
        <div className="mt-8 flex items-center justify-center gap-4">
          <button type="button" onClick={prev} aria-label={t.courses.deckPrev} className="flex size-12 items-center justify-center rounded-full border-2 border-brand-700 text-brand-800 transition hover:bg-brand-700 hover:text-white dark:border-brand-300 dark:text-brand-200 dark:hover:bg-brand-300 dark:hover:text-brand-950">
            <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
              <path d="M15 5l-7 7 7 7" />
            </svg>
          </button>
          <span className="min-w-16 text-center text-sm font-semibold tabular-nums">
            {t.courses.deckCount(frontNo, n)}
          </span>
          <button type="button" onClick={() => next(-1)} aria-label={t.courses.deckNext} className="flex size-12 items-center justify-center rounded-full border-2 border-brand-700 text-brand-800 transition hover:bg-brand-700 hover:text-white dark:border-brand-300 dark:text-brand-200 dark:hover:bg-brand-300 dark:hover:text-brand-950">
            <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
              <path d="M9 5l7 7-7 7" />
            </svg>
          </button>
        </div>
      )}
      {n > 1 && <p className="muted mt-3 text-center text-sm">{t.courses.deckHint}</p>}
    </div>
  )
}
