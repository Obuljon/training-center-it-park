import { useMutation, useQuery } from "@tanstack/react-query"
import { MessageSquareIcon, RotateCcwIcon, SendIcon, ZapIcon } from "lucide-react"
import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react"

import { InfoHint, LabelInfo } from "@/components/info-hint"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldGroup } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Textarea } from "@/components/ui/textarea"
import { useT } from "@/i18n"
import { api, errorMessage, PROVIDER_GUIDE, type ApiKey, type KeyChatMsg, type KeyChatResult } from "@/lib/api"

export const PROVIDER_NAMES: Record<ApiKey["provider"], string> = {
  anthropic: "Anthropic (Claude)",
  openai: "OpenAI (GPT)",
  gemini: "Google Gemini",
  mistral: "Mistral",
  deepseek: "DeepSeek",
  groq: "Groq",
}

function hostOf(url: string) {
  try {
    return new URL(url).host
  } catch {
    return url
  }
}

/** Suhbat elementi: foydalanuvchi, javob yoki xato (xato modelga qayta yuborilmaydi) */
type Item =
  | { kind: "user"; content: string }
  | { kind: "bot"; content: string; model: string; url: string; ms: number }
  | { kind: "error"; result: KeyChatResult }

/**
 * Saqlangan API kalit ishlayaptimi — shu kalit bilan haqiqiy chat. Kalit tanlanadi, xabar yuboriladi:
 * javob kelsa — kalit to'g'ri sozlangan; kelmasa — xato sababi (noto'g'ri kalit, limit, model yo'q...) ko'rsatiladi.
 */
export function KeyChat({ keyId, onKeyChange }: { keyId: string; onKeyChange: (id: string) => void }) {
  const t = useT()
  const { data: keys } = useQuery({
    queryKey: ["api-keys"],
    queryFn: () => api.get<ApiKey[]>("/api-keys").then((r) => r.data),
  })
  const [model, setModel] = useState("")
  const [text, setText] = useState("")
  const [items, setItems] = useState<Item[]>([])
  const endRef = useRef<HTMLDivElement>(null)
  const selected = keys?.find((k) => k.id === keyId)

  // o'chirilgan kalit tanlangan bo'lib qolmasin
  useEffect(() => {
    if (keys && keyId && !keys.some((k) => k.id === keyId)) onKeyChange("")
  }, [keys, keyId, onKeyChange])
  useEffect(() => {
    endRef.current?.scrollIntoView({ block: "nearest" })
  }, [items.length])

  const send = useMutation({
    mutationFn: (messages: KeyChatMsg[]) =>
      api.post<KeyChatResult>(`/api-keys/${keyId}/chat`, { messages, model: model.trim() || undefined }).then((r) => r.data),
    onSuccess: (r) =>
      setItems((cur) => [
        ...cur,
        r.ok && r.reply ? { kind: "bot", content: r.reply, model: r.model, url: r.url, ms: r.ms } : { kind: "error", result: r },
      ]),
    onError: (e) =>
      setItems((cur) => [
        ...cur,
        {
          kind: "error",
          result: { ok: false, reply: null, error: "server", http_status: null, detail: errorMessage(e), model, url: "", ms: 0 },
        },
      ]),
  })

  const submit = (content: string) => {
    const c = content.trim()
    if (!c || !keyId || send.isPending) return
    const next: Item[] = [...items, { kind: "user", content: c }]
    setItems(next)
    setText("")
    // modelga faqat haqiqiy suhbat ketadi (xatolar emas); oxirgi 20 ta xabar
    const msgs = next
      .flatMap((i): KeyChatMsg[] =>
        i.kind === "user" ? [{ role: "user", content: i.content }] : i.kind === "bot" ? [{ role: "assistant", content: i.content }] : [],
      )
      .slice(-20)
    send.mutate(msgs)
  }
  const onSubmit = (e: FormEvent) => {
    e.preventDefault()
    submit(text)
  }
  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault()
      submit(text)
    }
  }
  const reset = () => {
    setItems([])
    setText("")
  }
  const lastOk = [...items].reverse().find((i) => i.kind !== "user")

  return (
    <Card id="key-chat" className="lg:col-span-2">
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <MessageSquareIcon className="size-4 text-muted-foreground" />
          {t.keyChat.title}
        </CardTitle>
        <CardDescription>{t.keyChat.desc}</CardDescription>
        <CardAction>
          <Button type="button" variant="outline" size="sm" onClick={reset} disabled={items.length === 0}>
            <RotateCcwIcon data-icon="inline-start" />
            {t.keyChat.reset}
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {keys && keys.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t.keyChat.noKeys}</p>
        ) : (
          <>
            <FieldGroup>
              <div className="flex flex-wrap items-end gap-2">
                <Field className="min-w-64 flex-1">
                  <LabelInfo help={t.help.keyChatKey}>{t.keyChat.pickKey}</LabelInfo>
                  <Select
                    value={keyId}
                    onValueChange={(v) => {
                      onKeyChange(v)
                      reset()
                    }}
                  >
                    <SelectTrigger className="w-full">
                      <SelectValue placeholder={t.keyChat.pickPlaceholder} />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectGroup>
                        {keys?.map((k) => (
                          <SelectItem key={k.id} value={k.id}>
                            {k.label} · {PROVIDER_NAMES[k.provider]} · ••••{k.hint}
                          </SelectItem>
                        ))}
                      </SelectGroup>
                    </SelectContent>
                  </Select>
                </Field>
                <Field className="w-64">
                  <LabelInfo htmlFor="kc-model" help={t.help.keyChatModel}>
                    {t.keyChat.model}
                  </LabelInfo>
                  <Input
                    id="kc-model"
                    maxLength={80}
                    spellCheck={false}
                    placeholder={selected ? (selected.model ?? PROVIDER_GUIDE[selected.provider].model) : t.keyChat.modelPlaceholder}
                    value={model}
                    onChange={(e) => setModel(e.target.value)}
                  />
                </Field>
              </div>
            </FieldGroup>

            <div
              className="flex min-h-48 max-h-96 flex-col gap-3 overflow-y-auto rounded-lg border bg-muted/30 p-3"
              role="log"
              aria-live="polite"
            >
              {items.length === 0 && (
                <p className="m-auto max-w-md text-center text-sm text-muted-foreground">
                  {keyId ? t.keyChat.empty : t.keyChat.emptyPick}
                </p>
              )}
              {items.map((i, n) =>
                i.kind === "user" ? (
                  <div key={n} className="ml-auto max-w-[85%] rounded-2xl rounded-br-sm bg-primary px-3 py-2 text-sm text-primary-foreground">
                    <p className="whitespace-pre-wrap">{i.content}</p>
                  </div>
                ) : i.kind === "bot" ? (
                  <div key={n} className="flex max-w-[85%] flex-col gap-1">
                    <div className="rounded-2xl rounded-bl-sm border bg-card px-3 py-2 text-sm">
                      <p className="whitespace-pre-wrap">{i.content}</p>
                    </div>
                    <span className="px-1 text-xs text-muted-foreground">
                      {i.model} · {hostOf(i.url)} · {(i.ms / 1000).toFixed(1)} s
                    </span>
                  </div>
                ) : (
                  <Alert key={n} variant="destructive" className="max-w-[90%]">
                    <AlertTitle>{t.keyChat.errors[i.result.error ?? "provider_error"]}</AlertTitle>
                    <AlertDescription className="flex flex-col gap-1">
                      <span>{t.keyChat.errorHints[i.result.error ?? "provider_error"]}</span>
                      {(i.result.http_status || i.result.detail) && (
                        <code className="break-words text-xs">
                          {[i.result.http_status, i.result.detail].filter(Boolean).join(" · ")}
                        </code>
                      )}
                    </AlertDescription>
                  </Alert>
                ),
              )}
              {send.isPending && (
                <div className="flex items-center gap-2 text-sm text-muted-foreground">
                  <Spinner /> {t.keyChat.waiting}
                </div>
              )}
              <div ref={endRef} />
            </div>

            {lastOk && (
              <div className="flex items-center gap-2 text-sm">
                <Badge variant={lastOk.kind === "bot" ? "default" : "destructive"}>
                  {lastOk.kind === "bot" ? t.keyChat.statusOk : t.keyChat.statusFail}
                </Badge>
                {selected && (
                  <span className="text-muted-foreground">
                    {selected.label} · {PROVIDER_NAMES[selected.provider]}
                  </span>
                )}
                <InfoHint help={t.help.keyChatResult} />
              </div>
            )}

            <form onSubmit={onSubmit} className="flex flex-col gap-2">
              <Textarea
                aria-label={t.keyChat.inputLabel}
                rows={2}
                maxLength={4000}
                placeholder={t.keyChat.inputPlaceholder}
                value={text}
                onChange={(e) => setText(e.target.value)}
                onKeyDown={onKey}
                disabled={!keyId}
              />
              <div className="flex flex-wrap justify-end gap-2">
                <Button type="button" variant="outline" disabled={!keyId || send.isPending} onClick={() => submit(t.keyChat.quickText)}>
                  <ZapIcon data-icon="inline-start" />
                  {t.keyChat.quick}
                </Button>
                <Button type="submit" disabled={!keyId || !text.trim() || send.isPending}>
                  <SendIcon data-icon="inline-start" />
                  {t.keyChat.send}
                </Button>
              </div>
            </form>
          </>
        )}
      </CardContent>
    </Card>
  )
}
