import { useMutation, useQueryClient } from "@tanstack/react-query"
import { KeyRoundIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { CredentialsDialog } from "@/components/credentials-dialog"
import { TwoFactorReset } from "@/components/two-factor-reset"
import { LabelInfo } from "@/components/info-hint"
import { StatusBadge } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldGroup } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage, type Person } from "@/lib/api"
import { useFmt } from "@/lib/format"

const LOGIN_RE = /^[a-z0-9_.@-]{3,64}$/

/**
 * O'quvchining panelga kirishi: login (yoki telefon) va vaqtinchalik parol.
 * O'quvchini yaratishdan alohida ham berilishi/tiklanishi mumkin.
 */
export function StudentAccess({ student }: { student: Person }) {
  const t = useT()
  const { dateTime } = useFmt()
  const qc = useQueryClient()
  const [login, setLogin] = useState(student.username ?? "")
  const [creds, setCreds] = useState<{ login: string; password: string } | null>(null)
  const loginValue = login.trim().toLowerCase()
  const loginBad = loginValue !== "" && !LOGIN_RE.test(loginValue)
  const target = loginValue || student.username || student.phone || ""
  // Logini yo'q bo'lsa tizim o'zi yaratadi
  const canIssue = !loginBad

  const issue = useMutation({
    mutationFn: async () => {
      // Avval login (o'zgargan bo'lsa), keyin yangi vaqtinchalik parol
      if (loginValue && loginValue !== (student.username ?? "")) await api.patch(`/persons/${student.id}`, { username: loginValue })
      return api.post<{ temporary_password: string; login: string | null }>(`/persons/${student.id}/reset-password`).then((r) => r.data)
    },
    onSuccess: (r) => {
      setCreds({ login: r.login ?? target, password: r.temporary_password })
      qc.invalidateQueries({ queryKey: ["student", student.id] })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const hasAccess = !!student.username || student.last_login_at !== null || student.must_change_password

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          {t.access.title}
          <StatusBadge status={hasAccess ? "active" : "inactive"}>{hasAccess ? t.access.on : t.access.off}</StatusBadge>
        </CardTitle>
        <CardDescription>
          {student.last_login_at ? t.access.lastLogin(dateTime(student.last_login_at)) : t.access.desc}
        </CardDescription>
      </CardHeader>
      <CardContent>
        <FieldGroup>
          <Field data-invalid={loginBad}>
            <LabelInfo htmlFor="acc-login" help={t.help.accessLogin}>
              {t.access.login} ({t.common.optional})
            </LabelInfo>
            <Input
              id="acc-login"
              autoComplete="off"
              placeholder={student.phone ?? "aziz.karimov"}
              value={login}
              aria-invalid={loginBad}
              onChange={(e) => setLogin(e.target.value)}
            />
            {loginBad && <p className="text-sm text-destructive">{t.access.v.login}</p>}
          </Field>
        </FieldGroup>
      </CardContent>
      <CardFooter className="justify-between gap-2 border-t">
        <p className="text-sm text-muted-foreground">{canIssue ? t.access.hint : t.access.needLogin}</p>
        <TwoFactorReset person={student} />
        <Button onClick={() => issue.mutate()} disabled={!canIssue || issue.isPending}>
          {issue.isPending ? <Spinner data-icon="inline-start" /> : <KeyRoundIcon data-icon="inline-start" />}
          {hasAccess ? t.access.reset : t.access.open}
        </Button>
      </CardFooter>
      <CredentialsDialog creds={creds} onClose={() => setCreds(null)} />
    </Card>
  )
}
