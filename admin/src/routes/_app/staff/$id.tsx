import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link, createFileRoute, useNavigate } from "@tanstack/react-router"
import {
  ArrowLeftIcon,
  CheckIcon,
  CopyIcon,
  HistoryIcon,
  KeyRoundIcon,
  PencilIcon,
  PowerIcon,
  ShieldIcon,
  Trash2Icon,
  UserXIcon,
} from "lucide-react"
import { useState, type ReactNode } from "react"
import { toast } from "sonner"

import { InfoHint, LabelInfo, TitleInfo } from "@/components/info-hint"
import { EmptyState, StatusBadge, TableSkeleton } from "@/components/page"
import { TeacherGroups } from "@/components/assign-groups"
import { DeletionBadge } from "@/components/deletion"
import { DevicesCard } from "@/components/devices-card"
import { TwoFactorReset } from "@/components/two-factor-reset"
import { StaffSheet } from "@/components/staff-sheet"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from "@/components/ui/input-group"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { useT } from "@/i18n"
import { api, errorMessage, type AuditRow, type Page, type Person, type PersonDetail } from "@/lib/api"
import { auth, canManage, isStaff } from "@/lib/auth"
import { useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/staff/$id")({ component: StaffDetailPage })

type Dialogs = "edit" | "deactivate" | "reset" | "delete" | null

function StaffDetailPage() {
  const t = useT()
  const { id } = Route.useParams()
  const { date, dateTime } = useFmt()
  const me = auth.getUser()
  const qc = useQueryClient()
  const [dialog, setDialog] = useState<Dialogs>(null)
  const [tempPassword, setTempPassword] = useState<string | null>(null)

  const detail = useQuery({
    queryKey: ["person", id],
    queryFn: () => api.get<PersonDetail>(`/persons/${id}`).then((r) => r.data),
    retry: false,
  })
  const audit = useQuery({
    queryKey: ["person", id, "audit"],
    queryFn: () => api.get<AuditRow[]>(`/persons/${id}/audit`).then((r) => r.data),
    // Tarix faqat shu odamni boshqara oladiganlarga (menejer o'qituvchini faqat ko'radi)
    enabled: detail.isSuccess && !!detail.data && (detail.data.id === me?.id || canManage(me?.role, detail.data.role)),
  })
  const p = detail.data
  const manageable = !!p && p.id !== me?.id && canManage(me?.role, p.role)
  const refresh = () => {
    qc.invalidateQueries({ queryKey: ["person", id] })
    qc.invalidateQueries({ queryKey: ["persons"] })
  }

  const activate = useMutation({
    mutationFn: () => api.patch(`/persons/${id}`, { status: "active" }),
    onSuccess: () => {
      toast.success(t.staffDetail.activated)
      refresh()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const reset = useMutation({
    mutationFn: () => api.post<{ temporary_password: string }>(`/persons/${id}/reset-password`).then((r) => r.data),
    onSuccess: (r) => {
      setDialog(null)
      setTempPassword(r.temporary_password)
      refresh()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  if (detail.isLoading) {
    return (
      <div className="flex flex-col gap-6">
        <Skeleton className="h-8 w-64" />
        <div className="grid gap-4 lg:grid-cols-3">
          <Skeleton className="h-48 lg:col-span-2" />
          <Skeleton className="h-48" />
        </div>
        <TableSkeleton />
      </div>
    )
  }
  if (!p) {
    return (
      <EmptyState icon={<UserXIcon />} title={t.staffDetail.notFound} description={errorMessage(detail.error)}>
        <Button variant="outline" asChild>
          <Link to="/staff">
            <ArrowLeftIcon data-icon="inline-start" />
            {t.staffDetail.back}
          </Link>
        </Button>
      </EmptyState>
    )
  }

  const isManager = p.role === "manager"
  const needsTransfer = isManager && p.stats.open_groups > 0

  return (
    <>
      <div className="flex flex-col gap-4">
        <Button variant="ghost" size="sm" className="self-start" asChild>
          {p.role === "admin" ? (
            <Link to="/admins">
              <ArrowLeftIcon data-icon="inline-start" />
              {t.nav.admins}
            </Link>
          ) : (
            <Link {...(p.role === "teacher" ? { to: "/teachers" } : { to: "/staff", search: { role: p.role } })}>
              <ArrowLeftIcon data-icon="inline-start" />
              {p.role === "teacher" ? t.nav.teachers : t.staffDetail.back}
            </Link>
          )}
        </Button>
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex flex-col gap-2">
            <h1 className="text-2xl font-semibold tracking-tight">{p.full_name}</h1>
            <div className="flex flex-wrap items-center gap-2">
              <Badge variant="secondary">{t.roles[p.role]}</Badge>
              <StatusBadge status={p.status}>{p.status === "active" ? t.common.active : t.common.inactive}</StatusBadge>
              {p.must_change_password && <Badge variant="outline">{t.staff.mustChange}</Badge>}
              {p.deletion_at && <DeletionBadge personId={p.id} at={p.deletion_at} canCancel={me?.role === "owner"} />}
            </div>
          </div>
          {manageable && (
            <div className="flex flex-wrap gap-2">
              <Button variant="outline" onClick={() => setDialog("edit")}>
                <PencilIcon data-icon="inline-start" />
                {t.staffDetail.edit}
              </Button>
              {p.status === "active" ? (
                <Button variant="outline" onClick={() => setDialog("deactivate")}>
                  <PowerIcon data-icon="inline-start" />
                  {t.staffDetail.deactivate}
                </Button>
              ) : (
                <Button variant="outline" onClick={() => activate.mutate()} disabled={activate.isPending}>
                  {activate.isPending ? <Spinner data-icon="inline-start" /> : <PowerIcon data-icon="inline-start" />}
                  {t.staffDetail.activate}
                </Button>
              )}
              <TwoFactorReset person={p} />
              <Button variant="outline" onClick={() => setDialog("reset")}>
                <KeyRoundIcon data-icon="inline-start" />
                {t.staffDetail.resetPassword}
              </Button>
              <Button variant="destructive" onClick={() => setDialog("delete")}>
                <Trash2Icon data-icon="inline-start" />
                {t.staffDetail.delete}
              </Button>
            </div>
          )}
          {p.role === "owner" && (
            <p className="flex items-center gap-2 text-sm text-muted-foreground">
              <ShieldIcon className="size-4" />
              {t.staffDetail.ownerNote}
            </p>
          )}
        </div>
      </div>

      <div className="grid gap-4 lg:grid-cols-3">
        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle>{t.staffDetail.profile}</CardTitle>
          </CardHeader>
          <CardContent>
            <dl className="grid gap-4 sm:grid-cols-2">
              <Item label={t.staff.login}>
                <span className="font-mono">{p.username ?? "—"}</span>
              </Item>
              <Item label={t.staff.phone}>{p.phone ?? "—"}</Item>
              <Item label={t.staff.language}>{t.lang[p.language]}</Item>
              <Item label={t.staff.lastLogin}>{p.last_login_at ? dateTime(p.last_login_at) : t.staff.never}</Item>
              <Item label={t.staffDetail.createdAt}>{date(p.created_at)}</Item>
              <Item label={t.staffDetail.createdBy}>{p.stats.created_by_name ?? "—"}</Item>
            </dl>
          </CardContent>
        </Card>
        <Card>
          <CardHeader>
            <CardTitle>{t.staffDetail.stats}</CardTitle>
          </CardHeader>
          <CardContent>
            <dl className="grid grid-cols-3 gap-4 lg:grid-cols-1">
              <Stat label={t.staffDetail.createdCount} value={p.stats.created_count} />
              {(p.role === "admin" || p.role === "owner") && (
                <Stat label={t.staffDetail.managersCreated} value={p.stats.managers_created} />
              )}
              {p.role !== "teacher" && <Stat label={t.staffDetail.openGroups} value={p.stats.open_groups} />}
            </dl>
          </CardContent>
        </Card>
      </div>

      {p.role === "teacher" && <TeacherGroups teacherId={p.id} canAssign={isStaff(me?.role)} />}

      {(manageable || p.id === me?.id) && (
      <Card>
        <CardHeader>
          <CardTitle>
            <TitleInfo help={t.help.staffAudit}>{t.staffDetail.audit}</TitleInfo>
          </CardTitle>
          <CardDescription>{t.staffDetail.auditDesc}</CardDescription>
        </CardHeader>
        <CardContent>
          {audit.isLoading ? (
            <TableSkeleton rows={3} />
          ) : !audit.data?.length ? (
            <EmptyState icon={<HistoryIcon />} title={t.staffDetail.auditEmpty} />
          ) : (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{t.staffDetail.auditWhen}</TableHead>
                  <TableHead>{t.staffDetail.auditWho}</TableHead>
                  <TableHead>{t.staffDetail.auditWhat}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {audit.data.map((a) => (
                  <TableRow key={a.id}>
                    <TableCell className="align-top whitespace-nowrap text-muted-foreground tabular-nums">
                      {dateTime(a.created_at)}
                    </TableCell>
                    <TableCell className="align-top">{a.actor_name ?? t.staffDetail.system}</TableCell>
                    <TableCell className="align-top whitespace-normal">
                      <AuditText row={a} subjectId={p.id} />
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>
      )}

      {(manageable || p.id === me?.id) && <DevicesCard personId={p.id === me?.id ? undefined : p.id} />}

      <StaffSheet open={dialog === "edit"} onOpenChange={(v) => setDialog(v ? "edit" : null)} mode="edit" person={p} />

      <DeactivateDialog
        open={dialog === "deactivate"}
        onOpenChange={(v) => setDialog(v ? "deactivate" : null)}
        person={p}
        needsTransfer={needsTransfer}
        onDone={refresh}
      />
      <DeleteDialog
        open={dialog === "delete"}
        onOpenChange={(v) => setDialog(v ? "delete" : null)}
        person={p}
        needsTransfer={needsTransfer}
      />

      <AlertDialog open={dialog === "reset"} onOpenChange={(v) => setDialog(v ? "reset" : null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle className="flex items-center gap-1">
              {t.staffDetail.resetTitle}
              <InfoHint help={t.help.staffResetPassword} />
            </AlertDialogTitle>
            <AlertDialogDescription>{t.staffDetail.resetDesc}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
            <Button onClick={() => reset.mutate()} disabled={reset.isPending}>
              {reset.isPending && <Spinner data-icon="inline-start" />}
              {t.staffDetail.resetPassword}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <TempPasswordDialog password={tempPassword} onClose={() => setTempPassword(null)} />
    </>
  )
}

function Item({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <dt className="text-sm text-muted-foreground">{label}</dt>
      <dd className="text-sm font-medium">{children}</dd>
    </div>
  )
}

function Stat({ label, value }: { label: string; value: number }) {
  return (
    <div className="flex flex-col gap-1">
      <dt className="text-sm text-muted-foreground">{label}</dt>
      <dd className="text-2xl font-semibold tabular-nums">{value}</dd>
    </div>
  )
}

/** Audit yozuvi: "Kim — amal (obyekt): maydon: eski → yangi". Parollar hech qachon yozilmaydi. */
function AuditText({ row, subjectId }: { row: AuditRow; subjectId: string }) {
  const t = useT()
  const d = t.staffDetail
  const action = d.actions[row.action] ?? row.action
  const entity = d.entities[row.entity] ?? row.entity
  const about = row.entity === "person" && row.entity_id === subjectId
  const show = (v: unknown) => {
    if (v === null || v === undefined || v === "") return "—"
    if (typeof v === "boolean") return v ? t.common.yes : t.common.no
    if (v === "active") return t.common.active
    if (v === "inactive") return t.common.inactive
    if (typeof v === "string" && v in t.roles) return t.roles[v as keyof typeof t.roles]
    return String(v)
  }
  const changes = row.payload?.changes as Record<string, [unknown, unknown]> | undefined
  const extra = Object.entries(row.payload ?? {}).filter(
    ([k, v]) => k !== "changes" && v !== null && typeof v !== "object" && !/_id$|^id$/.test(k),
  )
  return (
    <div className="flex flex-col gap-1">
      <span>
        {action} <span className="text-muted-foreground">{about ? "" : `· ${entity}`}</span>
      </span>
      {changes &&
        Object.entries(changes).map(([field, [from, to]]) => (
          <span key={field} className="text-xs text-muted-foreground">
            {d.fields[field] ?? field}: <span className="line-through">{show(from)}</span> → {show(to)}
          </span>
        ))}
      {extra.map(([k, v]) => (
        <span key={k} className="text-xs text-muted-foreground">
          {d.fields[k] ?? k}: {show(v)}
        </span>
      ))}
    </div>
  )
}

/** Guruhlarni kimga o'tkazish: faol menejerlar + o'zim (owner/admin) */
function TransferSelect({ exclude, value, onChange }: { exclude: string; value: string; onChange: (v: string) => void }) {
  const t = useT()
  const me = auth.getUser()
  const managers = useQuery({
    queryKey: ["persons", "manager", "active", "all"],
    queryFn: () =>
      api
        .get<Page<Person>>("/persons", { params: { role: "manager", status: "active", limit: 200 } })
        .then((r) => r.data.items),
  })
  const options = [
    ...(me && me.role !== "manager" ? [{ id: me.id, name: `${me.full_name} (${t.staffDetail.me})` }] : []),
    ...(managers.data ?? []).filter((m) => m.id !== exclude).map((m) => ({ id: m.id, name: m.full_name })),
  ]
  return (
    <Field>
      <LabelInfo help={t.help.staffTransfer}>{t.staffDetail.transferTo}</LabelInfo>
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger className="w-full">
          <SelectValue placeholder={t.groups.choose} />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {options.map((o) => (
              <SelectItem key={o.id} value={o.id}>
                {o.name}
              </SelectItem>
            ))}
          </SelectGroup>
        </SelectContent>
      </Select>
    </Field>
  )
}

function DeactivateDialog({
  open,
  onOpenChange,
  person,
  needsTransfer,
  onDone,
}: {
  open: boolean
  onOpenChange: (v: boolean) => void
  person: PersonDetail
  needsTransfer: boolean
  onDone: () => void
}) {
  const t = useT()
  const [to, setTo] = useState("")
  const m = useMutation({
    mutationFn: () =>
      api.patch(`/persons/${person.id}`, { status: "inactive", transfer_groups_to: needsTransfer ? to : undefined }),
    onSuccess: () => {
      toast.success(t.staffDetail.deactivated)
      onOpenChange(false)
      setTo("")
      onDone()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  return (
    <AlertDialog open={open} onOpenChange={onOpenChange}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle className="flex items-center gap-1">
            {t.staffDetail.deactivateTitle}
            <InfoHint help={t.help.staffStatus} />
          </AlertDialogTitle>
          <AlertDialogDescription>{t.staffDetail.deactivateDesc}</AlertDialogDescription>
        </AlertDialogHeader>
        {needsTransfer && (
          <FieldGroup>
            <FieldDescription>{t.staffDetail.transferDesc(person.stats.open_groups)}</FieldDescription>
            <TransferSelect exclude={person.id} value={to} onChange={setTo} />
          </FieldGroup>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
          <Button onClick={() => m.mutate()} disabled={m.isPending || (needsTransfer && !to)}>
            {m.isPending && <Spinner data-icon="inline-start" />}
            {t.staffDetail.deactivate}
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

function DeleteDialog({
  open,
  onOpenChange,
  person,
  needsTransfer,
}: {
  open: boolean
  onOpenChange: (v: boolean) => void
  person: PersonDetail
  needsTransfer: boolean
}) {
  const t = useT()
  const qc = useQueryClient()
  const navigate = useNavigate()
  const [typed, setTyped] = useState("")
  const [to, setTo] = useState("")
  const matches = typed.trim().toLowerCase() === person.full_name.trim().toLowerCase()
  const m = useMutation({
    mutationFn: () =>
      api.delete(`/persons/${person.id}`, { params: { transfer_groups_to: needsTransfer ? to : undefined } }),
    onSuccess: () => {
      toast.success(person.role === "admin" ? t.deletion.scheduled : t.staffDetail.deleted)
      qc.invalidateQueries({ queryKey: ["persons"] })
      onOpenChange(false)
      if (person.role === "admin") navigate({ to: "/admins" })
      else if (person.role === "teacher") navigate({ to: "/teachers" })
      else navigate({ to: "/staff", search: { role: person.role } })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  return (
    <AlertDialog
      open={open}
      onOpenChange={(v) => {
        onOpenChange(v)
        if (!v) {
          setTyped("")
          setTo("")
        }
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle className="flex items-center gap-1">
            {t.staffDetail.deleteTitle}
            <InfoHint help={t.help.staffDelete} />
          </AlertDialogTitle>
          <AlertDialogDescription>{person.role === "admin" ? t.deletion.confirmDesc : t.staffDetail.deleteDesc}</AlertDialogDescription>
        </AlertDialogHeader>
        <FieldGroup>
          {needsTransfer && (
            <>
              <FieldDescription>{t.staffDetail.transferDesc(person.stats.open_groups)}</FieldDescription>
              <TransferSelect exclude={person.id} value={to} onChange={setTo} />
            </>
          )}
          <Field>
            <FieldLabel htmlFor="confirm-name">{t.staffDetail.deleteTypeName(person.full_name)}</FieldLabel>
            <Input id="confirm-name" autoComplete="off" value={typed} onChange={(e) => setTyped(e.target.value)} />
          </Field>
        </FieldGroup>
        <AlertDialogFooter>
          <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={!matches || m.isPending || (needsTransfer && !to)}
            onClick={(e) => {
              e.preventDefault()
              m.mutate()
            }}
          >
            {m.isPending && <Spinner data-icon="inline-start" />}
            {t.staffDetail.delete}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** Vaqtinchalik parol faqat bir marta ko'rsatiladi */
function TempPasswordDialog({ password, onClose }: { password: string | null; onClose: () => void }) {
  const t = useT()
  const [copied, setCopied] = useState(false)
  const copy = async () => {
    if (!password) return
    await navigator.clipboard.writeText(password)
    setCopied(true)
    toast.success(t.staffDetail.copied)
    setTimeout(() => setCopied(false), 2000)
  }
  return (
    <Dialog open={!!password} onOpenChange={(v) => !v && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t.staffDetail.resetDone}</DialogTitle>
          <DialogDescription>{t.staffDetail.resetOnce}</DialogDescription>
        </DialogHeader>
        <InputGroup>
          <InputGroupInput
            readOnly
            value={password ?? ""}
            aria-label={t.staffDetail.resetDone}
            className="font-mono text-base"
            onFocus={(e) => e.target.select()}
          />
          <InputGroupAddon align="inline-end">
            <InputGroupButton onClick={copy} aria-label={t.staffDetail.copy}>
              {copied ? <CheckIcon data-icon="inline-start" /> : <CopyIcon data-icon="inline-start" />}
              {t.staffDetail.copy}
            </InputGroupButton>
          </InputGroupAddon>
        </InputGroup>
        <DialogFooter>
          <Button onClick={onClose}>{t.common.close}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
