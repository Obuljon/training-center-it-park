// Server komponentlarda ishlatiladi: ma'lumot 5 daqiqada bir yangilanadi (ISR).
// Faqat /api/public/* — u yerda shaxsiy ma'lumot yo'q.
import type { Lang } from "./i18n"

const API = process.env.API_URL ?? "http://localhost:8080"

export type Level = "beginner" | "intermediate" | "advanced"

export type Course = {
  id: string
  slug: string
  name: string
  short_desc: string
  level: Level
  price: number
  total_lessons: number
  image_url: string | null
  next_start: string | null
}

export type PublicGroup = {
  id: string
  name: string
  start_date: string
  week_days: number[]
  start_time: string
  end_time: string
  teacher_name: string
  seats_left: number
}

export type CourseFull = {
  course: Course & { description: string }
  modules: { position: number; title: string; topics: string[] }[]
  groups: PublicGroup[]
}

export type UpcomingGroup = Omit<PublicGroup, "name"> & { course_name: string; course_slug: string; district: string | null }

export type Teacher = { id: string; full_name: string; photo_url: string | null; bio: string | null }

export type CenterInfo = {
  name: string
  address: string | null
  phone: string | null
  email: string | null
  telegram: string | null
  instagram: string | null
  map_url: string | null
}

export type Stats = { courses: number; active_groups: number; open_groups: number; teachers: number }

export type Faq = { id: string; question: string; answer: string }

async function get<T>(path: string, fallback: T): Promise<T> {
  try {
    const r = await fetch(`${API}/api/public${path}`, { next: { revalidate: 300 } })
    if (!r.ok) return fallback
    return (await r.json()) as T
  } catch {
    // Backend ishlamayotgan bo'lsa ham sahifa ochiladi
    return fallback
  }
}

export const getCourses = () => get<Course[]>("/courses", [])
export const getTeachers = () => get<Teacher[]>("/teachers", [])
export const getCourse = (slug: string) => get<CourseFull | null>(`/courses/${encodeURIComponent(slug)}`, null)
export const getUpcomingGroups = () => get<UpcomingGroup[]>("/groups", [])
export const getStats = () => get<Stats | null>("/stats", null)
export const getFaq = (lang: Lang) => get<Faq[]>(`/faq?lang=${lang}`, [])
export const getInfo = (lang: Lang) =>
  get<CenterInfo>(`/info?lang=${lang}`, {
    name: "IT Park",
    address: null,
    phone: null,
    email: null,
    telegram: null,
    instagram: null,
    map_url: null,
  })
