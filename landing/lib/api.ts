// Server komponentlarda ishlatiladi: ma'lumot 5 daqiqada bir yangilanadi (ISR)
const API = process.env.API_URL ?? "http://localhost:8080"

export type Course = {
  id: string
  slug: string
  name: string
  short_desc: string
  level: "beginner" | "intermediate" | "advanced"
  price: number
  total_lessons: number
  image_url: string | null
  next_start: string | null
}

export type CourseFull = {
  course: Course & { description: string }
  modules: { position: number; title: string; topics: string[] }[]
  groups: {
    id: string
    name: string
    start_date: string
    week_days: number[]
    start_time: string
    end_time: string
    teacher_name: string
    seats_left: number
  }[]
}

export type Teacher = { id: string; full_name: string; photo_url: string | null; bio: string | null }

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
export const getCourse = (slug: string) => get<CourseFull | null>(`/courses/${slug}`, null)

export const LEVEL = { beginner: "Boshlang'ich", intermediate: "O'rta", advanced: "Yuqori" } as const
export const DAYS = ["", "Du", "Se", "Ch", "Pa", "Ju", "Sh", "Ya"]
const MONTHS = ["yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr", "noyabr", "dekabr"]
export const uzDate = (d: string) => {
  const [, m, day] = d.split("-").map(Number)
  return `${day}-${MONTHS[m - 1]}`
}
export const money = (n: number) => new Intl.NumberFormat("uz-UZ").format(n) + " so'm"
