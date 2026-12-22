import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { BanknoteIcon, PencilIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { LabelInfo, TitleInfo } from "@/components/info-hint"
import { TableSkeleton } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Field, FieldGroup } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useT } from "@/i18n"
import { api, errorMessage, type Billing, type BillingFee, type BillingPayment, type PayMethod } from "@/lib/api"
import { useFmt } from "@/lib/format"

const METHODS: PayMethod[] = ["cash", "card", "transfer"]
/** Bugungi sana (brauzerning mahalliy vaqti bilan; toISOString UTC bo'lgani uchun tunda kechagi sanani berardi) */
const today = () => {
  const d = new Date()
  const pad = (n: number) => String(n).padStart(2, "0")
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}
/** "1 500 000" yoki "1500000" → 1500000 (bo'sh/noto'g'ri bo'lsa NaN) */
const parseAmount = (s: string) => (s.replace(/\s/g, "") === "" ? NaN : Number(s.replace(/\s/g, "")))

/** O'quvchining to'lov hisobi: oylik summalar, davrlar, to'lov qabul qilish va tarix (faqat owner/admin/menejer) */
export function StudentBilling({ studentId }: { studentId: string }) {
  const t = useT()
  const { money, date } = useFmt()
  const [feeFor, setFeeFor] = useState<BillingFee | null>(null)
  const [paying, setPaying] = useState(false)
  const [voiding, setVoiding] = useState<BillingPayment | null>(null)

  const { data, isLoading } = useQuery({
    queryKey: ["billing", studentId],
    queryFn: () => api.get<Billing>(`/students/${studentId}/billing`).then((r) => r.data),
  })

  if (isLoading || !data) return <TableSkeleton rows={4} />
  const b = data.balance
  const kpis = [
    { label: t.pay.kDebt, value: b.debt, tone: b.debt > 0 ? "text-foreground" : "text-muted-foreground" },
    { label: t.pay.kOverdue, value: b.overdue, tone: b.overdue > 0 ? "text-destructive" : "text-muted-foreground" },
    { label: t.pay.kPaid, value: b.paid, tone: "text-foreground" },
    { label: t.pay.kAdvance, value: b.advance, tone: "text-foreground" },
  ]

  return (
    <div className="flex flex-col gap-4">
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        {kpis.map((k) => (
          <Card key={k.label}>
            <CardHeader>
              <CardDescription>{k.label}</CardDescription>
              <CardTitle className={`text-2xl tabular-nums ${k.tone}`}>{money(k.value)}</CardTitle>
            </CardHeader>
          </Card>
        ))}
      </div>

      <Card>
        <CardHeader>
          <CardTitle>
            <TitleInfo help={t.help.payFee}>{t.pay.feesTitle}</TitleInfo>
          </CardTitle>
          <CardDescription>{t.pay.graceNote(data.grace_days, data.period_days)}</CardDescription>
        </CardHeader>
        <CardContent>
          {data.fees.length === 0 ? (
            <p className="text-sm text-muted-foreground">{t.pay.feeNoGroups}</p>
          ) : (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{t.pay.colGroup}</TableHead>
                  <TableHead>{t.pay.colFee}</TableHead>
                  <TableHead>{t.pay.colStart}</TableHead>
                  <TableHead />
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.fees.map((f) => (
                  <TableRow key={f.group_id}>
                    <TableCell>
                      <p className="font-medium">{f.group_name}</p>
                      <p className="text-xs text-muted-foreground">{f.course_name}</p>
                    </TableCell>
                    <TableCell className="tabular-nums">
                      {f.monthly_fee ? money(f.monthly_fee) : <span className="text-muted-foreground">{t.pay.feeNotSet}</span>}
                    </TableCell>
                    <TableCell>{f.billing_start ? date(f.billing_start) : "—"}</TableCell>
                    <TableCell className="text-right">
                      <Button variant="outline" size="sm" onClick={() => setFeeFor(f)}>
                        <PencilIcon data-icon="inline-start" />
                        {f.monthly_fee ? t.pay.feeEdit : t.pay.feeSet}
                      </Button>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>
            <TitleInfo help={t.help.payPeriod}>{t.pay.periodsTitle}</TitleInfo>
          </CardTitle>
        </CardHeader>
        <CardContent>
          {data.periods.length === 0 ? (
            <p className="text-sm text-muted-foreground">{t.pay.periodsEmpty}</p>
          ) : (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{t.pay.colPeriod}</TableHead>
                  <TableHead>{t.pay.colGroup}</TableHead>
                  <TableHead className="text-right">{t.pay.colAmount}</TableHead>
                  <TableHead className="text-right">{t.pay.colPaid}</TableHead>
                  <TableHead className="text-right">{t.pay.colDue}</TableHead>
                  <TableHead />
                </TableRow>
              </TableHeader>
              <TableBody>
                {data.periods.map((p) => (
                  <TableRow key={`${p.enrollment_id}-${p.period_no}`}>
                    <TableCell>{date(p.period_start)}</TableCell>
                    <TableCell>{p.group_name}</TableCell>
                    <TableCell className="text-right tabular-nums">{money(p.amount)}</TableCell>
                    <TableCell className="text-right tabular-nums">{money(p.paid)}</TableCell>
                    <TableCell className="text-right tabular-nums">{money(p.due)}</TableCell>
                    <TableCell className="text-right">
                      {p.due === 0 ? (
                        <Badge>{t.pay.stPaid}</Badge>
                      ) : p.overdue ? (
                        <Badge variant="destructive">{t.pay.stOverdue}</Badge>
                      ) : p.paid > 0 ? (
                        <Badge variant="secondary">{t.pay.stPartial}</Badge>
                      ) : (
                        <Badge variant="outline">{t.pay.stUnpaid}</Badge>
                      )}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t.pay.historyTitle}</CardTitle>
          <CardAction>
            <Button onClick={() => setPaying(true)}>
              <BanknoteIcon data-icon="inline-start" />
              {t.pay.receive}
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent>
          {data.payments.length === 0 ? (
            <p className="text-sm text-muted-foreground">{t.pay.historyEmpty}</p>
          ) : (
            <ul className="flex flex-col">
              {data.payments.map((p) => (
                <li key={p.id} className="flex flex-wrap items-center justify-between gap-3 border-b py-3 text-sm last:border-0">
                  <div className="flex min-w-0 flex-col gap-0.5">
                    <p className={`font-medium tabular-nums ${p.voided_at ? "text-muted-foreground line-through" : ""}`}>
                      {money(p.amount)}
                    </p>
                    <p className="text-xs text-muted-foreground">
                      {date(p.paid_at)} · {t.pay.methods[p.method]} · {t.pay.paidBy(p.created_by_name)}
                    </p>
                    {p.note && <p className="text-xs text-muted-foreground">{p.note}</p>}
                    {p.voided_at && <p className="text-xs text-destructive">{p.void_reason}</p>}
                  </div>
                  {p.voided_at ? (
                    <Badge variant="outline">{t.pay.voidedBadge}</Badge>
                  ) : (
                    <Button variant="ghost" size="sm" onClick={() => setVoiding(p)}>
                      {t.pay.void}
                    </Button>
                  )}
                </li>
              ))}
            </ul>
          )}
        </CardContent>
      </Card>

      <FeeDialog studentId={studentId} fee={feeFor} onClose={() => setFeeFor(null)} />
      <PayDialog studentId={studentId} open={paying} onClose={() => setPaying(false)} />
      <VoidDialog studentId={studentId} payment={voiding} onClose={() => setVoiding(null)} />
    </div>
  )
}

function useRefresh(studentId: string) {
  const qc = useQueryClient()
  return () => {
    void qc.invalidateQueries({ queryKey: ["billing", studentId] })
    void qc.invalidateQueries({ queryKey: ["debtors"] })
  }
}

function FeeDialog({ studentId, fee, onClose }: { studentId: string; fee: BillingFee | null; onClose: () => void }) {
  const t = useT()
  const refresh = useRefresh(studentId)
  const [value, setValue] = useState("")
  const [start, setStart] = useState("")
  const [shown, setShown] = useState<BillingFee | null>(null)
  // Dialog ochilganda boshlang'ich qiymatlar
  if (fee && fee !== shown) {
    setShown(fee)
    setValue(fee.monthly_fee ? String(fee.monthly_fee) : "")
    setStart(fee.billing_start ?? "")
  }
  const amount = parseAmount(value)
  const bad = value !== "" && (!Number.isInteger(amount) || amount < 0)
  const first = !!fee && !fee.billing_start

  const save = useMutation({
    mutationFn: (monthly_fee: number | null) =>
      api.put(`/groups/${fee!.group_id}/students/${studentId}/fee`, {
        monthly_fee,
        billing_start: first && start ? start : null,
      }),
    onSuccess: () => {
      toast.success(t.pay.feeSaved)
      refresh()
      onClose()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <Dialog open={!!fee} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t.pay.feeDialogTitle(fee?.group_name ?? "")}</DialogTitle>
          <DialogDescription>{t.pay.feesDesc}</DialogDescription>
        </DialogHeader>
        <FieldGroup>
          <Field data-invalid={bad}>
            <LabelInfo htmlFor="fee-amount" help={t.help.payFee}>
              {t.pay.feeLabel}
            </LabelInfo>
            <Input
              id="fee-amount"
              inputMode="numeric"
              placeholder="300000"
              value={value}
              aria-invalid={bad}
              onChange={(e) => setValue(e.target.value)}
            />
            {bad && <p className="text-sm text-destructive">{t.pay.valFee}</p>}
          </Field>
          {first && (
            <Field>
              <LabelInfo htmlFor="fee-start" help={t.help.payStart}>
                {t.pay.startLabel} ({t.common.optional})
              </LabelInfo>
              <Input id="fee-start" type="date" value={start} onChange={(e) => setStart(e.target.value)} />
            </Field>
          )}
        </FieldGroup>
        <DialogFooter className="gap-2">
          {fee?.monthly_fee ? (
            <Button variant="outline" disabled={save.isPending} onClick={() => save.mutate(null)}>
              {t.pay.feeRemove}
            </Button>
          ) : null}
          <Button disabled={bad || value === "" || amount <= 0 || save.isPending} onClick={() => save.mutate(amount)}>
            {save.isPending && <Spinner data-icon="inline-start" />}
            {t.common.save}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function PayDialog({ studentId, open, onClose }: { studentId: string; open: boolean; onClose: () => void }) {
  const t = useT()
  const refresh = useRefresh(studentId)
  const [amount, setAmount] = useState("")
  const [method, setMethod] = useState<PayMethod>("cash")
  const [paidAt, setPaidAt] = useState(today())
  const [note, setNote] = useState("")
  const n = parseAmount(amount)
  const bad = amount !== "" && (!Number.isInteger(n) || n <= 0)

  const pay = useMutation({
    mutationFn: () =>
      api.post(`/students/${studentId}/payments`, { amount: n, method, paid_at: paidAt || null, note: note || null }),
    onSuccess: () => {
      toast.success(t.pay.accepted)
      refresh()
      setAmount("")
      setNote("")
      setPaidAt(today())
      onClose()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t.pay.receive}</DialogTitle>
          <DialogDescription>{t.pay.receiveDesc}</DialogDescription>
        </DialogHeader>
        <FieldGroup>
          <Field data-invalid={bad}>
            <LabelInfo htmlFor="pay-amount" help={t.help.payAmount}>
              {t.pay.amount}
            </LabelInfo>
            <Input
              id="pay-amount"
              inputMode="numeric"
              placeholder="150000"
              value={amount}
              aria-invalid={bad}
              onChange={(e) => setAmount(e.target.value)}
            />
            {bad && <p className="text-sm text-destructive">{t.pay.valAmount}</p>}
          </Field>
          <Field>
            <LabelInfo help={t.help.payMethod}>{t.pay.method}</LabelInfo>
            <ToggleGroup
              type="single"
              variant="outline"
              value={method}
              onValueChange={(v) => v && setMethod(v as PayMethod)}
              className="justify-start"
            >
              {METHODS.map((m) => (
                <ToggleGroupItem key={m} value={m}>
                  {t.pay.methods[m]}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          </Field>
          <Field>
            <LabelInfo htmlFor="pay-date" help={t.help.payDate}>
              {t.pay.date}
            </LabelInfo>
            <Input id="pay-date" type="date" max={today()} value={paidAt} onChange={(e) => setPaidAt(e.target.value)} />
          </Field>
          <Field>
            <LabelInfo htmlFor="pay-note" help={t.help.payNote}>
              {t.pay.note} ({t.common.optional})
            </LabelInfo>
            <Textarea id="pay-note" rows={2} maxLength={300} value={note} onChange={(e) => setNote(e.target.value)} />
          </Field>
        </FieldGroup>
        <DialogFooter>
          <Button disabled={amount === "" || bad || pay.isPending} onClick={() => pay.mutate()}>
            {pay.isPending && <Spinner data-icon="inline-start" />}
            {t.pay.accept}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function VoidDialog({ studentId, payment, onClose }: { studentId: string; payment: BillingPayment | null; onClose: () => void }) {
  const t = useT()
  const { money } = useFmt()
  const refresh = useRefresh(studentId)
  const [reason, setReason] = useState("")
  const run = useMutation({
    mutationFn: () => api.post(`/payments/${payment!.id}/void`, { reason: reason.trim() }),
    onSuccess: () => {
      toast.success(t.pay.voided)
      refresh()
      setReason("")
      onClose()
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  return (
    <Dialog open={!!payment} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {t.pay.voidTitle}
            {payment ? ` — ${money(payment.amount)}` : ""}
          </DialogTitle>
          <DialogDescription>{t.pay.voidDesc}</DialogDescription>
        </DialogHeader>
        <FieldGroup>
          <Field>
            <LabelInfo htmlFor="void-reason" help={t.help.payVoid}>
              {t.pay.voidReason}
            </LabelInfo>
            <Textarea id="void-reason" rows={2} maxLength={200} value={reason} onChange={(e) => setReason(e.target.value)} />
          </Field>
        </FieldGroup>
        <DialogFooter>
          <Button variant="destructive" disabled={reason.trim() === "" || run.isPending} onClick={() => run.mutate()}>
            {run.isPending && <Spinner data-icon="inline-start" />}
            {t.pay.voidConfirm}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
