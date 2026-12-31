import { useQuery } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import { BanknoteIcon, BellRingIcon } from "lucide-react"
import { useState } from "react"

import { InfoHint } from "@/components/info-hint"
import { EmptyState, PageHeader, TableSkeleton } from "@/components/page"
import { RemindDialog } from "@/components/remind-dialog"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { useT } from "@/i18n"
import { api, type Debtor } from "@/lib/api"
import { useFmt } from "@/lib/format"

export const Route = createFileRoute("/_app/debtors")({ component: Debtors })

/** To'lov muddati o'tgan o'quvchilar (owner, admin, menejer) */
function Debtors() {
  const t = useT()
  const { money } = useFmt()
  const { data, isLoading } = useQuery({
    queryKey: ["debtors"],
    queryFn: () => api.get<Debtor[]>("/payments/debtors").then((r) => r.data),
  })
  const [remind, setRemind] = useState<string[] | null>(null)
  const total = (data ?? []).reduce((s, d) => s + d.overdue, 0)

  return (
    <div className="flex flex-col gap-6">
      <PageHeader
        title={t.pay.debtorsTitle}
        description={data && data.length > 0 ? `${t.pay.debtorsCount(data.length)} · ${money(total)}` : t.pay.debtorsDesc}
        actions={
          <div className="flex items-center gap-2">
            {data && data.length > 0 && (
              <Button onClick={() => setRemind([])}>
                <BellRingIcon data-icon="inline-start" />
                {t.pay.remindAll}
              </Button>
            )}
            <InfoHint help={t.help.payDebtors} side="left" />
          </div>
        }
      />
      {isLoading ? (
        <TableSkeleton />
      ) : !data || data.length === 0 ? (
        <EmptyState icon={<BanknoteIcon />} title={t.pay.debtorsEmpty} description={t.pay.debtorsEmptyDesc} />
      ) : (
        <Card>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{t.pay.colStudent}</TableHead>
                  <TableHead>{t.pay.colPhone}</TableHead>
                  <TableHead>{t.pay.colGroups}</TableHead>
                  <TableHead className="text-right">{t.pay.colOverdue}</TableHead>
                  <TableHead className="text-right">{t.pay.colDebt}</TableHead>
                  <TableHead className="text-right">{t.pay.colDays}</TableHead>
                  <TableHead className="w-10" />
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.map((d) => (
                  <TableRow key={d.student_id}>
                    <TableCell className="font-medium">
                      <Link to="/students/$id" params={{ id: d.student_id }} className="hover:underline">
                        {d.full_name}
                      </Link>
                    </TableCell>
                    <TableCell>{d.phone ?? "—"}</TableCell>
                    <TableCell>{d.groups.join(", ")}</TableCell>
                    <TableCell className="text-right tabular-nums text-destructive">{money(d.overdue)}</TableCell>
                    <TableCell className="text-right tabular-nums">{money(d.debt)}</TableCell>
                    <TableCell className="text-right tabular-nums">{t.pay.days(d.days_overdue)}</TableCell>
                    <TableCell>
                      <Button variant="ghost" size="icon" aria-label={t.pay.remindOne} onClick={() => setRemind([d.student_id])}>
                        <BellRingIcon />
                      </Button>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      )}
      <RemindDialog studentIds={remind} onClose={() => setRemind(null)} />
    </div>
  )
}
