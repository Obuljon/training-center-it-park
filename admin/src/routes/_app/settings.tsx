import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { ExternalLinkIcon, KeyRoundIcon, PlusIcon, SendIcon, Trash2Icon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { InfoHint, LabelInfo } from "@/components/info-hint"
import { KeyChat, PROVIDER_NAMES } from "@/components/key-chat"
import { PageHeader } from "@/components/page"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { useT } from "@/i18n"
import { auth } from "@/lib/auth"
import { api, errorMessage, AI_PROVIDERS, PROVIDER_GUIDE, guessProvider, type ApiKey, type ApiKeyProvider, type Holiday, type Room } from "@/lib/api"
import { useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/settings")({ component: Settings })

function Settings() {
  const t = useT()
  const role = auth.getUser()?.role
  const canManageTelegram = role === "owner" || role === "admin"
  const [testKey, setTestKey] = useState("")
  return (
    <>
      <PageHeader title={t.settings.title} description={t.settings.desc} />
      <div className="grid gap-6 lg:grid-cols-2">
        <Rooms />
        <Holidays />
        {canManageTelegram && <TelegramAccount />}
        {canManageTelegram && (
          <ApiKeys
            isOwner={role === "owner"}
            onTest={(id) => {
              setTestKey(id)
              document.getElementById("key-chat")?.scrollIntoView({ behavior: "smooth", block: "start" })
            }}
          />
        )}
        {canManageTelegram && <KeyChat keyId={testKey} onKeyChange={setTestKey} />}
      </div>
    </>
  )
}

function Rooms() {
  const t = useT()
  const qc = useQueryClient()
  const { data } = useQuery({ queryKey: ["rooms"], queryFn: () => api.get<Room[]>("/rooms").then((r) => r.data) })
  const [name, setName] = useState("")
  const [capacity, setCapacity] = useState("15")
  const add = useMutation({
    mutationFn: () => api.post("/rooms", { name, capacity: Number(capacity) }),
    onSuccess: () => {
      setName("")
      qc.invalidateQueries({ queryKey: ["rooms"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const del = useMutation({
    mutationFn: (id: string) => api.delete(`/rooms/${id}`),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["rooms"] }),
    onError: (e) => toast.error(errorMessage(e)),
  })
  const onSubmit = (e: FormEvent) => {
    e.preventDefault()
    add.mutate()
  }
  return (
    <Card>
      <CardHeader>
        <CardTitle>{t.settings.rooms}</CardTitle>
        <CardDescription>{t.settings.roomsDesc}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <form onSubmit={onSubmit} className="flex items-end gap-2">
          <Field className="flex-1">
            <LabelInfo htmlFor="r-name" help={t.help.roomName}>
              {t.settings.roomName}
            </LabelInfo>
            <Input
              id="r-name"
              placeholder={t.settings.roomPlaceholder}
              value={name}
              onChange={(e) => setName(e.target.value)}
              required
            />
          </Field>
          <Field className="w-28">
            <LabelInfo htmlFor="r-cap" help={t.help.roomCapacity}>
              {t.settings.capacity}
            </LabelInfo>
            <Input id="r-cap" type="number" min={1} value={capacity} onChange={(e) => setCapacity(e.target.value)} />
          </Field>
          <Button type="submit" size="icon" aria-label={t.common.add}>
            <PlusIcon />
          </Button>
        </form>
        <Table>
          <TableBody>
            {data?.map((r) => (
              <TableRow key={r.id}>
                <TableCell className="font-medium">{r.name}</TableCell>
                <TableCell className="text-muted-foreground">{t.settings.seats(r.capacity)}</TableCell>
                <TableCell className="w-20">
                  <InfoHint help={t.help.roomDelete} />
                  <Button variant="ghost" size="icon" aria-label={t.common.delete} onClick={() => del.mutate(r.id)}>
                    <Trash2Icon />
                  </Button>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </CardContent>
    </Card>
  )
}

function Holidays() {
  const t = useT()
  const { date } = useFmt()
  const qc = useQueryClient()
  const { data } = useQuery({ queryKey: ["holidays"], queryFn: () => api.get<Holiday[]>("/holidays").then((r) => r.data) })
  const [d, setD] = useState("")
  const [name, setName] = useState("")
  const add = useMutation({
    mutationFn: () => api.post("/holidays", { date: d, name }),
    onSuccess: () => {
      setName("")
      setD("")
      qc.invalidateQueries({ queryKey: ["holidays"] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const del = useMutation({
    mutationFn: (date: string) => api.delete(`/holidays/${date}`),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["holidays"] }),
  })
  const onSubmit = (e: FormEvent) => {
    e.preventDefault()
    add.mutate()
  }
  return (
    <Card>
      <CardHeader>
        <CardTitle>{t.settings.holidays}</CardTitle>
        <CardDescription>{t.settings.holidaysDesc}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <form onSubmit={onSubmit} className="flex items-end gap-2">
          <Field className="w-44">
            <LabelInfo htmlFor="h-date" help={t.help.holidayDate}>
              {t.settings.date}
            </LabelInfo>
            <Input id="h-date" type="date" value={d} onChange={(e) => setD(e.target.value)} required />
          </Field>
          <Field className="flex-1">
            <LabelInfo htmlFor="h-name" help={t.help.holidayName}>
              {t.settings.holidayName}
            </LabelInfo>
            <Input
              id="h-name"
              placeholder={t.settings.holidayPlaceholder}
              value={name}
              onChange={(e) => setName(e.target.value)}
              required
            />
          </Field>
          <Button type="submit" size="icon" aria-label={t.common.add}>
            <PlusIcon />
          </Button>
        </form>
        <Table>
          <TableBody>
            {data?.map((h) => (
              <TableRow key={h.date}>
                <TableCell>{date(h.date)}</TableCell>
                <TableCell className="font-medium">{h.name}</TableCell>
                <TableCell className="w-10">
                  <Button variant="ghost" size="icon" aria-label={t.common.delete} onClick={() => del.mutate(h.date)}>
                    <Trash2Icon />
                  </Button>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </CardContent>
    </Card>
  )
}

/**
 * Yuboruvchi Telegram akkaunt — hozircha faqat joy (TELEGRAM_ENABLED o'chiq).
 * Reja: docs/telegram-account.md (telefon → kod → 2FA, uzish/almashtirish).
 */
function TelegramAccount() {
  const t = useT()
  return (
    <Card aria-disabled="true">
      <CardHeader>
        <CardTitle className="flex items-center gap-1">
          {t.settings.tgTitle}
          <InfoHint help={t.help.tgAccount} />
        </CardTitle>
        <CardDescription>{t.settings.tgDesc}</CardDescription>
        <CardAction>
          <Badge variant="secondary">{t.settings.tgSoon}</Badge>
        </CardAction>
      </CardHeader>
      <CardContent>
        <FieldGroup className="opacity-60">
          <Field orientation="horizontal">
            <FieldLabel>{t.settings.tgStatus}</FieldLabel>
            <FieldDescription>{t.settings.tgNotConnected}</FieldDescription>
          </Field>
          <div className="flex items-end gap-2">
            <Field className="flex-1">
              <FieldLabel htmlFor="tg-phone">{t.settings.tgPhone}</FieldLabel>
              <Input id="tg-phone" type="tel" placeholder="+998 90 123 45 67" disabled />
            </Field>
            <Button type="button" disabled>
              <SendIcon data-icon="inline-start" />
              {t.settings.tgConnect}
            </Button>
          </div>
        </FieldGroup>
      </CardContent>
    </Card>
  )
}


function ApiKeys({ isOwner, onTest }: { isOwner: boolean; onTest: (id: string) => void }) {
  const t = useT()
  const { date } = useFmt()
  const qc = useQueryClient()
  const { data } = useQuery({
    queryKey: ["api-keys"],
    queryFn: () => api.get<ApiKey[]>("/api-keys").then((r) => r.data),
  })
  const [provider, setProvider] = useState<ApiKeyProvider>("anthropic")
  const [label, setLabel] = useState("")
  const [key, setKey] = useState("")
  const [isFree, setIsFree] = useState(false)
  const [endpoint, setEndpoint] = useState("")
  const [model, setModel] = useState("")
  const refresh = () => qc.invalidateQueries({ queryKey: ["api-keys"] })
  const add = useMutation({
    mutationFn: () => api.post("/api-keys", { provider, label, key, is_free: isFree, endpoint: endpoint.trim() || undefined, model: model.trim() || undefined }),
    onSuccess: () => {
      setLabel("")
      setKey("")
      setEndpoint("")
      setModel("")
      toast.success(t.settings.keySaved)
      refresh()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const makeDefault = useMutation({
    mutationFn: (id: string) => api.patch(`/api-keys/${id}`, { is_default: true }),
    onSuccess: () => {
      toast.success(t.settings.keyUpdated)
      refresh()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const setFree = useMutation({
    mutationFn: (v: { id: string; free: boolean }) => api.patch(`/api-keys/${v.id}`, { is_free: v.free }),
    onSuccess: () => {
      toast.success(t.settings.keyFreeUpdated)
      refresh()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const setChat = useMutation({
    mutationFn: (v: { id: string; on: boolean }) => api.patch(`/api-keys/${v.id}`, { use_for_chat: v.on }),
    onSuccess: () => {
      toast.success(t.settings.keyChatUpdated)
      refresh()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const del = useMutation({
    mutationFn: (id: string) => api.delete(`/api-keys/${id}`),
    onSuccess: () => {
      toast.success(t.settings.keyRemoved)
      refresh()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const onSubmit = (e: FormEvent) => {
    e.preventDefault()
    add.mutate()
  }
  return (
    <Card className="lg:col-span-2">
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <KeyRoundIcon className="size-4 text-muted-foreground" />
          {t.settings.keysTitle}
        </CardTitle>
        <CardDescription>{isOwner ? t.settings.keysDescOwner : t.settings.keysDescAdmin}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-6">
        <form onSubmit={onSubmit} autoComplete="off">
          <FieldGroup>
            <Field>
              <LabelInfo help={t.help.apiKeyProvider}>{t.settings.keyProvider}</LabelInfo>
              <ToggleGroup
                type="single"
                variant="outline"
                spacing={2}
                className="flex-wrap justify-start"
                value={provider}
                onValueChange={(v) => v && setProvider(v as ApiKeyProvider)}
              >
                {AI_PROVIDERS.map((p) => (
                  <ToggleGroupItem key={p} value={p}>
                    {PROVIDER_NAMES[p]}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            </Field>
            <Alert>
              <AlertTitle className="flex flex-wrap items-center gap-2">
                {PROVIDER_NAMES[provider]}
                <Badge variant={PROVIDER_GUIDE[provider].free ? "default" : "outline"}>
                  {PROVIDER_GUIDE[provider].free ? t.settings.keyGuideFreeYes : t.settings.keyGuideFreeNo}
                </Badge>
              </AlertTitle>
              <AlertDescription className="flex flex-col gap-2">
                <p>{t.settings.keyGuide[provider]}</p>
                <p>{t.settings.keyGuideWarn}</p>
                <Button asChild variant="outline" size="sm" className="w-fit">
                  <a href={PROVIDER_GUIDE[provider].url} target="_blank" rel="noopener noreferrer">
                    <ExternalLinkIcon data-icon="inline-start" />
                    {t.settings.keyGuideGet}
                  </a>
                </Button>
              </AlertDescription>
            </Alert>
            <div className="flex flex-wrap items-start gap-2">
              <Field className="min-w-72 flex-1">
                <LabelInfo htmlFor="k-endpoint" help={t.help.apiKeyEndpoint}>
                  {t.settings.keyEndpoint}
                </LabelInfo>
                <Input
                  id="k-endpoint"
                  type="url"
                  maxLength={300}
                  spellCheck={false}
                  placeholder={PROVIDER_GUIDE[provider].endpoint}
                  value={endpoint}
                  onChange={(e) => setEndpoint(e.target.value)}
                />
              </Field>
              <Field className="w-64">
                <LabelInfo htmlFor="k-model" help={t.help.apiKeyModel}>
                  {t.settings.keyModel}
                </LabelInfo>
                <Input
                  id="k-model"
                  maxLength={80}
                  spellCheck={false}
                  placeholder={PROVIDER_GUIDE[provider].model}
                  value={model}
                  onChange={(e) => setModel(e.target.value)}
                />
              </Field>
            </div>
            <div className="flex flex-wrap items-end gap-2">
              <Field className="w-56">
                <LabelInfo htmlFor="k-label" help={t.help.apiKeyName}>
                  {t.settings.keyName}
                </LabelInfo>
                <Input
                  id="k-label"
                  maxLength={40}
                  placeholder={t.settings.keyNamePlaceholder}
                  value={label}
                  onChange={(e) => setLabel(e.target.value)}
                  required
                />
              </Field>
              <Field className="min-w-64 flex-1">
                <LabelInfo htmlFor="k-key" help={t.help.apiKeyField}>
                  {t.settings.keyLabel}
                </LabelInfo>
                <Input
                  id="k-key"
                  type="password"
                  autoComplete="new-password"
                  spellCheck={false}
                  placeholder={t.settings.keyPlaceholder}
                  value={key}
                  onChange={(e) => {
                    setKey(e.target.value)
                    const g = guessProvider(e.target.value)
                    if (g) setProvider(g)
                  }}
                  required
                />
              </Field>
              <Field orientation="horizontal" className="w-auto items-center">
                <Switch id="k-free" checked={isFree} onCheckedChange={setIsFree} />
                <LabelInfo htmlFor="k-free" help={t.help.apiKeyFree}>
                  {t.settings.keyFreeLabel}
                </LabelInfo>
              </Field>
              <Button type="submit" disabled={!label.trim() || !key.trim() || add.isPending}>
                <PlusIcon data-icon="inline-start" />
                {t.settings.keyAdd}
              </Button>
            </div>
          </FieldGroup>
        </form>

        {data && data.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t.settings.keyEmpty}</p>
        ) : (
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>{t.settings.keyColName}</TableHead>
                <TableHead>{t.settings.keyColProvider}</TableHead>
                <TableHead>{t.settings.keyColEndpoint}</TableHead>
                <TableHead>{t.settings.keyColKey}</TableHead>
                <TableHead>{t.settings.keyColAdded}</TableHead>
                <TableHead className="w-48" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {data?.map((k) => (
                <TableRow key={k.id}>
                  <TableCell className="font-medium">
                    <span className="flex items-center gap-2">
                      {k.label}
                      {k.is_free && <Badge variant="secondary">{t.settings.keyFree}</Badge>}
                      {k.use_for_chat && (
                        <>
                          <Badge variant="outline">{t.settings.keyChatBadge}</Badge>
                          <InfoHint help={t.help.apiKeyChat} />
                        </>
                      )}
                      {k.is_default && (
                        <>
                          <Badge>{t.settings.keyDefault}</Badge>
                          <InfoHint help={t.help.apiKeyDefault} />
                        </>
                      )}
                    </span>
                  </TableCell>
                  <TableCell>{PROVIDER_NAMES[k.provider]}</TableCell>
                  <TableCell className="max-w-64 text-xs">
                    <div className="font-mono">{k.model ?? PROVIDER_GUIDE[k.provider].model}</div>
                    <div className="truncate text-muted-foreground" title={k.endpoint ?? PROVIDER_GUIDE[k.provider].endpoint}>
                      {k.endpoint ?? `${PROVIDER_GUIDE[k.provider].endpoint} (${t.settings.keyDefaultShort})`}
                    </div>
                  </TableCell>
                  <TableCell className="font-mono text-muted-foreground">••••{k.hint}</TableCell>
                  <TableCell className="text-muted-foreground">{date(k.created_at)}</TableCell>
                  <TableCell>
                    <div className="flex justify-end gap-1">
                      <Button
                        type="button"
                        variant={k.use_for_chat ? "secondary" : "outline"}
                        size="sm"
                        disabled={setChat.isPending}
                        onClick={() => setChat.mutate({ id: k.id, on: !k.use_for_chat })}
                      >
                        {k.use_for_chat ? t.settings.keyChatUnuse : t.settings.keyChatUse}
                      </Button>
                      <Button type="button" variant="outline" size="sm" onClick={() => onTest(k.id)}>
                        {t.keyChat.testKey}
                      </Button>
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        disabled={setFree.isPending}
                        onClick={() => setFree.mutate({ id: k.id, free: !k.is_free })}
                      >
                        {k.is_free ? t.settings.keyUnmarkFree : t.settings.keyMarkFree}
                      </Button>
                      {!k.is_default && (
                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          disabled={makeDefault.isPending}
                          onClick={() => makeDefault.mutate(k.id)}
                        >
                          {t.settings.keyMakeDefault}
                        </Button>
                      )}
                      <AlertDialog>
                        <AlertDialogTrigger asChild>
                          <Button type="button" variant="ghost" size="icon" aria-label={t.settings.keyRemove}>
                            <Trash2Icon />
                          </Button>
                        </AlertDialogTrigger>
                        <AlertDialogContent>
                          <AlertDialogHeader>
                            <AlertDialogTitle>{t.settings.keyRemoveTitle}</AlertDialogTitle>
                            <AlertDialogDescription>
                              {k.label} · {PROVIDER_NAMES[k.provider]} · ••••{k.hint}
                              <br />
                              {t.settings.keyRemoveDesc}
                            </AlertDialogDescription>
                          </AlertDialogHeader>
                          <AlertDialogFooter>
                            <AlertDialogCancel>{t.settings.keyCancel}</AlertDialogCancel>
                            <AlertDialogAction onClick={() => del.mutate(k.id)}>{t.settings.keyRemove}</AlertDialogAction>
                          </AlertDialogFooter>
                        </AlertDialogContent>
                      </AlertDialog>
                    </div>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
        <p className="text-sm text-muted-foreground">{t.settings.keyWriteOnly}</p>
      </CardContent>
    </Card>
  )
}
