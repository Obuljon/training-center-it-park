"use client"

import { useState, type FormEvent } from "react"

type Option = { id: string; name: string }

export function LeadForm({ courses, courseId, groupId }: { courses?: Option[]; courseId?: string; groupId?: string }) {
  const [state, setState] = useState<"idle" | "sending" | "done" | "error">("idle")
  const [message, setMessage] = useState("")

  async function onSubmit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault()
    const fd = new FormData(e.currentTarget)
    setState("sending")
    try {
      const r = await fetch("/api/public/leads", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          full_name: fd.get("full_name"),
          phone: fd.get("phone"),
          course_id: fd.get("course_id") || courseId || null,
          group_id: groupId ?? null,
          website: fd.get("website") ?? "",
        }),
      })
      const data = await r.json()
      setMessage(data.message ?? "")
      setState(r.ok ? "done" : "error")
    } catch {
      setMessage("Internet aloqasini tekshiring")
      setState("error")
    }
  }

  if (state === "done") {
    return (
      <div className="rounded-2xl bg-green-50 p-6 text-green-800">
        <p className="text-lg font-semibold">Arizangiz qabul qilindi ✓</p>
        <p className="mt-1">{message}</p>
      </div>
    )
  }

  return (
    <form onSubmit={onSubmit} className="grid gap-4">
      <input name="full_name" required minLength={2} placeholder="Ismingiz" className="rounded-xl border border-black/10 px-4 py-3 outline-brand" />
      <input name="phone" required type="tel" defaultValue="+998" placeholder="+998 90 123 45 67" className="rounded-xl border border-black/10 px-4 py-3 outline-brand" />
      {courses && (
        <select name="course_id" className="rounded-xl border border-black/10 px-4 py-3 outline-brand" defaultValue="">
          <option value="">Qaysi kurs qiziqtiradi?</option>
          {courses.map((c) => (
            <option key={c.id} value={c.id}>{c.name}</option>
          ))}
        </select>
      )}
      {/* Botlar uchun tuzoq — odamlar ko'rmaydi */}
      <input name="website" tabIndex={-1} autoComplete="off" className="hidden" aria-hidden />
      <button disabled={state === "sending"} className="rounded-xl bg-brand px-6 py-3 font-semibold text-white hover:bg-brand-dark disabled:opacity-60">
        {state === "sending" ? "Yuborilmoqda..." : "Ariza qoldirish"}
      </button>
      {state === "error" && <p className="text-sm text-red-600">{message || "Xatolik yuz berdi"}</p>}
    </form>
  )
}
