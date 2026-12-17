import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { PlusIcon, SendIcon, Trash2Icon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { InfoHint, LabelInfo } from "@/components/info-hint"
import { PageHeader } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Table, TableBody, TableCell, TableRow } from "@/components/ui/table"
import { useT } from "@/i18n"
import { auth } from "@/lib/auth"
import { api, errorMessage, type Holiday, type Room } from "@/lib/api"
import { useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/settings")({ component: Settings })

function Settings() {
  const t = useT()
  const role = auth.getUser()?.role
  const canManageTelegram = role === "owner" || role === "admin"
  return (
    <>
      <PageHeader title={t.settings.title} description={t.settings.desc} />
      <div className="grid gap-6 lg:grid-cols-2">
        <Rooms />
        <Holidays />
        {canManageTelegram && <TelegramAccount />}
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
