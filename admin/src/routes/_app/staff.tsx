import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { PlusIcon, UserCogIcon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { InfoHint, LabelInfo } from "@/components/info-hint"
import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { Field, FieldContent, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { useT } from "@/i18n"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { api, errorMessage, type Person, type Role } from "@/lib/api"
import { auth, creatableRoles } from "@/lib/auth"
import { useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/staff")({ component: Staff })

function Staff() {
  const t = useT()
  const { date } = useFmt()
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
        title={t.staff.title}
        description={t.staff.desc}
        actions={roles.length > 0 && <CreatePersonDialog roles={roles} defaultRole={tab} />}
      />
      <Tabs value={tab} onValueChange={(v) => setTab(v as Role)}>
        <TabsList>
          {(["admin", "manager", "teacher"] as Role[])
            .filter((r) => me?.role === "owner" || r !== "admin")
            .map((r) => (
              <TabsTrigger key={r} value={r}>
                {t.rolesPlural[r as keyof typeof t.rolesPlural]}
              </TabsTrigger>
            ))}
        </TabsList>
      </Tabs>
      {isLoading ? (
        <TableSkeleton />
      ) : !data?.length ? (
        <EmptyState icon={<UserCogIcon />} title={t.staff.empty} />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">{t.staff.fullName}</TableHead>
                  <TableHead>{t.staff.phone}</TableHead>
                  <TableHead>{t.staff.added}</TableHead>
                  {tab === "teacher" && <TableHead>{t.staff.landing}</TableHead>}
                  <TableHead className="pr-4">{t.staff.status}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.map((p) => (
                  <TableRow key={p.id}>
                    <TableCell className="pl-4 font-medium">{p.full_name}</TableCell>
                    <TableCell>{p.phone}</TableCell>
                    <TableCell>{date(p.created_at)}</TableCell>
                    {tab === "teacher" && (
                      <TableCell>
                        {p.show_on_landing ? <Badge>{t.staff.shown}</Badge> : <Badge variant="outline">{t.common.no}</Badge>}
                      </TableCell>
                    )}
                    <TableCell className="pr-4">
                      <StatusBadge status={p.status}>{p.status === "active" ? t.common.active : t.common.inactive}</StatusBadge>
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
  const t = useT()
  const qc = useQueryClient()
  const [open, setOpen] = useState(false)
  const [f, setF] = useState({ full_name: "", phone: "+998", password: "", role: defaultRole, bio: "", show_on_landing: false })
  const create = useMutation({
    mutationFn: () => api.post<Person>("/persons", { ...f, bio: f.bio || null }),
    onSuccess: (r) => {
      toast.success(t.staff.created(t.roles[r.data.role]), { description: t.staff.createdDesc(r.data.phone ?? "") })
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
          {t.staff.add}
        </Button>
      </DialogTrigger>
      <DialogContent>
        <form onSubmit={onSubmit} className="flex flex-col gap-6">
          <DialogHeader>
            <DialogTitle>{t.staff.newTitle}</DialogTitle>
            <DialogDescription>{t.staff.newDesc}</DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Field>
              <LabelInfo help={t.help.staffRole}>{t.staff.role}</LabelInfo>
              <ToggleGroup
                type="single"
                variant="outline"
                value={f.role}
                onValueChange={(v) => v && setF({ ...f, role: v as Role })}
              >
                {roles.map((r) => (
                  <ToggleGroupItem key={r} value={r}>
                    {t.roles[r]}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            </Field>
            <Field>
              <FieldLabel htmlFor="s-name">{t.staff.fullName}</FieldLabel>
              <Input id="s-name" value={f.full_name} onChange={(e) => setF({ ...f, full_name: e.target.value })} required />
            </Field>
            <div className="grid gap-6 sm:grid-cols-2">
              <Field>
                <LabelInfo htmlFor="s-phone" help={t.help.staffPhone}>
                  {t.staff.phone}
                </LabelInfo>
                <Input id="s-phone" type="tel" value={f.phone} onChange={(e) => setF({ ...f, phone: e.target.value })} required />
              </Field>
              <Field>
                <LabelInfo htmlFor="s-pass" help={t.help.staffPassword}>
                  {t.staff.password}
                </LabelInfo>
                <Input
                  id="s-pass"
                  type="password"
                  minLength={6}
                  value={f.password}
                  onChange={(e) => setF({ ...f, password: e.target.value })}
                  required
                />
              </Field>
            </div>
            {f.role === "teacher" && (
              <>
                <Field>
                  <LabelInfo htmlFor="s-bio" help={t.help.staffBio}>
                    {t.staff.bio}
                  </LabelInfo>
                  <Textarea id="s-bio" rows={3} value={f.bio} onChange={(e) => setF({ ...f, bio: e.target.value })} />
                </Field>
                <Field orientation="horizontal">
                  <FieldContent>
                    <div className="flex items-center gap-1">
                      <FieldLabel htmlFor="s-land">{t.staff.showOnLanding}</FieldLabel>
                      <InfoHint help={t.help.staffLanding} />
                    </div>
                    <FieldDescription>{t.staff.showOnLandingDesc}</FieldDescription>
                  </FieldContent>
                  <Switch id="s-land" checked={f.show_on_landing} onCheckedChange={(v) => setF({ ...f, show_on_landing: v })} />
                </Field>
              </>
            )}
          </FieldGroup>
          <DialogFooter>
            <Button type="submit" disabled={create.isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              {t.common.add}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
