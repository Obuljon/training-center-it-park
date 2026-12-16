/**
 * Markaz belgisi (matnli). Rasmiy logo fayllari (public/brand/) qo'shilgach, shu komponent
 * logoga almashtiriladi — boshqa joylar o'zgarmaydi.
 */
export function BrandMark({ sub, inverted = false }: { sub: string; inverted?: boolean }) {
  return (
    <span className="flex items-center gap-2.5">
      <span
        aria-hidden
        className={`grid size-9 grid-cols-2 gap-0.5 rounded-lg p-1.5 ${inverted ? "bg-white" : "bg-brand-700 dark:bg-white"}`}
      >
        {[0, 1, 2, 3].map((i) => (
          <span
            key={i}
            className={`rounded-[3px] ${i === 3 ? "opacity-40" : ""} ${inverted ? "bg-brand-700" : "bg-white dark:bg-brand-700"}`}
          />
        ))}
      </span>
      <span className="flex flex-col leading-none">
        <span className="text-lg font-bold tracking-tight">IT Park</span>
        <span className={`text-xs ${inverted ? "text-white/85" : "text-ink/70 dark:text-brand-100/80"}`}>{sub}</span>
      </span>
    </span>
  )
}
