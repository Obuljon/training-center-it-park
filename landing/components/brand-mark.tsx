import { MARK_PATH, WORD_PATH } from "@/lib/brand-paths"

/**
 * IT Park rasmiy logotipi: yashil belgi + "IT PARK" yozuvi (gorizontal).
 * Belgi doim #7eba27; yozuv `currentColor` — yorug' rejimda #323232 (body matni), qorong'i fonda och rang.
 * Asl logo fayli: public/brand/logo.svg (yozuvli, vertikal), public/brand/logo-mark.svg (faqat belgi).
 */
export function BrandMark({ sub, showSub = false, subClassName = "" }: { sub: string; showSub?: boolean; subClassName?: string }) {
  // viewBox: belgi (5361×4766) + bo'shliq 900 + yozuv (7576×1553), yozuv belgi markaziga tekislangan
  return (
    <span className="flex items-center gap-3">
      <svg viewBox="0 0 13837 4766" role="img" aria-label="IT Park" className="h-10 w-auto shrink-0 max-[359px]:h-8">
        <path fill="#7eba27" transform="translate(-7813 -10742)" d={MARK_PATH} />
        <path fill="currentColor" transform="translate(-444 -14595.5)" d={WORD_PATH} />
      </svg>
      {showSub ? (
        <span className={`border-l border-current/25 pl-3 text-xs leading-tight opacity-80 ${subClassName}`}>{sub}</span>
      ) : (
        <span className="sr-only">{sub}</span>
      )}
    </span>
  )
}
