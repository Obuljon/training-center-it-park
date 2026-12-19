import axios, { AxiosError } from "axios"

import { currentLang } from "@/i18n"
import { auth } from "@/lib/auth"

export const api = axios.create({ baseURL: import.meta.env.VITE_API_URL ?? "/api" })

api.interceptors.request.use((config) => {
  const token = auth.getToken()
  if (token) config.headers.Authorization = `Bearer ${token}`
  // Server xatolari tanlangan tilda qaytadi
  config.headers["Accept-Language"] = currentLang()
  return config
})

api.interceptors.response.use(
  (r) => r,
  (error: AxiosError<{ error?: string }>) => {
    if (error.response?.status === 401 && !location.pathname.startsWith("/login")) {
      auth.logout()
      location.href = "/login"
    }
    if (error.response?.data?.error === "password_change_required" && !location.pathname.startsWith("/account")) {
      location.href = "/account"
    }
    return Promise.reject(error)
  },
)

/** Backend xato xabarini olish: { error, message } */
export function errorMessage(e: unknown): string {
  if (e instanceof AxiosError) {
    const data = e.response?.data as { message?: string } | undefined
    return data?.message ?? e.message
  }
  return e instanceof Error ? e.message : "Noma'lum xato"
}

// ======== Tiplar (backend DTO'lari bilan bir xil) ========

export type Role = "owner" | "admin" | "manager" | "teacher" | "student"

export interface Person {
  id: string
  full_name: string
  phone: string | null
  username: string | null
  role: Role
  status: "active" | "inactive"
  birth_date: string | null
  photo_url: string | null
  bio: string | null
  show_on_landing: boolean
  /** Default owner birinchi kirganda true — login va parolni yangilamaguncha boshqa sahifalar yopiq */
  must_change_password: boolean
  language: Lang
  created_by: string | null
  created_at: string
  last_login_at: string | null
}

/** Sahifalangan ro'yxat (backend: `Page<T>`) */
export interface Page<T> {
  items: T[]
  total: number
}

export interface PersonStats {
  /** Shu odam qo'shgan foydalanuvchilar */
  created_count: number
  managers_created: number
  /** Mas'ul bo'lgan ochiq (qoralama yoki faol) guruhlar */
  open_groups: number
  created_by_name: string | null
}

export interface PersonDetail extends Person {
  stats: PersonStats
}

export interface AuditRow {
  id: number
  action: string
  entity: string
  entity_id: string | null
  payload: Record<string, unknown> | null
  actor_id: string | null
  actor_name: string | null
  created_at: string
}

export type Relation = "father" | "mother" | "guardian" | "parent"
export type Lang = "uz" | "ru" | "en"

/** Backend xato kodi (`error` maydoni) */
export function errorCode(e: unknown): string | undefined {
  return e instanceof AxiosError ? (e.response?.data as { error?: string } | undefined)?.error : undefined
}

export interface CaptchaChallenge {
  id: string
  image: string
  length: number
}

export interface ParentInput {
  full_name: string
  relation: Relation
  phone: string
  telegram_username: string
  notify_text: boolean
  notify_voice: boolean
  language: Lang
}

export interface ParentContact extends Omit<ParentInput, "telegram_username"> {
  id: string
  student_id: string
  telegram_username: string | null
  telegram_user_id: number | null
  is_active: boolean
  created_at: string
}

export interface StudentRow {
  id: string
  full_name: string
  phone: string | null
  status: string
  created_at: string
  parents_count: number
  telegram_linked: boolean
  groups: string[]
}

export interface StudentDetail extends Person {
  parents: ParentContact[]
  groups: {
    group_id: string
    group_name: string
    course_name: string
    enrollment_status: string
    joined_at: string
  }[]
}

export interface CourseModule {
  position?: number
  title: string
  topics: string[]
}

export interface Course {
  id: string
  slug: string
  name: string
  short_desc: string
  description: string
  level: "beginner" | "intermediate" | "advanced"
  price: number
  total_lessons: number
  image_url: string | null
  is_published: boolean
  created_at: string
}

export interface CourseDetail extends Course {
  modules: CourseModule[]
}

export interface Room {
  id: string
  name: string
  capacity: number
}

export interface Holiday {
  date: string
  name: string
}

export type GroupStatus = "draft" | "active" | "finished" | "cancelled"

export interface Group {
  id: string
  name: string
  course_id: string
  course_name: string
  teacher_id: string
  teacher_name: string
  manager_id: string
  manager_name: string
  room_id: string | null
  room_name: string | null
  start_date: string
  week_days: number[]
  start_time: string
  end_time: string
  total_lessons: number
  capacity: number
  status: GroupStatus
  is_open_for_enrollment: boolean
  students_count: number
  lessons_done: number
  end_date: string | null
  created_at: string
}

export interface GroupStudent {
  student_id: string
  full_name: string
  phone: string | null
  status: string
  joined_at: string
  absences: number
}

export interface Lesson {
  id: string
  lesson_no: number
  date: string
  start_time: string
  end_time: string
  teacher_id: string
  status: "scheduled" | "completed" | "cancelled"
  present: number
  absent: number
  marked: boolean
}

export interface TodayLesson {
  id: string
  group_id: string
  group_name: string
  course_name: string
  teacher_name: string
  room_name: string | null
  lesson_no: number
  total_lessons: number
  date: string
  start_time: string
  end_time: string
  status: string
  students_count: number
  marked: boolean
}

export type AttendanceStatus = "present" | "absent" | "late" | "excused"

export interface AttendanceSheet {
  lesson_id: string
  group_name: string
  course_name: string
  date: string
  start_time: string
  editable: boolean
  rows: { student_id: string; full_name: string; status: AttendanceStatus | null; has_parent_telegram: boolean }[]
}

export interface Lead {
  id: string
  full_name: string
  phone: string
  course_id: string | null
  course_name: string | null
  group_id: string | null
  source: string
  status: "new" | "contacted" | "trial" | "enrolled" | "rejected"
  note: string | null
  student_id: string | null
  created_at: string
}

export interface NotificationJob {
  id: string
  kind: string
  student_name: string
  parent_name: string
  parent_phone: string
  telegram_username: string | null
  send_text: boolean
  send_voice: boolean
  text: string
  language: Lang
  status: "pending" | "processing" | "sent" | "failed" | "cancelled" | "expired"
  attempts: number
  last_error: string | null
  send_after: string
  sent_at: string | null
  created_at: string
}

// ── Dashboard (backend: modules/dashboard.rs) ──
export interface RateInfo {
  attended: number
  marked: number
  /** null — ma'lumot yo'q */
  rate: number | null
}
export interface WeekCompare {
  current: RateInfo
  previous: RateInfo
  delta: number | null
}
export interface DashTodayLesson {
  id: string
  group_id: string
  group_name: string
  start_time: string
  end_time: string
  teacher_name: string
  room_name: string | null
  status: "scheduled" | "completed" | "cancelled"
  attendance_taken: boolean
  students: number
}
export interface OverdueLesson {
  id: string
  group_id: string
  group_name: string
  date: string
  start_time: string
  teacher_name: string
}
export interface DashLead {
  id: string
  full_name: string
  source: string
  course_name: string | null
  created_at: string
}
export interface StartingGroup {
  id: string
  name: string
  course_name: string
  start_date: string
  capacity: number
  enrolled: number
}
export interface AtRiskStudent {
  student_id: string
  full_name: string
  group_id: string
  group_name: string
  streak: number
  absent_30: number
  marked_30: number
}
export interface Listed<T> {
  items: T[]
  total: number
}
export interface AdminDashboard {
  kind: "admin"
  today: string
  kpi: {
    /** Faqat owner uchun keladi */
    admins?: { active: number; total: number }
    active_students: number
    active_groups: number
    teachers: number
    managers: number
    lessons_today: number
    attendance_week: WeekCompare
    leads_week: number
    leads_prev_week: number
    leads_30d: number
    enrolled_30d: number
    conversion: number | null
    students_without_group: number
  }
  attendance_30d: { date: string; attended: number; marked: number; rate: number | null }[]
  leads_by_source: { key: string; count: number }[]
  students_by_course: { key: string; count: number }[]
  today_lessons: DashTodayLesson[]
  overdue: Listed<OverdueLesson>
  new_leads: Listed<DashLead>
  at_risk: AtRiskStudent[]
  starting_groups: StartingGroup[]
  ungrouped: { id: string; full_name: string; created_at: string }[]
  system: { telegram_enabled: boolean; jobs_pending: number; jobs_failed: number }
}
export interface ManagerDashboard {
  kind: "manager"
  today: string
  active_groups: number
  active_students: number
  attendance_week: WeekCompare
  today_lessons: DashTodayLesson[]
  overdue: Listed<OverdueLesson>
  new_leads: Listed<DashLead>
  starting_groups: StartingGroup[]
  at_risk: AtRiskStudent[]
}
export interface TeacherDashboard {
  kind: "teacher"
  today: string
  attendance_week: WeekCompare
  today_lessons: DashTodayLesson[]
  overdue: Listed<OverdueLesson>
  groups: { id: string; name: string; course_name: string; students: number; attended: number; marked: number; rate: number | null }[]
  at_risk: AtRiskStudent[]
}
export interface StudentDashboard {
  kind: "student"
  today: string
  next_lessons: {
    id: string
    date: string
    start_time: string
    end_time: string
    group_name: string
    teacher_name: string
    room_name: string | null
  }[]
  attendance_30d: RateInfo
  attendance_all: RateInfo
  absent_all: number
  groups: {
    id: string
    name: string
    course_name: string
    teacher_name: string
    week_days: number[]
    start_time: string
    end_time: string
    lessons_done: number
    total_lessons: number
  }[]
}
export type DashboardData = AdminDashboard | ManagerDashboard | TeacherDashboard | StudentDashboard

// ── Chatbot (backend: modules/chat.rs, modules/faq.rs) ──
export interface ChatOverview {
  provider: "faq" | "anthropic"
  provider_configured: "faq" | "anthropic"
  api_key_set: boolean
  model: string
  daily_limit: number
  rate_limit_per_minute: number
  limits_backend: "redis" | "memory"
  today: { llm_requests: number; faq_replies: number; llm_errors: number }
  sessions_today: number
  sessions_30d: number
  chatbot_leads_30d: number
}

export interface ChatSession {
  id: string
  lang: "uz" | "ru" | "en"
  message_count: number
  lead_id: string | null
  lead_name: string | null
  first_message: string | null
  created_at: string
  last_at: string
}

export interface ChatMessageRow {
  id: number
  role: "user" | "assistant"
  content: string
  provider: string | null
  created_at: string
}

export interface FaqItem {
  id: string
  position: number
  question_uz: string
  question_ru: string
  question_en: string
  answer_uz: string
  answer_ru: string
  answer_en: string
  keywords: string
  is_published: boolean
  updated_at: string
}

export type FaqInput = Omit<FaqItem, "id" | "updated_at">

/** GET /api/notifications/status — Telegram xabarnomalari yoqilganmi (TELEGRAM_ENABLED) */
export interface NotificationsStatus {
  enabled: boolean
}
