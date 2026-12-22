import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link, createFileRoute, useNavigate } from "@tanstack/react-router"
import {
  CheckIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  CopyIcon,
  KeyRoundIcon,
  MoreHorizontalIcon,
  PencilIcon,
  PlusIcon,
  PowerIcon,
  SearchIcon,
  GraduationCapIcon,
  Trash2Icon,
} from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"

import { InfoHint } from "@/components/info-hint"
import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { StaffSheet } from "@/components/staff-sheet"
import { Alert, AlertDescription } from "@/components/ui/alert"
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
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Field, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from "@/components/ui/input-group"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useT } from "@/i18n"
import { api, errorMessage, type Page, type Person } from "@/lib/api"
import { auth, canManage, creatableRoles } from "@/lib/auth"
import { useFmt } from "@/lib/format"

const PAGE_SIZE = 20
type StatusFilter = "all" | "active" | "inactive"
type TeachersSearch = { status?: StatusFilter; q?: string; page?: number }

/**
 * O'qituvchilar — guruhdan ALOHIDA: yaratish/ko'rish/yangilash/o'chirish shu yerda (admin), menejer esa faqat ko'radi.
 * Guruhga biriktirish — alohida qadam (o'qituvchi sahifasida yoki guruhda).
 */
export const Route = createFileRoute("/_app/teachers/")({
  validateSearch: (s: Record<string, unknown>): TeachersSearch => ({
    status: s.status === "active" || s.status === "inactive" ? s.status : undefined,
    q: typeof s.q === "string" && s.q ? s.q : undefined,
    page: Number(s.page) > 1 ? Math.floor(Number(s.page)) : undefined,
  }),
  component: Teachers,
})

type Dlg = { kind: "edit" | "reset" | "deactivate" | "delete"; person: Person } | null

function Teachers() {
  const t = useT()
  const { date, dateTime } = useFmt()
  const qc = useQueryClient()
  const navigate = useNavigate({ from: Route.fullPath })
  const search = Route.useSearch()
  const status = search.status ?? "all"
  const page = search.page ?? 1
  const me = auth.getUser()
  const canCreate = creatableRoles(me?.role).includes("teacher")
  const [creating, setCreating] = useState(false)
  const [dlg, setDlg] = useState<Dlg>(null)
  const [tempPassword, setTempPassword] = useState<string | null>(null)

  const [q, setQ] = useState(search.q ?? "")
  useEffect(() => {
    const id = setTimeout(() => {
      if ((search.q ?? "") !== q.trim())
        navigate({ search: (s) => ({ ...s, q: q.trim() || undefined, page: undefined }), replace: true })
    }, 300)
    return () => clearTimeout(id)
  }, [q, search.q, navigate])

  const list = useQuery({
    queryKey: ["persons", "teacher", status, search.q ?? "", page],
    queryFn: () =>
      api
        .get<Page<Person>>("/persons", {
          params: {
            role: "teacher",
            status: status === "all" ? undefined : status,
            q: search.q,
            limit: PAGE_SIZE,
            offset: (page - 1) * PAGE_SIZE,
          },
        })
        .then((r) => r.data),
    placeholderData: keepPreviousData,
  })
  const data = list.data
  const pages = data ? Math.max(1, Math.ceil(data.total / PAGE_SIZE)) : 1
  const filtered = !!search.q || status !== "all"
  const setSearch = (patch: Partial<TeachersSearch>) => navigate({ search: (s) => ({ ...s, ...patch, page: patch.page }) })
  const refresh = () => qc.invalidateQueries({ queryKey: ["persons"] })

  const activate = useMutation({
    mutationFn: (p: Person) => api.patch(`/persons/${p.id}`, { status: "active" }),
    onSuccess: () => {
      toast.success(t.staffDetail.activated)
      refresh()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <>
      <PageHeader
        title={t.teachersPage.title}
        description={t.teachersPage.desc}
        actions={
          canCreate && (
            <Button onClick={() => setCreating(true)}>
              <PlusIcon data-icon="inline-start" />
              {t.teachersPage.add}
            </Button>
          )
        }
      />
      <StaffSheet open={creating} onOpenChange={setCreating} mode="create" roles={["teacher"]} defaultRole="teacher" />
      <StaffSheet
        open={dlg?.kind === "edit"}
        onOpenChange={(v) => !v && setDlg(null)}
        mode="edit"
        person={dlg?.kind === "edit" ? dlg.person : undefined}
      />

      <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
        <div className="flex items-center gap-1">
          <InputGroup className="sm:w-72">
            <InputGroupAddon>
              <SearchIcon />
            </InputGroupAddon>
            <InputGroupInput
              type="search"
              placeholder={t.staff.searchPlaceholder}
              aria-label={t.common.search}
              value={q}
              onChange={(e) => setQ(e.target.value)}
            />
          </InputGroup>
          <InfoHint help={t.help.staffSearch} />
        </div>
        <ToggleGroup
          type="single"
          variant="outline"
          value={status}
          onValueChange={(v) => v && setSearch({ status: v === "all" ? undefined : (v as StatusFilter), page: undefined })}
        >
          <ToggleGroupItem value="all">{t.staff.statusAll}</ToggleGroupItem>
          <ToggleGroupItem value="active">{t.common.active}</ToggleGroupItem>
          <ToggleGroupItem value="inactive">{t.common.inactive}</ToggleGroupItem>
        </ToggleGroup>
      </div>

      {list.isError ? (
        <Alert variant="destructive">
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
            {errorMessage(list.error)}
            <Button size="sm" variant="outline" onClick={() => list.refetch()}>
              {t.dashboard.retry}
            </Button>
          </AlertDescription>
        </Alert>
      ) : list.isLoading ? (
        <TableSkeleton />
      ) : !data?.items.length ? (
        <EmptyState
          icon={<GraduationCapIcon />}
          title={filtered ? t.staff.emptyFiltered : t.teachersPage.empty}
          description={filtered ? undefined : t.teachersPage.emptyHint}
        >
          {filtered ? (
            <Button
              variant="outline"
              onClick={() => {
                setQ("")
                setSearch({ q: undefined, status: undefined, page: undefined })
              }}
            >
              {t.staff.resetFilters}
            </Button>
          ) : (
            canCreate && (
              <Button onClick={() => setCreating(true)}>
                <PlusIcon data-icon="inline-start" />
                {t.teachersPage.add}
              </Button>
            )
          )}
        </EmptyState>
      ) : (
        <>
          <Card className="py-0">
            <CardContent className="px-0">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead className="pl-4">{t.staff.fullName}</TableHead>
                    <TableHead className="hidden md:table-cell">{t.staff.login}</TableHead>
                    <TableHead className="hidden sm:table-cell">{t.staff.phone}</TableHead>
                    <TableHead className="hidden lg:table-cell">{t.staff.lastLogin}</TableHead>
                    <TableHead className="hidden xl:table-cell">{t.staff.added}</TableHead>
                    <TableHead>{t.staff.status}</TableHead>
                    <TableHead className="w-12 pr-4">
                      <span className="sr-only">{t.teachersPage.actions}</span>
                    </TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {data.items.map((p) => (
                    <TableRow key={p.id}>
                      <TableCell className="pl-4">
                        <Link to="/staff/$id" params={{ id: p.id }} className="font-medium underline-offset-4 hover:underline">
                          {p.full_name}
                        </Link>
                        {p.must_change_password && <div className="text-xs text-muted-foreground">{t.staff.mustChange}</div>}
                      </TableCell>
                      <TableCell className="hidden font-mono text-sm md:table-cell">{p.username ?? "—"}</TableCell>
                      <TableCell className="hidden tabular-nums sm:table-cell">{p.phone ?? "—"}</TableCell>
                      <TableCell className="hidden text-muted-foreground lg:table-cell">
                        {p.last_login_at ? dateTime(p.last_login_at) : t.staff.never}
                      </TableCell>
                      <TableCell className="hidden text-muted-foreground xl:table-cell">{date(p.created_at)}</TableCell>
                      <TableCell>
                        <StatusBadge status={p.status}>{p.status === "active" ? t.common.active : t.common.inactive}</StatusBadge>
                      </TableCell>
                      <TableCell className="pr-4">
                        {canManage(me?.role, "teacher") && (
                          <DropdownMenu>
                            <DropdownMenuTrigger asChild>
                              <Button variant="ghost" size="icon" aria-label={t.teachersPage.actions}>
                                <MoreHorizontalIcon />
                              </Button>
                            </DropdownMenuTrigger>
                            <DropdownMenuContent align="end">
                              <DropdownMenuItem onSelect={() => setDlg({ kind: "edit", person: p })}>
                                <PencilIcon />
                                {t.staffDetail.edit}
                              </DropdownMenuItem>
                              <DropdownMenuItem onSelect={() => setDlg({ kind: "reset", person: p })}>
                                <KeyRoundIcon />
                                {t.staffDetail.resetPassword}
                              </DropdownMenuItem>
                              {p.status === "active" ? (
                                <DropdownMenuItem onSelect={() => setDlg({ kind: "deactivate", person: p })}>
                                  <PowerIcon />
                                  {t.staffDetail.deactivate}
                                </DropdownMenuItem>
                              ) : (
                                <DropdownMenuItem onSelect={() => activate.mutate(p)}>
                                  <PowerIcon />
                                  {t.staffDetail.activate}
                                </DropdownMenuItem>
                              )}
                              <DropdownMenuSeparator />
                              <DropdownMenuItem variant="destructive" onSelect={() => setDlg({ kind: "delete", person: p })}>
                                <Trash2Icon />
                                {t.staffDetail.delete}
                              </DropdownMenuItem>
                            </DropdownMenuContent>
                          </DropdownMenu>
                        )}
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </CardContent>
          </Card>
          {data.total > PAGE_SIZE && (
            <div className="flex items-center justify-between gap-2">
              <p className="text-sm text-muted-foreground tabular-nums">
                {t.staff.pageInfo((page - 1) * PAGE_SIZE + 1, Math.min(page * PAGE_SIZE, data.total), data.total)}
              </p>
              <div className="flex gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  disabled={page <= 1}
                  onClick={() => setSearch({ page: page - 1 > 1 ? page - 1 : undefined })}
                >
                  <ChevronLeftIcon data-icon="inline-start" />
                  {t.staff.prev}
                </Button>
                <Button variant="outline" size="sm" disabled={page >= pages} onClick={() => setSearch({ page: page + 1 })}>
                  {t.staff.next}
                  <ChevronRightIcon data-icon="inline-end" />
                </Button>
              </div>
            </div>
          )}
        </>
      )}

      <ConfirmAction
        open={dlg?.kind === "reset" || dlg?.kind === "deactivate"}
        kind={dlg?.kind === "reset" ? "reset" : "deactivate"}
        person={dlg?.person}
        onClose={() => setDlg(null)}
        onReset={(pw) => {
          setDlg(null)
          setTempPassword(pw)
          refresh()
        }}
        onDeactivated={() => {
          setDlg(null)
          refresh()
        }}
      />
      <DeleteTeacherDialog
        open={dlg?.kind === "delete"}
        person={dlg?.person}
        onClose={() => setDlg(null)}
        onDeleted={() => {
          setDlg(null)
          refresh()
        }}
      />
      <TempPasswordDialog password={tempPassword} onClose={() => setTempPassword(null)} />
    </>
  )
}

/** Parolni tiklash / nofaol qilish tasdig'i */
function ConfirmAction({
  open,
  kind,
  person,
  onClose,
  onReset,
  onDeactivated,
}: {
  open: boolean
  kind: "reset" | "deactivate"
  person?: Person
  onClose: () => void
  onReset: (password: string) => void
  onDeactivated: () => void
}) {
  const t = useT()
  const m = useMutation({
    mutationFn: async () => {
      if (kind === "reset")
        return (await api.post<{ temporary_password: string }>(`/persons/${person!.id}/reset-password`)).data.temporary_password
      await api.patch(`/persons/${person!.id}`, { status: "inactive" })
      return null
    },
    onSuccess: (pw) => {
      if (pw) onReset(pw)
      else {
        toast.success(t.staffDetail.deactivated)
        onDeactivated()
      }
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const reset = kind === "reset"
  return (
    <AlertDialog open={open} onOpenChange={(v) => !v && onClose()}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{reset ? t.staffDetail.resetTitle : t.staffDetail.deactivateTitle}</AlertDialogTitle>
          <AlertDialogDescription>
            {person?.full_name}. {reset ? t.staffDetail.resetDesc : t.staffDetail.deactivateDesc}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
          <Button onClick={() => m.mutate()} disabled={m.isPending}>
            {m.isPending && <Spinner data-icon="inline-start" />}
            {reset ? t.staffDetail.resetPassword : t.staffDetail.deactivate}
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** O'chirish — admin ismini yozib tasdiqlanadi */
function DeleteTeacherDialog({
  open,
  person,
  onClose,
  onDeleted,
}: {
  open: boolean
  person?: Person
  onClose: () => void
  onDeleted: () => void
}) {
  const t = useT()
  const [typed, setTyped] = useState("")
  const matches = !!person && typed.trim().toLowerCase() === person.full_name.trim().toLowerCase()
  const m = useMutation({
    mutationFn: () => api.delete(`/persons/${person!.id}`),
    onSuccess: () => {
      toast.success(t.staffDetail.deleted)
      setTyped("")
      onDeleted()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  return (
    <AlertDialog
      open={open}
      onOpenChange={(v) => {
        if (!v) {
          setTyped("")
          onClose()
        }
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle className="flex items-center gap-1">
            {t.staffDetail.deleteTitle}
            <InfoHint help={t.help.staffDelete} />
          </AlertDialogTitle>
          <AlertDialogDescription>{t.staffDetail.deleteDesc}</AlertDialogDescription>
        </AlertDialogHeader>
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor="confirm-teacher-name">{t.staffDetail.deleteTypeName(person?.full_name ?? "")}</FieldLabel>
            <Input id="confirm-teacher-name" autoComplete="off" value={typed} onChange={(e) => setTyped(e.target.value)} />
          </Field>
        </FieldGroup>
        <AlertDialogFooter>
          <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={!matches || m.isPending}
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
