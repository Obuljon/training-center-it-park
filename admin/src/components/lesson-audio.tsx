import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Volume2Icon } from "lucide-react"
import { toast } from "sonner"

import { InfoHint } from "@/components/info-hint"
import { fmtDuration } from "@/components/lesson-audio-player"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage, type AudioItem, type AudioOverview } from "@/lib/api"

const ACTIVE = new Set(["queued", "processing"])

/** Guruhning audio holati; yaratish ketayotgan bo'lsa har 3 soniyada yangilanadi */
export function useLessonAudio(groupId: string, enabled: boolean) {
  const t = useT()
  const qc = useQueryClient()
  const key = ["plan-audio", groupId]
  const overview = useQuery({
    queryKey: key,
    queryFn: () => api.get<AudioOverview>(`/groups/${groupId}/plan/audio`).then((r) => r.data),
    enabled,
    refetchInterval: (q) => (q.state.data?.items.some((i) => ACTIVE.has(i.status)) ? 3000 : false),
  })
  const generate = useMutation({
    mutationFn: (v: { position: number; force: boolean }) =>
      api.post<AudioItem>(`/groups/${groupId}/plan/${v.position}/audio`, { force: v.force }).then((r) => r.data),
    onSuccess: () => {
      toast.success(t.audio.started)
      void qc.invalidateQueries({ queryKey: key })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const generateAll = useMutation({
    mutationFn: () => api.post<AudioOverview>(`/groups/${groupId}/plan/audio`).then((r) => r.data),
    onSuccess: (data) => {
      toast.success(t.audio.started)
      qc.setQueryData(key, data)
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  return { overview: overview.data, generate, generateAll }
}

/** Reja tepasidagi umumiy qator: kunlik limit, ogohlantirishlar, "hammasi uchun" tugmasi */
export function AudioSummary({
  overview,
  canEdit,
  busy,
  onGenerateAll,
}: {
  overview: AudioOverview
  canEdit: boolean
  busy: boolean
  onGenerateAll: () => void
}) {
  const t = useT()
  const todo = overview.items.filter((i) => !i.empty && !i.too_long && (i.status === "none" || i.status === "failed")).length
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Volume2Icon className="size-4 text-muted-foreground" />
        <span className="text-sm font-medium">{t.audio.title}</span>
        <InfoHint help={t.help.audioCreate} />
        <span className="text-sm text-muted-foreground">{t.audio.usage(overview.used_today, overview.daily_limit)}</span>
        {canEdit && (
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="ml-auto"
            disabled={busy || todo === 0 || !overview.ai_ready}
            onClick={onGenerateAll}
          >
            {busy ? <Spinner data-icon="inline-start" /> : <Volume2Icon data-icon="inline-start" />}
            {t.audio.createAll}
          </Button>
        )}
      </div>
      {canEdit && !overview.ai_ready && (
        <Alert>
          <AlertDescription>{t.audio.aiMissing}</AlertDescription>
        </Alert>
      )}
      {canEdit && !overview.tts_ready && (
        <Alert>
          <AlertDescription>{t.audio.ttsDown}</AlertDescription>
        </Alert>
      )}
    </div>
  )
}

/** Bitta darsning audio qatori: holat, yaratish/qayta yaratish va tinglash */
export function AudioRow({
  state,
  max,
  canEdit,
  pending,
  onGenerate,
  onListen,
}: {
  state: AudioItem
  max: number
  canEdit: boolean
  pending: boolean
  onGenerate: (force: boolean) => void
  onListen: () => void
}) {
  const t = useT()
  const running = ACTIVE.has(state.status)
  const variant = state.status === "ready" ? "default" : state.status === "failed" ? "destructive" : "secondary"
  const blocked = state.empty || state.too_long
  return (
    <div className="flex flex-col gap-2 rounded-md bg-muted/50 p-3">
      <div className="flex flex-wrap items-center gap-2">
        <Volume2Icon className="size-4 text-muted-foreground" />
        <Badge variant={variant}>
          {running && <Spinner data-icon="inline-start" />}
          {t.audio.status[state.status]}
        </Badge>
        {state.status === "ready" && state.duration_ms != null && (
          <span className="text-sm text-muted-foreground">{t.audio.duration(fmtDuration(state.duration_ms))}</span>
        )}
        <div className="ml-auto flex items-center gap-2">
          {state.status === "ready" && state.audio_id && (
            <Button type="button" size="sm" onClick={onListen}>
              <Volume2Icon data-icon="inline-start" />
              {t.audio.listen}
            </Button>
          )}
          {canEdit && !running && !blocked && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={pending}
              onClick={() => onGenerate(state.status !== "none")}
            >
              {pending && <Spinner data-icon="inline-start" />}
              {state.status === "none" ? t.audio.create : t.audio.recreate}
            </Button>
          )}
        </div>
      </div>
      {state.status === "failed" && state.error && (
        <p className="text-sm text-destructive">
          {t.audio.errors[state.error as keyof typeof t.audio.errors] ?? t.audio.errors.internal}
        </p>
      )}
      {state.empty && <p className="text-sm text-muted-foreground">{t.audio.empty}</p>}
      {state.too_long && <p className="text-sm text-destructive">{t.audio.tooLong(state.chars, max)}</p>}
    </div>
  )
}
