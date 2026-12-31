import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { ChevronDownIcon, ChevronUpIcon, ChevronsUpIcon, KeyRoundIcon, PlusIcon, Trash2Icon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { InfoHint, LabelInfo } from "@/components/info-hint"
import { KeyChat, PROVIDER_NAMES } from "@/components/key-chat"
import { PageHeader } from "@/components/page"
import { TelegramAccount } from "@/components/telegram-account"
import { TtsVoices } from "@/components/tts-voices"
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
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { useT } from "@/i18n"
import { auth } from "@/lib/auth"
import { api, errorMessage, PROVIDER_GUIDE, type ApiKey, type Holiday, type Room } from "@/lib/api"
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
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <Rooms />
        <Holidays />
        {canManageTelegram && <TelegramAccount />}
        {canManageTelegram && <TtsVoices />}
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
function ApiKeys({ isOwner, onTest }: { isOwner: boolean; onTest: (id: string) => void }) {
  const t = useT()
  const { date } = useFmt()
  const qc = useQueryClient()
  const { data } = useQuery({
    queryKey: ["api-keys"],
    queryFn: () => api.get<ApiKey[]>("/api-keys").then((r) => r.data),
  })
  const refresh = () => qc.invalidateQueries({ queryKey: ["api-keys"] })
  const move = useMutation({
    mutationFn: (v: { id: string; to: "top" | "up" | "down" }) => api.post<ApiKey[]>(`/api-keys/${v.id}/move`, { to: v.to }).then((r) => r.data),
    onSuccess: (rows) => {
      qc.setQueryData(["api-keys"], rows)
      toast.success(t.settings.keyMoved)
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
  return (
    <Card className="lg:col-span-2">
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <KeyRoundIcon className="size-4 text-muted-foreground" />
          {t.settings.keysTitle}
        </CardTitle>
        <CardDescription>{isOwner ? t.settings.keysDescOwner : t.settings.keysDescAdmin}</CardDescription>
        <CardAction>
          <Button asChild size="sm">
            <Link to="/settings/api-keys/new">
              <PlusIcon data-icon="inline-start" />
              {t.settings.keyNew}
            </Link>
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-6">
        {data && data.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t.settings.keyEmpty}</p>
        ) : (
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead className="w-40">
                  <span className="flex items-center gap-1">
                    {t.settings.keyColOrder}
                    <InfoHint help={t.help.apiKeyOrder} />
                  </span>
                </TableHead>
                <TableHead>{t.settings.keyColName}</TableHead>
                <TableHead>{t.settings.keyColProvider}</TableHead>
                <TableHead>{t.settings.keyColEndpoint}</TableHead>
                <TableHead>{t.settings.keyColKey}</TableHead>
                <TableHead>{t.settings.keyColAdded}</TableHead>
                <TableHead className="w-48" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {data?.map((k, i) => (
                <TableRow key={k.id}>
                  <TableCell>
                    <div className="flex items-center gap-1">
                      <span className="w-6 text-muted-foreground tabular-nums">{i + 1}</span>
                      {(
                        [
                          ["top", ChevronsUpIcon, t.settings.keyMoveTop, i === 0],
                          ["up", ChevronUpIcon, t.settings.keyMoveUp, i === 0],
                          ["down", ChevronDownIcon, t.settings.keyMoveDown, i === data.length - 1],
                        ] as const
                      ).map(([to, Icon, title, off]) => (
                        <Button
                          key={to}
                          type="button"
                          variant="ghost"
                          size="icon"
                          aria-label={`${title}: ${k.label}`}
                          title={title}
                          disabled={off || move.isPending}
                          onClick={() => move.mutate({ id: k.id, to })}
                        >
                          <Icon />
                        </Button>
                      ))}
                    </div>
                  </TableCell>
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
