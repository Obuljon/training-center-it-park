import { useQuery } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { PlusIcon, SearchIcon, SendIcon, UsersIcon } from "lucide-react"
import { useState } from "react"

import { EmptyState, PageHeader, TableSkeleton } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { api, type StudentRow } from "@/lib/api"
import { useT } from "@/i18n"
import { auth, isStaff } from "@/lib/auth"

export const Route = createFileRoute("/_app/students/")({ component: Students })

function Students() {
  const t = useT()
  const [q, setQ] = useState("")
  const staff = isStaff(auth.getUser()?.role)
  const { data, isLoading } = useQuery({
    queryKey: ["students", q],
    queryFn: () => api.get<StudentRow[]>("/students", { params: { q: q || undefined } }).then((r) => r.data),
  })

  return (
    <>
      <PageHeader
        title={t.students.title}
        description={t.students.desc}
        actions={
          staff && (
            <Button asChild>
              <Link to="/students/new">
                <PlusIcon data-icon="inline-start" />
                {t.students.add}
              </Link>
            </Button>
          )
        }
      />
      <InputGroup className="max-w-sm">
        <InputGroupAddon>
          <SearchIcon />
        </InputGroupAddon>
        <InputGroupInput placeholder={t.common.searchPlaceholder} value={q} onChange={(e) => setQ(e.target.value)} />
      </InputGroup>
      {isLoading ? (
        <TableSkeleton />
      ) : data?.length === 0 ? (
        <EmptyState icon={<UsersIcon />} title={t.students.empty} description={t.students.emptyDesc} />
      ) : (
        <Card className="py-0">
          <CardContent className="px-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="pl-4">{t.students.student}</TableHead>
                  <TableHead>{t.students.groups}</TableHead>
                  <TableHead>{t.students.parentControl}</TableHead>
                  <TableHead className="pr-4">{t.students.status}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {data?.map((s) => (
                  <TableRow key={s.id}>
                    <TableCell className="pl-4">
                      <Link to="/students/$id" params={{ id: s.id }} className="font-medium hover:underline">
                        {s.full_name}
                      </Link>
                      <div className="text-xs text-muted-foreground">{s.phone ?? "—"}</div>
                    </TableCell>
                    <TableCell>
                      <div className="flex flex-wrap gap-1">
                        {s.groups.length
                          ? s.groups.map((g) => (
                              <Badge key={g} variant="secondary">
                                {g}
                              </Badge>
                            ))
                          : "—"}
                      </div>
                    </TableCell>
                    <TableCell>
                      {s.parents_count === 0 ? (
                        <Badge variant="outline">{t.students.notEntered}</Badge>
                      ) : s.telegram_linked ? (
                        <Badge>
                          <SendIcon />
                          {t.students.telegram(s.parents_count)}
                        </Badge>
                      ) : (
                        <Badge variant="secondary">{t.students.phoneOnly(s.parents_count)}</Badge>
                      )}
                    </TableCell>
                    <TableCell className="pr-4">
                      <Badge variant={s.status === "active" ? "default" : "secondary"}>
                        {s.status === "active" ? t.common.active : t.common.inactive}
                      </Badge>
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
