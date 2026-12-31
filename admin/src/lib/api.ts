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
    // Xodim hali emailini tasdiqlamagan — profil sahifasida ulaydi
    if (error.response?.data?.error === "email_required" && !location.pathname.startsWith("/account")) {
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
  /** Admin o'chirishga qo'yilgan bo'lsa — arxivlanadigan vaqt */
  deletion_at: string | null
  /** Email kod himoyasi yoqilgan */
  two_factor: boolean
}

export interface TwoFactorChallenge {
  challenge: string
  /** Yashirilgan manzil */
  email: string
  /** Xat ketmagan bo'lsa — faqat zaxira kod ishlaydi */
  sent: boolean
  expires_in: number
  resend_in: number
}

export interface TwoFactorStatus {
  enabled: boolean
  email: string | null
  required: boolean
  available: boolean
  backup_left: number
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

export interface Credentials {
  login: string
  password: string
}

/** GET /api/my/lessons */
export interface MyLesson {
  lesson_no: number
  date: string
  start_time: string
  end_time: string
  status: "scheduled" | "completed" | "cancelled"
  attendance: "present" | "absent" | "late" | "excused" | null
  title: string | null
  content: string | null
}

export interface MyGroup {
  id: string
  name: string
  course_name: string
  teacher_name: string
  enrollment_status: "active" | "finished"
  missed: number
  lessons: MyLesson[]
}

export interface StudentDetail extends Person {
  /** Faqat yaratish javobida */
  credentials?: Credentials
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
  study_language: StudyLang | null
  created_at: string
}

export interface CourseDetail extends Course {
  modules: CourseModule[]
}

export const AI_PROVIDERS = ["anthropic", "openai", "gemini", "mistral", "deepseek", "groq"] as const
/** Admin AI agenti (backend `modules/agent.rs` `AgentOut`) */
export type AgentInfo = {
  id: string
  name: string
  instructions: string
  api_key_id: string | null
  tools: string[]
  ready: boolean
  unsupported: boolean
  key_label: string | null
  /** Navbatda ishlaydigan AI kalitlar soni */
  key_count: number
}
export type AgentInput = { name: string; instructions: string; api_key_id: string | null; tools: string[] }
export type AgentNotificationKind = "ask" | "confirm" | "done" | "failed"
export type AgentNotification = {
  id: number
  agent_id: string
  agent_name: string
  conversation_id: string
  kind: AgentNotificationKind
  text: string
  created_at: string
  read: boolean
}
export type AgentNotifications = { unread: number; items: AgentNotification[] }

/** GET /chat/interests — chatbot aniqlagan qiziqishlar (backend `chat::interests`) */
export type ChatInterests = {
  days: number
  sessions: number
  sessions_with_interest: number
  courses: { course_id: string; name: string; sessions: number; strong: number; leads: number }[]
  topics: { topic: string; sessions: number; strong: number; covered: boolean }[]
  goals: { key: string; sessions: number }[]
  levels: { key: string; sessions: number }[]
  districts: { key: string; sessions: number }[]
}

export type ApiKeyProvider = (typeof AI_PROVIDERS)[number]

/** Kalit boshlanishidan provayderni taniydi (backend `secrets::guess_provider` bilan bir xil) */
export function guessProvider(key: string): ApiKeyProvider | null {
  const k = key.trim()
  if (k.startsWith("gsk_")) return "groq"
  if (k.startsWith("sk-ant-")) return "anthropic"
  if (k.startsWith("AIza")) return "gemini"
  return null
}

/** Kalit olish sahifasi, bepul tarif va standart manzil/model (backend `domain/llm.rs` bilan bir xil; forma placeholder'lari uchun). Matnlar: i18n settings.keyGuide */
export const PROVIDER_GUIDE: Record<ApiKeyProvider, { url: string; free: boolean; endpoint: string; model: string }> = {
  anthropic: { url: "https://console.anthropic.com/settings/keys", free: false, endpoint: "https://api.anthropic.com/v1/messages", model: "claude-haiku-5-5" },
  openai: { url: "https://platform.openai.com/api-keys", free: false, endpoint: "https://api.openai.com/v1/chat/completions", model: "gpt-4o-mini" },
  gemini: { url: "https://aistudio.google.com/apikey", free: true, endpoint: "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions", model: "gemini-3.5-flash-lite" },
  mistral: { url: "https://console.mistral.ai/api-keys", free: true, endpoint: "https://api.mistral.ai/v1/chat/completions", model: "mistral-small-latest" },
  deepseek: { url: "https://platform.deepseek.com/api_keys", free: false, endpoint: "https://api.deepseek.com/chat/completions", model: "deepseek-chat" },
  groq: { url: "https://console.groq.com/keys", free: true, endpoint: "https://api.groq.com/openai/v1/responses", model: "openai/gpt-oss-20b" },
}

/** Saqlangan AI kalit — kalitning o'zi hech qachon qaytmaydi, faqat nomi va oxirgi 4 belgi */
export interface ApiKey {
  id: string
  provider: ApiKeyProvider
  label: string
  hint: string
  is_default: boolean
  is_free: boolean
  /** Landing chatbot shu kalit bilan javob beradi (faqat owner'ning kaliti) */
  use_for_chat: boolean
  /** To'liq murojaat manzili; null — provayderning standarti */
  endpoint: string | null
  /** Standart model; null — provayderning standarti */
  model: string | null
  created_at: string
  updated_at: string
}

/** Kalitni sinash chatidagi xabar */
export interface KeyChatMsg {
  role: "user" | "assistant"
  content: string
}

/** POST /api-keys/{id}/chat — provayder xatosi ham 200 bilan `ok: false` qaytadi */
export interface KeyChatResult {
  ok: boolean
  reply: string | null
  error: "invalid_key" | "rate_limited" | "model_not_found" | "network" | "unavailable" | "provider_error" | "server" | null
  http_status: number | null
  detail: string | null
  model: string
  url: string
  ms: number
}

/** Guruhning dars rejasi elementi */
export interface PlanItem {
  id: string
  position: number
  title: string
  content: string
  source: "manual" | "pdf" | "docx" | "txt"
  file_name: string | null
  updated_at: string
}

/** Fayldan ajratilgan matn (hech narsa saqlanmaydi) */
export interface PlanExtract {
  file_name: string
  source: "pdf" | "docx" | "txt"
  text: string
  lessons: { title: string; content: string }[]
}

/** Dars audiosi holati (backend `lesson_audio` moduli) */
export interface AudioItem {
  position: number
  status: "none" | "queued" | "processing" | "ready" | "failed"
  audio_id: string | null
  duration_ms: number | null
  /** llm_key | llm_limit | llm_busy | llm_other | tts_down | tts_failed | internal */
  error: string | null
  chars: number
  too_long: boolean
  empty: boolean
}

export interface AudioOverview {
  max_chars: number
  daily_limit: number
  used_today: number
  ai_ready: boolean
  tts_ready: boolean
  items: AudioItem[]
}

export interface AudioWord {
  w: string
  lang: VoiceLang
  /** boshlanish / tugash, millisekund */
  s: number
  e: number
  /** raqam bo'lsa — qanday o'qilishi */
  num?: boolean
  say?: string
}

export type AudioSentence = { p: number; s: number; e: number; words: AudioWord[] } | { p: number; code: string }

export interface AudioDetail {
  id: string
  group_id: string
  duration_ms: number
  sentences: AudioSentence[]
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
  /** Guruh o'tadigan tuman (filial) */
  district: string | null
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

export type CaseStatus = "pending_approval" | "awaiting_reply" | "reply_review" | "closed" | "rejected"
export type CaseSeverity = "low" | "medium" | "high"
export type CaseReason = "illness" | "family" | "transport" | "work" | "lost_interest" | "other" | "unknown"

/** GET /api/agent/cases — davomat nazoratchisi ishlari (backend `CaseRow`) */
export interface AgentCase {
  id: string
  status: CaseStatus
  student_id: string
  student_name: string
  group_name: string
  course_name: string
  parent_name: string
  parent_phone: string
  absent_count: number
  language: Lang
  draft_text: string
  ai_written: boolean
  sent_at: string | null
  parent_reply: string | null
  replied_at: string | null
  reason: string | null
  reason_kind: CaseReason | null
  return_date: string | null
  severity: CaseSeverity | null
  suggested_reply: string | null
  closed_note: string | null
  delivery: string | null
  created_at: string
}

/** GET /api/auth/sessions — panelga kirgan qurilma (backend `SessionRow`) */
export interface AuthSession {
  id: string
  os: string
  browser: string
  kind: "desktop" | "mobile" | "tablet"
  ip: string
  created_at: string
  last_seen_at: string
  active: boolean
  ended_reason: "logout" | "revoked" | "replaced" | "password" | "expired" | null
  current: boolean
}

/** GET /api/auth/deletion */
export interface DeletionStatus {
  deletion_at: string | null
  owner_phone: string | null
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
  /** "faq" yoki javob berayotgan provayder (anthropic, gemini, groq...) */
  provider: string
  chat_key: { label: string; provider: string } | null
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

/** Dars audiosi ovozlari (backend `domain::voices`) */
export type VoiceLang = "uz" | "en" | "ru" | "tr" | "ko"
/** Kursda o'rgatiladigan til */
export type StudyLang = Exclude<VoiceLang, "uz">
export interface TtsVoice {
  id: string
  lang: VoiceLang
  gender: "female" | "male"
  tags: string[]
}
export interface VoiceSettings {
  catalog: TtsVoice[]
  selected: Record<VoiceLang, string>
  defaults: Record<VoiceLang, string>
}

/** Telegram yuboruvchi akkaunt (backend `modules/telegram.rs`) */
export type TelegramState = "disconnected" | "wait_phone" | "wait_code" | "wait_password" | "ready" | "error"
export interface TelegramStatus {
  online: boolean
  state: TelegramState
  pending: boolean
  account: { name: string; username: string | null; phone: string } | null
  password_hint: string | null
  error: "phone_invalid" | "phone_banned" | "code_invalid" | "code_expired" | "password_invalid" | "flood" | "unsupported" | "other" | null
  retry_after_secs: number | null
}

// ── To'lovlar (backend `modules/payments.rs` DTO'lari bilan bir xil) ──
export type PayMethod = "cash" | "card" | "transfer"

export interface BillingBalance {
  charged: number
  paid: number
  debt: number
  overdue: number
  advance: number
  days_overdue: number
}

export interface BillingPeriod {
  enrollment_id: string
  group_id: string
  group_name: string
  period_no: number
  period_start: string
  amount: number
  paid: number
  due: number
  overdue: boolean
}

export interface BillingFee {
  group_id: string
  group_name: string
  course_name: string
  status: string
  monthly_fee: number | null
  billing_start: string | null
}

export interface BillingPayment {
  id: string
  amount: number
  paid_at: string
  method: PayMethod
  note: string | null
  created_by_name: string
  created_at: string
  voided_at: string | null
  void_reason: string | null
}

export interface Billing {
  balance: BillingBalance
  grace_days: number
  period_days: number
  fees: BillingFee[]
  periods: BillingPeriod[]
  payments: BillingPayment[]
}

export interface RemindResult {
  confirmed: boolean
  students: number
  messages: number
  skipped_no_parent: number
  skipped_recent: number
  cooldown_days: number
  telegram_enabled: boolean
  sample: { lang: Lang; student_name: string; text: string }[]
}

export interface Debtor {
  student_id: string
  full_name: string
  phone: string | null
  debt: number
  overdue: number
  days_overdue: number
  groups: string[]
}
