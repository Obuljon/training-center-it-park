import { createFileRoute, redirect, useNavigate } from "@tanstack/react-router"
import { GraduationCapIcon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { api, errorMessage, type Person } from "@/lib/api"
import { auth } from "@/lib/auth"

export const Route = createFileRoute("/login")({
  beforeLoad: () => {
    if (auth.getToken()) throw redirect({ to: "/" })
  },
  component: LoginPage,
})

function LoginPage() {
  const navigate = useNavigate()
  const [phone, setPhone] = useState("+998")
  const [password, setPassword] = useState("")
  const [loading, setLoading] = useState(false)

  async function onSubmit(e: FormEvent) {
    e.preventDefault()
    setLoading(true)
    try {
      const { data } = await api.post<{ token: string; user: Person }>("/auth/login", { phone, password })
      if (data.user.role === "student") {
        toast.error("O'quvchilar kabineti hali tayyor emas")
        return
      }
      auth.login(data.token, data.user)
      navigate({ to: "/" })
    } catch (err) {
      toast.error(errorMessage(err))
    } finally {
      setLoading(false)
    }
  }

  return (
    <div className="flex min-h-svh items-center justify-center bg-muted p-6">
      <Card className="w-full max-w-sm">
        <CardHeader className="items-center text-center">
          <div className="mx-auto mb-2 flex size-12 items-center justify-center rounded-xl bg-primary text-primary-foreground">
            <GraduationCapIcon className="size-6" />
          </div>
          <CardTitle className="text-xl">IT Park o'quv markazi</CardTitle>
          <CardDescription>Boshqaruv paneliga kirish</CardDescription>
        </CardHeader>
        <CardContent>
          <form onSubmit={onSubmit}>
            <FieldGroup>
              <Field>
                <FieldLabel htmlFor="phone">Telefon raqam</FieldLabel>
                <Input id="phone" value={phone} onChange={(e) => setPhone(e.target.value)} autoComplete="username" required />
              </Field>
              <Field>
                <FieldLabel htmlFor="password">Parol</FieldLabel>
                <Input
                  id="password"
                  type="password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  autoComplete="current-password"
                  required
                />
              </Field>
              <Button type="submit" disabled={loading}>
                {loading && <Spinner data-icon="inline-start" />}
                Kirish
              </Button>
            </FieldGroup>
          </form>
        </CardContent>
      </Card>
    </div>
  )
}
