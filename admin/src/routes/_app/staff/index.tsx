import { keepPreviousData, useQuery } from "@tanstack/react-query"
import { Link, createFileRoute, redirect, useNavigate } from "@tanstack/react-router"
import { ChevronLeftIcon, ChevronRightIcon, PlusIcon, SearchIcon, UserCogIcon } from "lucide-react"
import { useEffect, useState } from "react"

import { InfoHint } from "@/components/info-hint"
import { EmptyState, PageHeader, StatusBadge, TableSkeleton } from "@/components/page"
import { StaffSheet } from "@/components/staff-sheet"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useT } from "@/i18n"
import { api, errorMessage, type Page, type Person, type Role } from "@/lib/api"
import { auth, creatableRoles, manageableStaffRoles, staffTab } from "@/lib/auth"
import { useFmt } from "@/lib/format"

const PAGE_SIZE = 20
type StatusFilter = "all" | "active" | "inactive"
type StaffSearch = { role?: Role; status?: StatusFilter; q?: string; page?: number }

export const Route = createFileRoute("/_app/staff/")({
  beforeLoad: () => {
    // Menejer xodimlarni boshqarmaydi — bu sahifa unga yopiq
    if (manageableStaffRoles(auth.getUser()?.role).length === 0) throw redirect({ to: "/" })
  },
  validateSearch: (s: Record<string, unknown>): StaffSearch => ({
    role: ["admin", "manager", "teacher"].includes(String(s.role)) ? (s.role as Role) : undefined,
    status: s.status === "active" || s.status === "inactive" ? s.status : undefined,
    q: typeof s.q === "string" && s.q ? s.q : undefined,
    page: Number(s.page) > 1 ? Math.floor(Number(s.page)) : undefined,
  }),
  component: Staff,
})

function Staff() {
  const t = useT()
  const { date, dateTime } = useFmt()
  const navigate = useNavigate({ from: Route.fullPath })
  const search = Route.useSearch()
  const me = auth.getUser()
  const tabs = manageableStaffRoles(me?.role)
  const creatable = creatableRoles(me?.role)
  // Default tab — shu rol boshqaradigan eng yuqori rol: owner → adminlar, admin → menejerlar, menejer → o'qituvchilar
  const role = staffTab(me?.role, search.role) as Role
  const status = search.status ?? "all"
  const page = search.page ?? 1
  const [creating, setCreating] = useState(false)

  // Qidiruv maydoni — 300 ms kechikish bilan URL'ga yoziladi
  const [q, setQ] = useState(search.q ?? "")
  useEffect(() => {
    const id = setTimeout(() => {
      if ((search.q ?? "") !== q.trim())
        navigate({ search: (s) => ({ ...s, q: q.trim() || undefined, page: undefined }), replace: true })
    }, 300)
    return () => clearTimeout(id)
  }, [q, search.q, navigate])

  const list = useQuery({
    queryKey: ["persons", role, status, search.q ?? "", page],
    queryFn: () =>
      api
        .get<Page<Person>>("/persons", {
          params: {
            role,
            status: status === "all" ? undefined : status,
            q: search.q,
            limit: PAGE_SIZE,
            offset: (page - 1) * PAGE_SIZE,
          },
        })
        .then((r) => r.data),
    placeholderData: keepPreviousData,
    enabled: tabs.length > 0,
  })
  const data = list.data
  const pages = data ? Math.max(1, Math.ceil(data.total / PAGE_SIZE)) : 1
  const filtered = !!search.q || status !== "all"
  const setSearch = (patch: Partial<StaffSearch>) =>
    navigate({ search: (s) => ({ ...s, ...patch, page: patch.page }) })

  return (
    <>
      <PageHeader
        title={t.staff.title}
        description={t.staff.desc}
        actions={
          creatable.length > 0 && (
            <Button onClick={() => setCreating(true)}>
              <PlusIcon data-icon="inline-start" />
              {t.staff.add}
            </Button>
          )
        }
      />
      <StaffSheet
        open={creating}
        onOpenChange={setCreating}
        mode="create"
        roles={creatable}
        defaultRole={creatable.includes(role) ? role : creatable[0]}
      />

      <div className="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
        <Tabs value={role} onValueChange={(v) => setSearch({ role: v as Role, page: undefined })}>
          <TabsList>
            {tabs.map((r) => (
              <TabsTrigger key={r} value={r}>
                {t.rolesPlural[r as keyof typeof t.rolesPlural]}
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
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
        <EmptyState icon={<UserCogIcon />} title={filtered ? t.staff.emptyFiltered : t.staff.empty}>
          {filtered && (
            <Button
              variant="outline"
              onClick={() => {
                setQ("")
                setSearch({ q: undefined, status: undefined, page: undefined })
              }}
            >
              {t.staff.resetFilters}
            </Button>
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
                    {role === "teacher" && <TableHead className="hidden lg:table-cell">{t.staff.landing}</TableHead>}
                    <TableHead className="pr-4">{t.staff.status}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {data.items.map((p) => (
                    <TableRow key={p.id}>
                      <TableCell className="pl-4">
                        <Link
                          to="/staff/$id"
                          params={{ id: p.id }}
                          className="font-medium underline-offset-4 hover:underline"
                        >
                          {p.full_name}
                        </Link>
                        {p.must_change_password && (
                          <div className="text-xs text-muted-foreground">{t.staff.mustChange}</div>
                        )}
                      </TableCell>
                      <TableCell className="hidden font-mono text-sm md:table-cell">{p.username ?? "—"}</TableCell>
                      <TableCell className="hidden tabular-nums sm:table-cell">{p.phone ?? "—"}</TableCell>
                      <TableCell className="hidden text-muted-foreground lg:table-cell">
                        {p.last_login_at ? dateTime(p.last_login_at) : t.staff.never}
                      </TableCell>
                      <TableCell className="hidden text-muted-foreground xl:table-cell">{date(p.created_at)}</TableCell>
                      {role === "teacher" && (
                        <TableCell className="hidden lg:table-cell">
                          {p.show_on_landing ? <Badge>{t.staff.shown}</Badge> : <Badge variant="outline">{t.common.no}</Badge>}
                        </TableCell>
                      )}
                      <TableCell className="pr-4">
                        <StatusBadge status={p.status}>
                          {p.status === "active" ? t.common.active : t.common.inactive}
                        </StatusBadge>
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
                <Button
                  variant="outline"
                  size="sm"
                  disabled={page >= pages}
                  onClick={() => setSearch({ page: page + 1 })}
                >
                  {t.staff.next}
                  <ChevronRightIcon data-icon="inline-end" />
                </Button>
              </div>
            </div>
          )}
        </>
      )}
    </>
  )
}
