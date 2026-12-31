import { RefreshCwIcon } from "lucide-react"
import { useCallback, useEffect, useState } from "react"

import { LabelInfo } from "@/components/info-hint"
import { Button } from "@/components/ui/button"
import { Field, FieldError } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Skeleton } from "@/components/ui/skeleton"
import { useT } from "@/i18n"
import { api, type CaptchaChallenge } from "@/lib/api"

/**
 * Captcha holati. Server har bir tekshiruvdan keyin captcha'ni o'chiradi (bir martalik),
 * shuning uchun har qanday muvaffaqiyatsiz yuborishdan keyin `refresh()` chaqiriladi.
 */
export function useCaptcha() {
  const [challenge, setChallenge] = useState<CaptchaChallenge | null>(null)
  const [answer, setAnswer] = useState("")
  const refresh = useCallback(async () => {
    setChallenge(null)
    setAnswer("")
    try {
      setChallenge((await api.get<CaptchaChallenge>("/captcha")).data)
    } catch {
      /* tarmoq xatosi — foydalanuvchi ↻ ni bosishi mumkin */
    }
  }, [])
  useEffect(() => {
    void refresh()
  }, [refresh])
  /** So'rov tanasiga qo'shiladigan maydonlar */
  const payload = { captcha_id: challenge?.id ?? null, captcha: answer }
  return { challenge, answer, setAnswer, refresh, payload }
}

export function CaptchaField({ captcha, error }: { captcha: ReturnType<typeof useCaptcha>; error?: string }) {
  const t = useT()
  return (
    <Field data-invalid={!!error}>
      <LabelInfo htmlFor="captcha" help={t.help.captcha}>
        {t.captcha.label}
      </LabelInfo>
      <div className="flex items-center gap-2">
        {captcha.challenge ? (
          <img
            src={captcha.challenge.image}
            alt={t.captcha.alt}
            width={240}
            height={90}
            className="h-14 w-36 shrink-0 rounded-md border bg-white object-cover"
          />
        ) : (
          <Skeleton className="h-14 w-36 shrink-0" />
        )}
        <Button type="button" variant="outline" size="icon" onClick={() => void captcha.refresh()} aria-label={t.captcha.refresh}>
          <RefreshCwIcon />
        </Button>
        <Input
          id="captcha"
          value={captcha.answer}
          onChange={(e) => captcha.setAnswer(e.target.value)}
          placeholder={t.captcha.placeholder}
          maxLength={captcha.challenge?.length ?? 5}
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          aria-invalid={!!error}
          required
          className="font-mono tracking-widest"
        />
      </div>
      <FieldError>{error}</FieldError>
    </Field>
  )
}
