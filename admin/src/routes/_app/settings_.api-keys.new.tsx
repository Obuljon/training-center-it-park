import { useMutation, useQueryClient } from "@tanstack/react-query"
import { Link, createFileRoute, redirect, useNavigate } from "@tanstack/react-router"
import { ArrowLeftIcon, ExternalLinkIcon, PlusIcon } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"

import { PasswordInput } from "@/components/password-input"
import { LabelInfo } from "@/components/info-hint"
import { PROVIDER_NAMES } from "@/components/key-chat"
import { PageHeader } from "@/components/page"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Field, FieldGroup } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useT } from "@/i18n"
import { api, errorMessage, AI_PROVIDERS, PROVIDER_GUIDE, guessProvider, type ApiKeyProvider } from "@/lib/api"
import { auth } from "@/lib/auth"

export const Route = createFileRoute("/_app/settings_/api-keys/new")({
  // Kalitlarni faqat owner va admin boshqaradi
  beforeLoad: () => {
    const role = auth.getUser()?.role
    if (role !== "owner" && role !== "admin") throw redirect({ to: "/settings" })
  },
  component: NewApiKey,
})

function NewApiKey() {
  const t = useT()
  const qc = useQueryClient()
  const navigate = useNavigate()
  const [provider, setProvider] = useState<ApiKeyProvider>("anthropic")
  const [label, setLabel] = useState("")
  const [key, setKey] = useState("")
  const [isFree, setIsFree] = useState(false)
  const [endpoint, setEndpoint] = useState("")
  const [model, setModel] = useState("")
  const add = useMutation({
    mutationFn: () => api.post("/api-keys", { provider, label, key, is_free: isFree, endpoint: endpoint.trim() || undefined, model: model.trim() || undefined }),
    onSuccess: async () => {
      toast.success(t.settings.keySaved)
      await qc.invalidateQueries({ queryKey: ["api-keys"] })
      await navigate({ to: "/settings" })
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const onSubmit = (e: FormEvent) => {
    e.preventDefault()
    add.mutate()
  }
  return (
    <>
      <Button variant="ghost" size="sm" className="self-start" asChild>
        <Link to="/settings">
          <ArrowLeftIcon data-icon="inline-start" />
          {t.settings.keyBack}
        </Link>
      </Button>
      <PageHeader title={t.settings.keyNew} description={t.settings.keyWriteOnly} />
      <Card className="max-w-3xl">
        <CardContent>
              <form onSubmit={onSubmit} autoComplete="off">
                <FieldGroup>
                  <Field>
                    <LabelInfo help={t.help.apiKeyProvider}>{t.settings.keyProvider}</LabelInfo>
                    <ToggleGroup
                      type="single"
                      variant="outline"
                      spacing={2}
                      className="flex-wrap justify-start"
                      value={provider}
                      onValueChange={(v) => v && setProvider(v as ApiKeyProvider)}
                    >
                      {AI_PROVIDERS.map((p) => (
                        <ToggleGroupItem key={p} value={p}>
                          {PROVIDER_NAMES[p]}
                        </ToggleGroupItem>
                      ))}
                    </ToggleGroup>
                  </Field>
                  <Alert>
                    <AlertTitle className="flex flex-wrap items-center gap-2">
                      {PROVIDER_NAMES[provider]}
                      <Badge variant={PROVIDER_GUIDE[provider].free ? "default" : "outline"}>
                        {PROVIDER_GUIDE[provider].free ? t.settings.keyGuideFreeYes : t.settings.keyGuideFreeNo}
                      </Badge>
                    </AlertTitle>
                    <AlertDescription className="flex flex-col gap-2">
                      <p>{t.settings.keyGuide[provider]}</p>
                      <p>{t.settings.keyGuideWarn}</p>
                      <Button asChild variant="outline" size="sm" className="w-fit">
                        <a href={PROVIDER_GUIDE[provider].url} target="_blank" rel="noopener noreferrer">
                          <ExternalLinkIcon data-icon="inline-start" />
                          {t.settings.keyGuideGet}
                        </a>
                      </Button>
                    </AlertDescription>
                  </Alert>
                  <div className="flex flex-wrap items-start gap-2">
                    <Field className="min-w-72 flex-1">
                      <LabelInfo htmlFor="k-endpoint" help={t.help.apiKeyEndpoint}>
                        {t.settings.keyEndpoint}
                      </LabelInfo>
                      <Input
                        id="k-endpoint"
                        type="url"
                        maxLength={300}
                        spellCheck={false}
                        placeholder={PROVIDER_GUIDE[provider].endpoint}
                        value={endpoint}
                        onChange={(e) => setEndpoint(e.target.value)}
                      />
                    </Field>
                    <Field className="w-64">
                      <LabelInfo htmlFor="k-model" help={t.help.apiKeyModel}>
                        {t.settings.keyModel}
                      </LabelInfo>
                      <Input
                        id="k-model"
                        maxLength={80}
                        spellCheck={false}
                        placeholder={PROVIDER_GUIDE[provider].model}
                        value={model}
                        onChange={(e) => setModel(e.target.value)}
                      />
                    </Field>
                  </div>
                  <div className="flex flex-wrap items-end gap-2">
                    <Field className="w-56">
                      <LabelInfo htmlFor="k-label" help={t.help.apiKeyName}>
                        {t.settings.keyName}
                      </LabelInfo>
                      <Input
                        id="k-label"
                        maxLength={40}
                        placeholder={t.settings.keyNamePlaceholder}
                        value={label}
                        onChange={(e) => setLabel(e.target.value)}
                        required
                      />
                    </Field>
                    <Field className="min-w-64 flex-1">
                      <LabelInfo htmlFor="k-key" help={t.help.apiKeyField}>
                        {t.settings.keyLabel}
                      </LabelInfo>
                      <PasswordInput
                        id="k-key"
                        autoComplete="new-password"
                        spellCheck={false}
                        placeholder={t.settings.keyPlaceholder}
                        value={key}
                        onChange={(e) => {
                          setKey(e.target.value)
                          const g = guessProvider(e.target.value)
                          if (g) setProvider(g)
                        }}
                        required
                      />
                    </Field>
                    <Field orientation="horizontal" className="w-auto items-center">
                      <Switch id="k-free" checked={isFree} onCheckedChange={setIsFree} />
                      <LabelInfo htmlFor="k-free" help={t.help.apiKeyFree}>
                        {t.settings.keyFreeLabel}
                      </LabelInfo>
                    </Field>
                    <Button type="submit" disabled={!label.trim() || !key.trim() || add.isPending}>
                      <PlusIcon data-icon="inline-start" />
                      {t.settings.keyAdd}
                    </Button>
                  </div>
                </FieldGroup>
              </form>
        </CardContent>
      </Card>
    </>
  )
}
