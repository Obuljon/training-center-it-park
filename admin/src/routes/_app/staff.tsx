import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { PlusIcon, UserCogIcon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { Field, FieldContent, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { api, errorMessage, type Person, type Role } from "@/lib/api"
import { auth, creatableRoles } from "@/lib/auth"
import { ROLE_LABEL, date } from "@/lib/format"

export const Route = createFileRoute("/_app/staff")({ component: Staff })

function Staff() {
  const me = auth.getUser()
  const roles = creatableRoles(me?.role)
  const [tab, setTab] = useState<Role>(roles.includes("teacher") ? "teacher" : roles[0])
  const { data, isLoading } = useQuery({
    queryKey: ["persons", tab],
    queryFn: () => api.get<Person[]>("/persons", { params: { role: tab } }).then((r) => r.data),
  })

  return (
    <>
      <PageHeader
        title="Xodimlar"
        description="Owner → admin → manager → o'qituvchi: har kim o'zidan quyidagilarni qo'shadi"
        actions={roles.length > 0 && <CreatePersonDialog roles={roles} defaultRole={tab} />}
      />
      <Tabs value={tab} onValueChange={(v) => setTab(v as Role)}>
        <TabsList>
          {(["admin", "manager", "teacher"] as Role[])
            .filter((r) => me?.role === "owner" || r !== "admin")
            .map((r) => (
              <TabsTrigger key={r} value={r}>
                {ROLE_LABEL[r]}lar
              </TabsTrigger>
            ))}
        </TabsList>
      </Tabs>
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<UserCogIcon />} title="Hali hech kim yo'q" />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">F.I.Sh.</TableHead>
                  <TableHead>Telefon</TableHead>
                  <TableHead>Qo'shilgan</TableHead>
                  {tab === "teacher" && <TableHead>Landing</TableHead>}
                  <TableHead className="pr-4">Holat</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.map((p) => (
                  <TableRow key={p.id}>
                    <TableCell className="pl-4 font-medium">{p.full_name}</TableCell>
                    <TableCell>{p.phone}</TableCell>
                    <TableCell>{date(p.created_at)}</TableCell>
                    {tab === "teacher" && (
                      <TableCell>{p.show_on_landing ? <Badge>Ko'rinadi</Badge> : <Badge variant="outline">Yo'q</Badge>}</TableCell>
                    )}
                    <TableCell className="pr-4">
                      <StatusBadge status={p.status}>{p.status === "active" ? "Faol" : "Nofaol"}</StatusBadge>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      )}
    </>
  )
}

function CreatePersonDialog({ roles, defaultRole }: { roles: Role[]; defaultRole: Role }) {
  const qc = useQueryClient()
  const [open, setOpen] = useState(false)
  const [f, setF] = useState({ full_name: "", phone: "+998", password: "", role: defaultRole, bio: "", show_on_landing: false })
  const create = useMutation({
    mutationFn: () => api.post<Person>("/persons", { ...f, bio: f.bio || null }),
    onSuccess: (r) => {
      toast.success(`${ROLE_LABEL[r.data.role]} qo'shildi`, { description: `Login: ${r.data.phone}` })
      qc.invalidateQueries({ queryKey: ["persons"] })
      setOpen(false)
      setF((s) => ({ ...s, full_name: "", phone: "+998", password: "", bio: "" }))
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const onSubmit = (e: FormEvent) => {
    e.preventDefault()
    create.mutate()
  }

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button>
          <PlusIcon data-icon="inline-start" />
          Xodim qo'shish
        </Button>
      </DialogTrigger>
      <DialogContent>
        <form onSubmit={onSubmit} className="flex flex-col gap-6">
          <DialogHeader>
            <DialogTitle>Yangi xodim</DialogTitle>
            <DialogDescription>Telefon raqam va parol bilan tizimga kiradi</DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Field>
              <FieldLabel>Rol</FieldLabel>
              <ToggleGroup type="single" variant="outline" value={f.role} onValueChange={(v) => v && setF({ ...f, role: v as Role })}>
                {roles.map((r) => (
                  <ToggleGroupItem key={r} value={r}>
                    {ROLE_LABEL[r]}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            </Field>
            <Field>
              <FieldLabel htmlFor="s-name">F.I.Sh.</FieldLabel>
              <Input id="s-name" value={f.full_name} onChange={(e) => setF({ ...f, full_name: e.target.value })} required />
            </Field>
            <div className="grid gap-6 sm:grid-cols-2">
              <Field>
                <FieldLabel htmlFor="s-phone">Telefon</FieldLabel>
                <Input id="s-phone" type="tel" value={f.phone} onChange={(e) => setF({ ...f, phone: e.target.value })} required />
              </Field>
              <Field>
                <FieldLabel htmlFor="s-pass">Parol</FieldLabel>
                <Input id="s-pass" type="password" minLength={6} value={f.password} onChange={(e) => setF({ ...f, password: e.target.value })} required />
              </Field>
            </div>
            {f.role === "teacher" && (
              <>
                <Field>
                  <FieldLabel htmlFor="s-bio">Qisqacha (landing uchun)</FieldLabel>
                  <Textarea id="s-bio" rows={3} value={f.bio} onChange={(e) => setF({ ...f, bio: e.target.value })} />
                </Field>
                <Field orientation="horizontal">
                  <FieldContent>
                    <FieldLabel htmlFor="s-land">Landingda ko'rsatish</FieldLabel>
                    <FieldDescription>"O'qituvchilarimiz" bo'limida chiqadi</FieldDescription>
                  </FieldContent>
                  <Switch id="s-land" checked={f.show_on_landing} onCheckedChange={(v) => setF({ ...f, show_on_landing: v })} />
                </Field>
              </>
            )}
          </FieldGroup>
          <DialogFooter>
            <Button type="submit" disabled={create.isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              Qo'shish
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
