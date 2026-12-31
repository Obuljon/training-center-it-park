import { Volume2Icon } from "lucide-react"
import { useState } from "react"

import { fmtDuration, LessonAudioPlayer } from "@/components/lesson-audio-player"
import { useLessonAudio } from "@/components/lesson-audio"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { useT } from "@/i18n"

type G = { id: string; name: string; course_name: string }

/** O'quvchi o'z guruhlarining tayyor dars audiolarini tinglaydi (yaratish — faqat xodimlarda) */
export function StudentAudios({ groups }: { groups: G[] }) {
  const t = useT()
  const [listening, setListening] = useState<{ id: string; title: string } | null>(null)
  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <Volume2Icon className="size-4 text-muted-foreground" />
          {t.studentAudio.title}
        </CardTitle>
        <CardDescription>{t.studentAudio.desc}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {groups.length === 0 && <p className="text-sm text-muted-foreground">{t.studentAudio.empty}</p>}
        {groups.map((g) => (
          <GroupAudios key={g.id} group={g} onListen={(id, title) => setListening({ id, title })} />
        ))}
        <LessonAudioPlayer audioId={listening?.id ?? null} title={listening?.title ?? ""} onClose={() => setListening(null)} />
      </CardContent>
    </Card>
  )
}

function GroupAudios({ group, onListen }: { group: G; onListen: (id: string, title: string) => void }) {
  const t = useT()
  const { overview } = useLessonAudio(group.id, true)
  const ready = overview?.items.filter((i) => i.status === "ready" && i.audio_id) ?? []
  return (
    <div className="flex flex-col gap-2">
      <p className="text-sm font-medium">
        {group.name} · {group.course_name}
      </p>
      {ready.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t.studentAudio.none}</p>
      ) : (
        ready.map((i) => (
          <div key={i.position} className="flex items-center justify-between gap-2 rounded-md bg-muted/50 p-3">
            <div className="flex items-center gap-2 text-sm">
              <span>{t.studentAudio.lesson(i.position)}</span>
              {i.duration_ms != null && <span className="text-muted-foreground">{fmtDuration(i.duration_ms)}</span>}
            </div>
            <Button size="sm" onClick={() => onListen(i.audio_id!, t.studentAudio.lesson(i.position) + " — " + group.name)}>
              <Volume2Icon data-icon="inline-start" />
              {t.audio.listen}
            </Button>
          </div>
        ))
      )}
    </div>
  )
}
