import { CheckIcon, LanguagesIcon, MonitorIcon, MoonIcon, PaletteIcon, SunIcon } from "lucide-react"

import { LabelInfo } from "@/components/info-hint"
import { ACCENTS, ACCENT_SWATCH, useTheme, type Theme } from "@/components/theme-provider"
import { Button } from "@/components/ui/button"
import { Field, FieldGroup } from "@/components/ui/field"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { LANGS, useI18n, type Lang } from "@/i18n"
import { api } from "@/lib/api"
import { auth } from "@/lib/auth"

/** Til tanlash (UZ / RU / EN). Kirgan bo'lsa — profilga ham saqlanadi. */
export function LanguageSwitcher() {
  const { lang, setLang, t } = useI18n()
  const change = (l: Lang) => {
    setLang(l)
    if (auth.getToken()) api.post("/auth/language", { language: l }).catch(() => {})
  }
  return (
    <ToggleGroup type="single" variant="outline" size="sm" value={lang} onValueChange={(v) => v && change(v as Lang)}>
      {LANGS.map((l) => (
        <ToggleGroupItem key={l} value={l} aria-label={t.lang[l]}>
          {l.toUpperCase()}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}

/** Ko'rinish: til, yorug'/qorong'i rejim va asosiy rang — header'dagi tugma */
export function AppearanceMenu() {
  const { t } = useI18n()
  const { theme, setTheme, accent, setAccent } = useTheme()
  const modes: { value: Theme; label: string; icon: typeof SunIcon }[] = [
    { value: "light", label: t.appearance.light, icon: SunIcon },
    { value: "dark", label: t.appearance.dark, icon: MoonIcon },
    { value: "system", label: t.appearance.system, icon: MonitorIcon },
  ]

  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button variant="ghost" size="icon" aria-label={t.appearance.title}>
          <PaletteIcon />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-[23rem]">
        <FieldGroup className="gap-5">
          <p className="text-sm font-medium">{t.appearance.title}</p>
          <Field>
            <LabelInfo help={t.help.language}>
              <LanguagesIcon className="size-4" />
              {t.appearance.language}
            </LabelInfo>
            <LanguageSwitcher />
          </Field>
          <Field>
            <LabelInfo help={t.help.appearanceMode}>{t.appearance.mode}</LabelInfo>
            <ToggleGroup
              type="single"
              variant="outline"
              size="sm"
              className="w-full"
              value={theme}
              onValueChange={(v) => v && setTheme(v as Theme)}
            >
              {modes.map((m) => (
                <ToggleGroupItem key={m.value} value={m.value} aria-label={m.label}>
                  <m.icon />
                  {m.label}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          </Field>
          <Field>
            <LabelInfo help={t.help.appearanceColor}>{t.appearance.color}</LabelInfo>
            <div className="grid grid-cols-5 gap-2" role="radiogroup" aria-label={t.appearance.color}>
              {ACCENTS.map((a) => (
                <Tooltip key={a}>
                  <TooltipTrigger asChild>
                    <Button
                      type="button"
                      variant="outline"
                      size="icon"
                      role="radio"
                      aria-checked={accent === a}
                      aria-label={t.appearance.colors[a]}
                      onClick={() => setAccent(a)}
                      className="rounded-full data-[selected=true]:ring-2 data-[selected=true]:ring-ring"
                      data-selected={accent === a}
                    >
                      <span
                        className="flex size-5 items-center justify-center rounded-full"
                        style={{ background: ACCENT_SWATCH[a] }}
                      >
                        {accent === a && <CheckIcon className="size-3 text-white" />}
                      </span>
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>{t.appearance.colors[a]}</TooltipContent>
                </Tooltip>
              ))}
            </div>
          </Field>
        </FieldGroup>
      </PopoverContent>
    </Popover>
  )
}
