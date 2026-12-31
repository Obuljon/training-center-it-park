import { InfoIcon } from "lucide-react"
import type { ReactNode } from "react"

import { Button } from "@/components/ui/button"
import { FieldLabel } from "@/components/ui/field"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { useT } from "@/i18n"

export type Help = { title: string; body: string }

/**
 * (i) tugmasi: bosilganda shu maydon/sozlama aynan nima qilishi haqida batafsil ma'lumot ochiladi.
 * Hover emas, bosish — telefonda ham ishlaydi. Matnlar `i18n/*.ts` dagi `help` bo'limida.
 */
export function InfoHint({ help, side = "top" }: { help: Help; side?: "top" | "right" | "bottom" | "left" }) {
  const t = useT()
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="size-6 shrink-0 rounded-full text-muted-foreground"
          aria-label={`${t.common.moreInfo}: ${help.title}`}
        >
          <InfoIcon />
        </Button>
      </PopoverTrigger>
      <PopoverContent side={side} className="w-80">
        <div className="flex flex-col gap-2">
          <p className="text-sm font-medium">{help.title}</p>
          {help.body.split("\n\n").map((para, i) => (
            <p key={i} className="text-sm whitespace-pre-line text-muted-foreground">
              {para}
            </p>
          ))}
        </div>
      </PopoverContent>
    </Popover>
  )
}

/** FieldLabel + (i) bir qatorda */
export function LabelInfo({ htmlFor, help, children }: { htmlFor?: string; help: Help; children: ReactNode }) {
  return (
    <div className="flex items-center gap-1">
      <FieldLabel htmlFor={htmlFor}>{children}</FieldLabel>
      <InfoHint help={help} />
    </div>
  )
}

/** Sahifa/karta sarlavhasi yonidagi (i) */
export function TitleInfo({ help, children }: { help: Help; children: ReactNode }) {
  return (
    <span className="inline-flex items-center gap-1">
      {children}
      <InfoHint help={help} />
    </span>
  )
}
