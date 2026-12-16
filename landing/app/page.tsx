import Link from "next/link"

import { LeadForm } from "@/components/lead-form"
import { LEVEL, getCourses, getTeachers, money, uzDate } from "@/lib/api"

export const revalidate = 300

export default async function Home() {
  const [courses, teachers] = await Promise.all([getCourses(), getTeachers()])

  return (
    <main>
      <section className="mx-auto grid max-w-6xl items-center gap-12 px-6 py-20 md:grid-cols-2">
        <div>
          <p className="mb-4 inline-block rounded-full bg-brand/10 px-3 py-1 text-sm font-medium text-brand">Qabul ochiq</p>
          <h1 className="text-4xl font-bold leading-tight md:text-5xl">
            Dasturlashni amalda o'rganing — <span className="text-brand">IT Park</span>da
          </h1>
          <p className="mt-6 text-lg text-black/70">
            Kichik guruhlar, real loyihalar va tajribali ustozlar. Ota-onalar farzandining davomati haqida Telegram orqali
            darhol xabar oladi.
          </p>
          <div className="mt-8 flex gap-3">
            <Link href="#kurslar" className="rounded-full bg-brand px-6 py-3 font-semibold text-white hover:bg-brand-dark">
              Kurslarni ko'rish
            </Link>
            <Link href="#ariza" className="rounded-full border border-black/10 px-6 py-3 font-semibold hover:bg-black/5">
              Bepul maslahat
            </Link>
          </div>
        </div>
        <div className="grid grid-cols-2 gap-4">
          {[
            ["12–15", "o'quvchi guruhda"],
            [String(courses.length || "—"), "yo'nalish"],
            ["Telegram", "ota-onaga xabar"],
            ["Amaliy", "loyihalar bilan"],
          ].map(([a, b]) => (
            <div key={b} className="rounded-3xl bg-black/[0.03] p-6">
              <div className="text-2xl font-bold">{a}</div>
              <div className="text-sm text-black/60">{b}</div>
            </div>
          ))}
        </div>
      </section>

      <section id="kurslar" className="mx-auto max-w-6xl scroll-mt-20 px-6 py-12">
        <h2 className="text-3xl font-bold">Kurslar</h2>
        {courses.length === 0 ? (
          <p className="mt-6 text-black/60">Kurslar tez orada e'lon qilinadi.</p>
        ) : (
          <div className="mt-8 grid gap-6 md:grid-cols-2 lg:grid-cols-3">
            {courses.map((c) => (
              <Link key={c.id} href={`/courses/${c.slug}`} className="group flex flex-col rounded-3xl border border-black/10 p-6 transition hover:border-brand hover:shadow-lg">
                <div className="flex items-center justify-between text-xs text-black/50">
                  <span>{LEVEL[c.level]}</span>
                  <span>{c.total_lessons} dars</span>
                </div>
                <h3 className="mt-3 text-xl font-semibold group-hover:text-brand">{c.name}</h3>
                <p className="mt-2 flex-1 text-black/70">{c.short_desc}</p>
                <div className="mt-6 flex items-end justify-between">
                  <div>
                    <div className="text-lg font-bold">{money(c.price)}</div>
                    <div className="text-xs text-black/50">oyiga</div>
                  </div>
                  {c.next_start && <div className="text-sm text-brand">Start: {uzDate(c.next_start)}</div>}
                </div>
              </Link>
            ))}
          </div>
        )}
      </section>

      {teachers.length > 0 && (
        <section id="ustozlar" className="mx-auto max-w-6xl scroll-mt-20 px-6 py-12">
          <h2 className="text-3xl font-bold">Ustozlarimiz</h2>
          <div className="mt-8 grid gap-6 sm:grid-cols-2 lg:grid-cols-4">
            {teachers.map((t) => (
              <div key={t.id} className="rounded-3xl bg-black/[0.03] p-6">
                <div className="flex size-14 items-center justify-center rounded-full bg-brand text-lg font-bold text-white">
                  {t.full_name.split(" ").map((s) => s[0]).slice(0, 2).join("")}
                </div>
                <div className="mt-4 font-semibold">{t.full_name}</div>
                {t.bio && <p className="mt-1 text-sm text-black/60">{t.bio}</p>}
              </div>
            ))}
          </div>
        </section>
      )}

      <section id="ariza" className="mx-auto max-w-6xl scroll-mt-20 px-6 py-12">
        <div className="grid gap-10 rounded-3xl bg-ink p-8 text-white md:grid-cols-2 md:p-12">
          <div>
            <h2 className="text-3xl font-bold">Kursga yoziling</h2>
            <p className="mt-4 text-white/70">
              Ariza qoldiring — menejerimiz qo'ng'iroq qilib, sizga mos guruh va bepul sinov darsini taklif qiladi.
            </p>
          </div>
          <div className="rounded-2xl bg-white p-6 text-ink">
            <LeadForm courses={courses.map((c) => ({ id: c.id, name: c.name }))} />
          </div>
        </div>
      </section>
    </main>
  )
}
