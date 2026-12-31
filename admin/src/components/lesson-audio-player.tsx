import { useQuery } from "@tanstack/react-query"
import { PauseIcon, PlayIcon, SkipBackIcon, SkipForwardIcon } from "lucide-react"
import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react"

import { InfoHint } from "@/components/info-hint"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Slider } from "@/components/ui/slider"
import { Spinner } from "@/components/ui/spinner"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useT } from "@/i18n"
import { api, type AudioDetail, type AudioWord } from "@/lib/api"

export function fmtDuration(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000))
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`
}

type Flat = AudioWord & { i: number }
type Block = { p: number; items: ({ kind: "sentence"; start: number; words: Flat[] } | { kind: "code"; text: string })[] }

/** Oxirgi `key <= x` bo'lgan elementning indeksi (massiv `key` bo'yicha o'sib borishi kerak), yo'q bo'lsa -1 */
function lastAtOrBefore<T>(arr: T[], x: number, key: (t: T) => number): number {
  let lo = 0
  let hi = arr.length - 1
  let r = -1
  while (lo <= hi) {
    const mid = (lo + hi) >> 1
    if (key(arr[mid]) <= x) {
      r = mid
      lo = mid + 1
    } else hi = mid - 1
  }
  return r
}

const RATES = ["0.75", "1", "1.25", "1.5"]
const storeKey = (id: string) => `lesson-audio:${id}`

function PlayerBody({ audioId, detail, url, autoPlay }: { audioId: string; detail: AudioDetail; url: string; autoPlay?: boolean }) {
  const t = useT()
  const audioRef = useRef<HTMLAudioElement>(null)
  const readerRef = useRef<HTMLDivElement>(null)
  const wordEls = useRef<(HTMLSpanElement | null)[]>([])
  const sentEls = useRef<(HTMLSpanElement | null)[]>([])
  const raf = useRef(0)
  const shown = useRef({ word: -1, sent: -1, ms: -1000 })
  const [playing, setPlaying] = useState(false)
  const [time, setTime] = useState(0)
  const [rate, setRate] = useState("1")
  const [resumeAt, setResumeAt] = useState<number | null>(null)

  const { words, starts, blocks } = useMemo(() => {
    const words: Flat[] = []
    const starts: number[] = []
    const blocks: Block[] = []
    for (const s of detail.sentences) {
      let b = blocks[blocks.length - 1]
      if (!b || b.p !== s.p) {
        b = { p: s.p, items: [] }
        blocks.push(b)
      }
      if ("code" in s) {
        b.items.push({ kind: "code", text: s.code })
        continue
      }
      const flat = s.words.map((w) => ({ ...w, i: words.length + 0 }))
      flat.forEach((w, k) => (w.i = words.length + k))
      b.items.push({ kind: "sentence", start: starts.length, words: flat })
      words.push(...flat)
      starts.push(s.s)
    }
    return { words, starts, blocks }
  }, [detail])

  const save = useCallback(() => {
    const a = audioRef.current
    if (!a || a.currentTime < 1) return
    try {
      localStorage.setItem(storeKey(audioId), JSON.stringify({ ms: Math.round(a.currentTime * 1000), at: Date.now() }))
    } catch {
      /* xotira to'la yoki yopiq — muhim emas */
    }
  }, [audioId])

  /** Joriy so'z va gapni belgilaydi (React qayta chizilmaydi — faqat atributlar o'zgaradi) */
  const sync = useCallback(() => {
    const a = audioRef.current
    if (!a) return
    const ms = a.currentTime * 1000
    let wi = lastAtOrBefore(words, ms, (w) => w.s)
    if (wi >= 0 && ms > words[wi].e + 250) wi = -1 // so'zlar orasidagi pauzada belgi o'chadi
    const si = lastAtOrBefore(starts, ms, (s) => s)
    const sh = shown.current
    if (wi !== sh.word) {
      if (sh.word >= 0) wordEls.current[sh.word]?.removeAttribute("data-active")
      const el = wi >= 0 ? wordEls.current[wi] : null
      if (el) {
        el.setAttribute("data-active", "true")
        const box = readerRef.current?.getBoundingClientRect()
        const r = el.getBoundingClientRect()
        if (box && (r.top < box.top + 24 || r.bottom > box.bottom - 24)) {
          const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches
          el.scrollIntoView({ block: "center", behavior: calm ? "auto" : "smooth" })
        }
      }
      sh.word = wi
    }
    if (si !== sh.sent) {
      if (sh.sent >= 0) sentEls.current[sh.sent]?.removeAttribute("data-active")
      if (si >= 0) sentEls.current[si]?.setAttribute("data-active", "true")
      sh.sent = si
    }
    if (Math.abs(ms - sh.ms) >= 250) {
      sh.ms = ms
      setTime(ms)
    }
  }, [words, starts])

  const loop = useCallback(() => {
    sync()
    if (audioRef.current && !audioRef.current.paused) raf.current = requestAnimationFrame(loop)
  }, [sync])

  const seek = useCallback(
    (ms: number) => {
      const a = audioRef.current
      if (!a) return
      a.currentTime = Math.max(0, Math.min(ms, detail.duration_ms)) / 1000
      sync()
      save()
    },
    [detail.duration_ms, sync, save],
  )

  useEffect(() => {
    if (audioRef.current) audioRef.current.playbackRate = Number(rate)
  }, [rate])

  // To'xtagan joyni eslash: har 5 soniyada, sahifa yashirilganda va yopilganda
  useEffect(() => {
    const id = setInterval(() => {
      if (audioRef.current && !audioRef.current.paused) save()
    }, 5000)
    const onHide = () => document.hidden && save()
    document.addEventListener("visibilitychange", onHide)
    window.addEventListener("pagehide", save)
    return () => {
      clearInterval(id)
      document.removeEventListener("visibilitychange", onHide)
      window.removeEventListener("pagehide", save)
      cancelAnimationFrame(raf.current)
      save()
    }
  }, [save])

  // Oldingi to'xtash joyi bormi
  useEffect(() => {
    try {
      const v = JSON.parse(localStorage.getItem(storeKey(audioId)) ?? "null") as { ms: number } | null
      if (v && v.ms > 1000 && v.ms < detail.duration_ms - 1500) {
        setResumeAt(v.ms)
        const a = audioRef.current
        if (a) a.currentTime = v.ms / 1000
        queueMicrotask(sync)
      }
    } catch {
      /* buzilgan yozuv — e'tiborsiz */
    }
  }, [audioId, detail.duration_ms, sync])

  const toggle = () => {
    const a = audioRef.current
    if (!a) return
    if (a.paused) void a.play()
    else a.pause()
  }
  const prev = () => {
    const ms = (audioRef.current?.currentTime ?? 0) * 1000
    const i = lastAtOrBefore(starts, ms, (s) => s)
    seek(starts[ms - (starts[i] ?? 0) > 1500 ? i : Math.max(0, i - 1)] ?? 0)
  }
  const next = () => {
    const i = lastAtOrBefore(starts, (audioRef.current?.currentTime ?? 0) * 1000, (s) => s)
    if (i < starts.length - 1) seek(starts[i + 1])
  }
  const onReaderClick = (e: React.MouseEvent) => {
    const el = (e.target as HTMLElement).closest<HTMLElement>("[data-i]")
    if (!el) return
    seek(words[Number(el.dataset.i)].s)
    void audioRef.current?.play()
  }

  const resumeWord = resumeAt != null ? (words[Math.max(0, lastAtOrBefore(words, resumeAt, (w) => w.s))]?.w ?? "") : ""

  return (
    <>
      <audio
        ref={audioRef}
        src={url}
        preload="auto"
        autoPlay={autoPlay}
        onPlay={() => {
          setPlaying(true)
          setResumeAt(null)
          cancelAnimationFrame(raf.current)
          raf.current = requestAnimationFrame(loop)
        }}
        onPause={() => {
          setPlaying(false)
          save()
          sync()
        }}
        onEnded={() => {
          setPlaying(false)
          try {
            localStorage.removeItem(storeKey(audioId))
          } catch {
            /* muhim emas */
          }
        }}
      />
      {resumeAt != null && (
        <Alert>
          <AlertDescription className="flex flex-wrap items-center gap-2">
            <span className="mr-auto">{t.audio.player.stopped(fmtDuration(resumeAt), resumeWord)}</span>
            <Button size="sm" onClick={toggle}>
              <PlayIcon data-icon="inline-start" />
              {t.audio.player.resume}
            </Button>
            <Button
              size="sm"
              variant="outline"
              onClick={() => {
                try {
                  localStorage.removeItem(storeKey(audioId))
                } catch {
                  /* muhim emas */
                }
                setResumeAt(null)
                seek(0)
              }}
            >
              {t.audio.player.fromStart}
            </Button>
          </AlertDescription>
        </Alert>
      )}
      <div ref={readerRef} onClick={onReaderClick} className="min-h-0 flex-1 overflow-y-auto rounded-lg border p-4 text-base leading-8">
        <div className="flex flex-col gap-4">
          {blocks.map((b, bi) => (
            <p key={bi} className="m-0">
              {b.items.map((it, ii) =>
                it.kind === "code" ? (
                  <pre
                    key={ii}
                    aria-label={t.audio.player.code}
                    className="my-2 overflow-x-auto rounded-md bg-muted p-3 font-mono text-sm leading-6 text-muted-foreground"
                  >
                    {it.text}
                  </pre>
                ) : (
                  <span
                    key={ii}
                    ref={(el) => {
                      sentEls.current[it.start] = el
                    }}
                    className="rounded-sm transition-colors motion-reduce:transition-none data-[active=true]:bg-primary/10"
                  >
                    {it.words.map((w) => (
                      <Fragment key={w.i}>
                        <span
                          ref={(el) => {
                            wordEls.current[w.i] = el
                          }}
                          data-i={w.i}
                          lang={w.lang}
                          title={w.num && w.say ? t.audio.player.number(w.say) : undefined}
                          className={
                            "cursor-pointer rounded-sm px-0.5 hover:bg-muted data-[active=true]:bg-primary data-[active=true]:text-primary-foreground" +
                            (w.num ? " underline decoration-dotted underline-offset-4" : "")
                          }
                        >
                          {w.w}
                        </span>{" "}
                      </Fragment>
                    ))}
                  </span>
                ),
              )}
            </p>
          ))}
        </div>
      </div>
      <div className="flex flex-col gap-3">
        <div className="flex items-center gap-3">
          <Slider
            aria-label={t.audio.player.play}
            value={[Math.min(time, detail.duration_ms)]}
            min={0}
            max={detail.duration_ms}
            step={100}
            onValueChange={([v]) => seek(v)}
          />
          <span className="min-w-24 text-right text-sm text-muted-foreground tabular-nums">
            {fmtDuration(time)} / {fmtDuration(detail.duration_ms)}
          </span>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" variant="outline" size="icon" aria-label={t.audio.player.prev} onClick={prev}>
            <SkipBackIcon />
          </Button>
          <Button type="button" onClick={toggle} className="min-w-28">
            {playing ? <PauseIcon data-icon="inline-start" /> : <PlayIcon data-icon="inline-start" />}
            {playing ? t.audio.player.pause : t.audio.player.play}
          </Button>
          <Button type="button" variant="outline" size="icon" aria-label={t.audio.player.next} onClick={next}>
            <SkipForwardIcon />
          </Button>
          <div className="ml-auto flex items-center gap-2">
            <span className="text-sm text-muted-foreground">{t.audio.player.speed}</span>
            <ToggleGroup type="single" variant="outline" size="sm" value={rate} onValueChange={(v) => v && setRate(v)}>
              {RATES.map((r) => (
                <ToggleGroupItem key={r} value={r} aria-label={`${r}x`}>
                  {r}x
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          </div>
        </div>
      </div>
    </>
  )
}

/** Audio matni va faylini yuklaydi */
function useAudioData(shownId: string | null) {
  const enabled = shownId != null
  const detail = useQuery({
    queryKey: ["audio-detail", shownId],
    queryFn: () => api.get<AudioDetail>(`/lesson-audio/${shownId}`).then((r) => r.data),
    enabled,
    staleTime: Infinity,
  })
  // Fayl Authorization sarlavhasi bilan yuklanadi (havolada token bo'lmasligi uchun) va blob sifatida ijro etiladi
  const file = useQuery({
    queryKey: ["audio-file", shownId],
    queryFn: () => api.get<Blob>(`/lesson-audio/${shownId}/file`, { responseType: "blob" }).then((r) => r.data),
    enabled,
    staleTime: Infinity,
    gcTime: 60_000,
  })
  const [url, setUrl] = useState<string | null>(null)
  useEffect(() => {
    if (!file.data) return setUrl(null)
    const u = URL.createObjectURL(file.data)
    setUrl(u)
    return () => URL.revokeObjectURL(u)
  }, [file.data])

  return { detail: detail.data, url, failed: detail.isError || file.isError }
}

function AudioContent({ audioId, data, autoPlay }: { audioId: string | null; data: ReturnType<typeof useAudioData>; autoPlay?: boolean }) {
  const t = useT()
  if (data.failed)
    return (
      <Alert variant="destructive">
        <AlertDescription>{t.audio.player.loadFailed}</AlertDescription>
      </Alert>
    )
  if (!data.detail || !data.url || !audioId)
    return (
      <div className="flex items-center gap-2 text-sm text-muted-foreground">
        <Spinner />
        {t.audio.player.loading}
      </div>
    )
  return <PlayerBody key={audioId} audioId={audioId} detail={data.detail} url={data.url} autoPlay={autoPlay} />
}

/** Sahifa ichidagi pleer: matn katta maydonda, o'qilayotgan so'z belgilanadi */
export function LessonAudioInline({ audioId, autoPlay }: { audioId: string; autoPlay?: boolean }) {
  const data = useAudioData(audioId)
  return (
    <div className="flex h-[75svh] flex-col gap-4">
      <AudioContent audioId={audioId} data={data} autoPlay={autoPlay} />
    </div>
  )
}

/** Dars audiosini tinglash oynasi: matn, o'qilayotgan so'z belgilanadi, pauza va davom ettirish */
export function LessonAudioPlayer({
  audioId,
  title,
  onClose,
  autoPlay,
}: {
  audioId: string | null
  title: string
  onClose: () => void
  /** Ochilishi bilan o'qib berish boshlanadi */
  autoPlay?: boolean
}) {
  const t = useT()
  // Oyna yopilayotganda (chiqish animatsiyasi) kontent o'zgarib ketmasin: oxirgi audio saqlanadi
  const last = useRef<{ id: string; title: string } | null>(null)
  if (audioId) last.current = { id: audioId, title }
  const shownId = audioId ?? last.current?.id ?? null
  const shownTitle = audioId ? title : (last.current?.title ?? "")
  const data = useAudioData(shownId)
  return (
    <Dialog open={audioId != null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="flex max-h-[90vh] flex-col gap-4 sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-1">
            {shownTitle}
            <InfoHint help={t.help.audioPlayer} />
          </DialogTitle>
          <DialogDescription>{t.audio.player.desc}</DialogDescription>
        </DialogHeader>
        <AudioContent audioId={shownId} data={data} autoPlay={autoPlay} />
      </DialogContent>
    </Dialog>
  )
}
