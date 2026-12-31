import { useMutation } from "@tanstack/react-query"
import { ImageIcon } from "lucide-react"
import { useRef } from "react"
import { toast } from "sonner"

import { LabelInfo, type Help } from "@/components/info-hint"
import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar"
import { Button } from "@/components/ui/button"
import { Field, FieldDescription } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { api, errorMessage } from "@/lib/api"

/**
 * Surat yuklash: fayl tanlanishi bilan serverga yuboriladi va `onChange` ga havolasi qaytadi.
 * Havola yozuvga forma saqlangandagina bog'lanadi. `value` bo'sh — surat yo'q.
 */
export function ImageUpload({
  id,
  purpose,
  label,
  help,
  hint,
  value,
  onChange,
}: {
  id: string
  purpose: "course" | "teacher"
  label: string
  help: Help
  hint: string
  value: string
  onChange: (url: string) => void
}) {
  const t = useT()
  const input = useRef<HTMLInputElement>(null)
  const upload = useMutation({
    mutationFn: async (file: File) => {
      const body = new FormData()
      body.append("file", file)
      return (await api.post<{ url: string }>("/files/images", body, { params: { purpose } })).data.url
    },
    onSuccess: onChange,
    onError: (e) => toast.error(errorMessage(e)),
    // shu faylni qayta tanlash ham ishlasin
    onSettled: () => {
      if (input.current) input.current.value = ""
    },
  })

  return (
    <Field>
      <LabelInfo htmlFor={id} help={help}>
        {label}
      </LabelInfo>
      <div className="flex items-center gap-3">
        <Avatar className={purpose === "course" ? "h-16 w-28 rounded-md" : "size-16"}>
          {value && <AvatarImage src={value} alt="" className="object-cover" />}
          <AvatarFallback className={purpose === "course" ? "rounded-md" : undefined}>
            {upload.isPending ? <Spinner /> : <ImageIcon />}
          </AvatarFallback>
        </Avatar>
        <div className="flex min-w-0 flex-1 flex-col items-start gap-2">
          <Input
            ref={input}
            id={id}
            type="file"
            accept="image/jpeg,image/png,image/webp"
            disabled={upload.isPending}
            onChange={(e) => {
              const file = e.target.files?.[0]
              if (file) upload.mutate(file)
            }}
          />
          {value && (
            <Button type="button" variant="outline" size="sm" onClick={() => onChange("")}>
              {t.upload.remove}
            </Button>
          )}
        </div>
      </div>
      <FieldDescription>{hint}</FieldDescription>
    </Field>
  )
}
