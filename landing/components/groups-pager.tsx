"use client"

import { useState, type ReactNode } from "react"

const PAGE_SIZE = 7

type Labels = { prev: string; next: string; page: string }

/**
 * Guruhlar ro'yxati: bir sahifada 7 tadan (sahifa juda uzayib ketmasin). Qatorlar serverda tayyorlanadi,
 * bu yerda faqat sahifalash holati: mobilda kartochkalar, kompyuterda jadval.
 */
export function GroupsPager({ cards, rows, head, labels }: { cards: ReactNode[]; rows: ReactNode[]; head: ReactNode; labels: Labels }) {
  const total = Math.max(1, Math.ceil(cards.length / PAGE_SIZE))
  const [page, setPage] = useState(0)
  const p = Math.min(page, total - 1)
  const from = p * PAGE_SIZE
  const go = (n: number) => setPage(Math.min(total - 1, Math.max(0, n)))

  return (
    <div>
      <ul className="mt-8 flex min-h-64 flex-col gap-3 md:hidden">{cards.slice(from, from + PAGE_SIZE)}</ul>
      <div className="relative mt-8 hidden overflow-x-auto rounded-2xl border border-ink/12 md:block dark:border-white/15">
        <table className="w-full text-left">
          {head}
          <tbody className="divide-y divide-ink/10 dark:divide-white/10">{rows.slice(from, from + PAGE_SIZE)}</tbody>
        </table>
      </div>
      {total > 1 && (
        <nav aria-label={labels.page} className="mt-6 flex items-center justify-center gap-3">
          <button
            type="button"
            onClick={() => go(p - 1)}
            disabled={p === 0}
            aria-label={labels.prev}
            className="flex size-11 items-center justify-center rounded-full border-2 border-brand-700 text-brand-800 transition hover:bg-brand-700 hover:text-white disabled:opacity-35 disabled:hover:bg-transparent disabled:hover:text-brand-800 dark:border-brand-300 dark:text-brand-200 dark:hover:bg-brand-300 dark:hover:text-brand-950"
          >
            <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
              <path d="M15 5l-7 7 7 7" />
            </svg>
          </button>
          <ol className="flex items-center gap-1.5">
            {Array.from({ length: total }, (_, i) => (
              <li key={i}>
                <button
                  type="button"
                  onClick={() => go(i)}
                  aria-label={`${labels.page} ${i + 1}`}
                  aria-current={i === p ? "page" : undefined}
                  className={`flex size-9 items-center justify-center rounded-full text-sm font-semibold tabular-nums transition ${
                    i === p ? "bg-brand-700 text-white" : "hover:bg-brand-100 dark:hover:bg-white/10"
                  }`}
                >
                  {i + 1}
                </button>
              </li>
            ))}
          </ol>
          <button
            type="button"
            onClick={() => go(p + 1)}
            disabled={p === total - 1}
            aria-label={labels.next}
            className="flex size-11 items-center justify-center rounded-full border-2 border-brand-700 text-brand-800 transition hover:bg-brand-700 hover:text-white disabled:opacity-35 disabled:hover:bg-transparent disabled:hover:text-brand-800 dark:border-brand-300 dark:text-brand-200 dark:hover:bg-brand-300 dark:hover:text-brand-950"
          >
            <svg aria-hidden viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
              <path d="M9 5l7 7-7 7" />
            </svg>
          </button>
        </nav>
      )}
    </div>
  )
}
