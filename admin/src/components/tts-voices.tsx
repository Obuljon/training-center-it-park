import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { AxiosError } from "axios"
import { PlayIcon, SquareIcon } from "lucide-react"
import { useEffect, useRef, useState } from "react"
import { toast } from "sonner"

import { LabelInfo } from "@/components/info-hint"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldGroup } from "@/components/ui/field"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage, type TtsVoice, type VoiceLang, type VoiceSettings } from "@/lib/api"

const LANGS: VoiceLang[] = ["uz", "en", "ru", "tr", "ko"]
const HELP = { uz: "voiceUz", en: "voiceEn", ru: "voiceRu", tr: "voiceTr", ko: "voiceKo" } as const

/** "en-GB-OliverNeural" -> "Oliver (GB)" */
function voiceName(id: string): string {
  const [, region, rest] = /^[a-z]+-([A-Z]+)-(.+)Neural$/.exec(id) ?? []
  return rest ? `${rest} (${region})` : id
}

/** Xato javobi blob bo'lsa (namuna so'rovi), ichidagi `message` ni o'qiydi */
async function sampleError(e: unknown, fallback: string): Promise<string> {
  if (e instanceof AxiosError && e.response?.data instanceof Blob) {
    try {
      const j = JSON.parse(await e.response.data.text()) as { message?: string }
      if (j.message) return j.message
    } catch {
      return fallback
    }
  }
  return e instanceof AxiosError ? errorMessage(e) : fallback
}

/** Sozlamalar: har til uchun dars audiosi ovozini tanlash va tinglab ko'rish (owner/admin) */
export function TtsVoices() {
  const t = useT()
  const qc = useQueryClient()
  const { data, isError } = useQuery({
    queryKey: ["tts-voices"],
    queryFn: () => api.get<VoiceSettings>("/tts/voices").then((r) => r.data),
  })
  const [draft, setDraft] = useState<Record<VoiceLang, string> | null>(null)
  const [playing, setPlaying] = useState<VoiceLang | null>(null)
  const [loading, setLoading] = useState<VoiceLang | null>(null)
  const audio = useRef<HTMLAudioElement | null>(null)
  const url = useRef<string | null>(null)

  useEffect(() => {
    if (data) setDraft(data.selected)
  }, [data])
  useEffect(() => () => stop(), [])

  function stop() {
    audio.current?.pause()
    audio.current = null
    if (url.current) URL.revokeObjectURL(url.current)
    url.current = null
    setPlaying(null)
  }

  async function listen(lang: VoiceLang, voice: string) {
    if (playing === lang) return stop()
    stop()
    setLoading(lang)
    try {
      const blob = await api.post<Blob>("/tts/voices/sample", { lang, voice }, { responseType: "blob" }).then((r) => r.data)
      url.current = URL.createObjectURL(blob)
      const a = new Audio(url.current)
      a.onended = stop
      audio.current = a
      setPlaying(lang)
      await a.play()
    } catch (e) {
      stop()
      toast.error(await sampleError(e, t.voices.sampleFailed))
    } finally {
      setLoading(null)
    }
  }

  const save = useMutation({
    mutationFn: () => api.put<VoiceSettings>("/tts/voices", draft).then((r) => r.data),
    onSuccess: (r) => {
      toast.success(t.voices.saved)
      qc.setQueryData(["tts-voices"], r)
      qc.invalidateQueries({ queryKey: ["plan-audio"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const label = (v: TtsVoice, defaults: VoiceSettings["defaults"]) => {
    const tags = v.tags.map((k) => t.voices.tags[k as keyof typeof t.voices.tags] ?? k).join(", ")
    const mark = defaults[v.lang] === v.id ? ` · ${t.voices.defaultMark}` : ""
    return `${voiceName(v.id)} · ${t.voices[v.gender]} · ${tags}${mark}`
  }
  const dirty = !!data && !!draft && LANGS.some((l) => draft[l] !== data.selected[l])

  return (
    <Card>
      <CardHeader>
        <CardTitle>{t.voices.title}</CardTitle>
        <CardDescription>{t.voices.desc}</CardDescription>
      </CardHeader>
      <CardContent>
        {isError && <p className="text-sm text-destructive">{t.voices.loadFailed}</p>}
        {data && draft && (
          <FieldGroup>
            {LANGS.map((lang) => (
              <Field key={lang}>
                <LabelInfo htmlFor={`voice-${lang}`} help={t.help[HELP[lang]]}>
                  {t.voices[lang]}
                </LabelInfo>
                <div className="flex items-center gap-2">
                  <Select value={draft[lang]} onValueChange={(v) => setDraft({ ...draft, [lang]: v })}>
                    <SelectTrigger id={`voice-${lang}`} className="min-w-0 flex-1">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {data.catalog
                        .filter((v) => v.lang === lang)
                        .map((v) => (
                          <SelectItem key={v.id} value={v.id}>
                            {label(v, data.defaults)}
                          </SelectItem>
                        ))}
                    </SelectContent>
                  </Select>
                  <Button type="button" variant="outline" disabled={loading === lang} onClick={() => listen(lang, draft[lang])}>
                    {loading === lang ? <Spinner /> : playing === lang ? <SquareIcon /> : <PlayIcon />}
                    {playing === lang ? t.voices.stop : t.voices.listen}
                  </Button>
                </div>
              </Field>
            ))}
            <p className="text-sm text-muted-foreground">{t.voices.changed}</p>
            <div>
              <Button type="button" disabled={!dirty || save.isPending} onClick={() => save.mutate()}>
                {save.isPending && <Spinner />}
                {t.voices.save}
              </Button>
            </div>
          </FieldGroup>
        )}
      </CardContent>
    </Card>
  )
}
