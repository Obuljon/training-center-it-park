import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { SendIcon, SparklesIcon, Undo2Icon } from "lucide-react"
import { useEffect, useRef, useState } from "react"
import { toast } from "sonner"

import { LabelInfo } from "@/components/info-hint"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldGroup } from "@/components/ui/field"
import { Spinner } from "@/components/ui/spinner"
import { Textarea } from "@/components/ui/textarea"
import { useT } from "@/i18n"
import { api, errorMessage } from "@/lib/api"
import { cn } from "@/lib/utils"

type Message = { id: number; role: "user" | "assistant"; content: string; changed: boolean }
type Reply = { reply: string; content: string | null; title: string | null }
export type Lesson = { title: string; content: string }

/** Yangi matnda paydo bo'lgan (qo'shilgan yoki o'zgargan) qatorlar */
function changedLines(before: string, after: string) {
  const old = new Set(before.split("\n").map((l) => l.trim()))
  return after.split("\n").filter((l) => l.trim() && !old.has(l.trim()))
}

/** Dars matni ostidagi AI yordamchi: yozgani matnga darhol tushadi, "Qaytarish" bilan bekor qilinadi */
export function LessonChat({
  groupId,
  position,
  lesson,
  canEdit,
  onApply,
}: {
  groupId: string
  position: number
  lesson: Lesson
  canEdit: boolean
  onApply: (next: Partial<Lesson>) => void
}) {
  const t = useT()
  const qc = useQueryClient()
  const url = `/groups/${groupId}/plan/${position}/chat`
  const key = ["lesson-chat", groupId, position]
  const history = useQuery({ queryKey: key, queryFn: () => api.get<Message[]>(url).then((r) => r.data) })
  const [text, setText] = useState("")
  // Qaytarish uchun oldingi holatlar va oxirgi o'zgargan qatorlar (faqat shu ochilgan sahifada)
  const [undo, setUndo] = useState<Lesson[]>([])
  const [lines, setLines] = useState<string[]>([])
  const listRef = useRef<HTMLDivElement>(null)

  const send = useMutation({
    mutationFn: (message: string) => api.post<Reply>(url, { message, ...lesson }).then((r) => r.data),
    onSuccess: async (r) => {
      setText("")
      const next: Partial<Lesson> = {}
      if (r.content !== null) next.content = r.content
      if (r.title !== null) next.title = r.title
      if (Object.keys(next).length) {
        setUndo((u) => [...u, lesson])
        setLines(r.content !== null ? changedLines(lesson.content, r.content) : [])
        onApply(next)
      }
      await qc.invalidateQueries({ queryKey: key })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const count = history.data?.length ?? 0
  useEffect(() => {
    listRef.current?.scrollTo({ top: listRef.current.scrollHeight })
  }, [count, lines, send.isPending])

  const submit = () => {
    if (text.trim() && !send.isPending) send.mutate(text.trim())
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <SparklesIcon className="size-4" />
          {t.lessonChat.title}
        </CardTitle>
        <CardDescription>{t.lessonChat.desc}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {(count > 0 || send.isPending) && (
          <div ref={listRef} className="flex max-h-96 flex-col gap-3 overflow-y-auto">
            {history.data?.map((m) => (
              <div
                key={m.id}
                className={cn(
                  "max-w-[85%] rounded-lg px-3 py-2 text-sm whitespace-pre-wrap",
                  m.role === "user" ? "self-end bg-primary text-primary-foreground" : "self-start bg-muted",
                )}
              >
                {m.content}
                {m.changed && <p className="text-xs text-muted-foreground">{t.lessonChat.changed}</p>}
              </div>
            ))}
            {send.isPending && (
              <>
                <div className="max-w-[85%] self-end rounded-lg bg-primary px-3 py-2 text-sm whitespace-pre-wrap text-primary-foreground">
                  {send.variables}
                </div>
                <div className="flex items-center gap-2 self-start rounded-lg bg-muted px-3 py-2 text-sm">
                  <Spinner />
                  {t.lessonChat.working}
                </div>
              </>
            )}
            {undo.length > 0 && !send.isPending && (
              <div className="flex flex-col gap-2 rounded-lg border p-3">
                {lines.length > 0 && (
                  <div className="flex max-h-40 flex-col gap-1 overflow-y-auto text-sm">
                    <p className="font-medium">{t.lessonChat.newLines}</p>
                    {lines.map((l, i) => (
                      <p key={i} className="rounded bg-primary/10 px-2">
                        {l}
                      </p>
                    ))}
                  </div>
                )}
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="self-start"
                  onClick={() => {
                    onApply(undo[undo.length - 1])
                    setUndo((u) => u.slice(0, -1))
                    setLines([])
                  }}
                >
                  <Undo2Icon data-icon="inline-start" />
                  {t.lessonChat.undo}
                </Button>
              </div>
            )}
          </div>
        )}
        {canEdit && (
          <FieldGroup>
            <Field>
              <LabelInfo htmlFor="lesson-chat" help={t.help.lessonChat}>
                {t.lessonChat.label}
              </LabelInfo>
              <Textarea
                id="lesson-chat"
                rows={3}
                maxLength={2000}
                placeholder={t.lessonChat.placeholder}
                value={text}
                disabled={send.isPending}
                onChange={(e) => setText(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey) {
                    e.preventDefault()
                    submit()
                  }
                }}
              />
            </Field>
            <Button type="button" className="self-end" disabled={!text.trim() || send.isPending} onClick={submit}>
              <SendIcon data-icon="inline-start" />
              {t.lessonChat.send}
            </Button>
          </FieldGroup>
        )}
      </CardContent>
    </Card>
  )
}
