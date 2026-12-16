import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { PlusIcon, Trash2Icon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { PageHeader } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Table, TableBody, TableCell, TableRow } from "@/components/ui/table"
import { api, errorMessage, type Holiday, type Room } from "@/lib/api"
import { date } from "@/lib/format"

export const Route = createFileRoute("/_app/settings")({ component: Settings })

function Settings() {
  return (
    <>
      <PageHeader title="Sozlamalar" description="Xonalar va bayram kunlari" />
      <div className="grid gap-6 lg:grid-cols-2">
        <Rooms />
        <Holidays />
      </div>
    </>
  )
}

function Rooms() {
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
        <CardTitle>Xonalar</CardTitle>
        <CardDescription>Bitta xonaga bir vaqtda ikki guruh qo'yilmaydi</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <form onSubmit={onSubmit} className="flex items-end gap-2">
          <Field className="flex-1">
            <FieldLabel htmlFor="r-name">Nomi</FieldLabel>
            <Input id="r-name" placeholder="101-xona" value={name} onChange={(e) => setName(e.target.value)} required />
          </Field>
          <Field className="w-24">
            <FieldLabel htmlFor="r-cap">Sig'im</FieldLabel>
            <Input id="r-cap" type="number" min={1} value={capacity} onChange={(e) => setCapacity(e.target.value)} />
          </Field>
          <Button type="submit" size="icon" aria-label="Qo'shish">
            <PlusIcon />
          </Button>
        </form>
        <Table>
          <TableBody>
            {data?.map((r) => (
              <TableRow key={r.id}>
                <TableCell className="font-medium">{r.name}</TableCell>
                <TableCell className="text-muted-foreground">{r.capacity} o'rin</TableCell>
                <TableCell className="w-10">
                  <Button variant="ghost" size="icon" aria-label="O'chirish" onClick={() => del.mutate(r.id)}>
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
        <CardTitle>Bayram kunlari</CardTitle>
        <CardDescription>Guruhga start berilganda bu kunlarga dars qo'yilmaydi</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <form onSubmit={onSubmit} className="flex items-end gap-2">
          <Field className="w-40">
            <FieldLabel htmlFor="h-date">Sana</FieldLabel>
            <Input id="h-date" type="date" value={d} onChange={(e) => setD(e.target.value)} required />
          </Field>
          <Field className="flex-1">
            <FieldLabel htmlFor="h-name">Nomi</FieldLabel>
            <Input id="h-name" placeholder="Navro'z" value={name} onChange={(e) => setName(e.target.value)} required />
          </Field>
          <Button type="submit" size="icon" aria-label="Qo'shish">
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
                  <Button variant="ghost" size="icon" aria-label="O'chirish" onClick={() => del.mutate(h.date)}>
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
