import type { Metadata } from "next"
import { notFound } from "next/navigation"

import { LeadForm } from "@/components/lead-form"
import { DAYS, LEVEL, getCourse, money, uzDate } from "@/lib/api"

export const revalidate = 300

type Props = { params: Promise<{ slug: string }> }

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const data = await getCourse((await params).slug)
  return data
    ? { title: `${data.course.name} — IT Park o'quv markazi`, description: data.course.short_desc }
    : { title: "Kurs topilmadi" }
}

export default async function CoursePage({ params }: Props) {
  const data = await getCourse((await params).slug)
  if (!data) notFound()
  const { course, modules, groups } = data

  return (
    <main className="mx-auto max-w-6xl px-6 py-16">
      <div className="grid gap-12 lg:grid-cols-[1fr_380px]">
        <div>
          <p className="text-sm text-brand">{LEVEL[course.level]} · {course.total_lessons} dars</p>
          <h1 className="mt-2 text-4xl font-bold">{course.name}</h1>
          <p className="mt-4 text-lg text-black/70">{course.short_desc}</p>
          {course.description && <p className="mt-6 whitespace-pre-line text-black/80">{course.description}</p>}

          {modules.length > 0 && (
            <>
              <h2 className="mt-12 text-2xl font-bold">Dastur</h2>
              <ol className="mt-6 grid gap-4">
                {modules.map((m) => (
                  <li key={m.position} className="rounded-2xl border border-black/10 p-5">
                    <div className="font-semibold">
                      <span className="mr-2 text-brand">{m.position}.</span>
                      {m.title}
                    </div>
                    {m.topics.length > 0 && (
                      <div className="mt-3 flex flex-wrap gap-2">
                        {m.topics.map((t) => (
                          <span key={t} className="rounded-full bg-black/[0.04] px-3 py-1 text-sm">{t}</span>
                        ))}
                      </div>
                    )}
                  </li>
                ))}
              </ol>
            </>
          )}

          <h2 className="mt-12 text-2xl font-bold">Yaqin guruhlar</h2>
          {groups.length === 0 ? (
            <p className="mt-4 text-black/60">Yangi guruh ochilishi bilan xabar beramiz — ariza qoldiring.</p>
          ) : (
            <div className="mt-6 grid gap-4 sm:grid-cols-2">
              {groups.map((g) => (
                <div key={g.id} className="rounded-2xl border border-black/10 p-5">
                  <div className="flex items-center justify-between">
                    <span className="font-semibold">{g.name}</span>
                    <span className={g.seats_left > 0 ? "text-sm text-green-700" : "text-sm text-red-600"}>
                      {g.seats_left > 0 ? `${g.seats_left} ta joy bor` : "Joy qolmadi"}
                    </span>
                  </div>
                  <div className="mt-3 text-sm text-black/70">
                    <div>Start: {uzDate(g.start_date)}</div>
                    <div>{g.week_days.map((d) => DAYS[d]).join(", ")} · {g.start_time.slice(0, 5)}–{g.end_time.slice(0, 5)}</div>
                    <div>Ustoz: {g.teacher_name}</div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>

        <aside className="h-fit rounded-3xl border border-black/10 p-6 lg:sticky lg:top-24">
          <div className="text-3xl font-bold">{money(course.price)}</div>
          <div className="text-sm text-black/50">oyiga</div>
          <div className="mt-6">
            <LeadForm courseId={course.id} />
          </div>
        </aside>
      </div>
    </main>
  )
}
