import type { AttendanceStatus, GroupStatus, Relation, Role } from "@/lib/api"

export const ROLE_LABEL: Record<Role, string> = {
  owner: "Owner",
  admin: "Admin",
  manager: "Manager",
  teacher: "O'qituvchi",
  student: "O'quvchi",
}

export const RELATION_LABEL: Record<Relation, string> = {
  mother: "Ona",
  father: "Ota",
  guardian: "Vasiy",
  parent: "Ota-ona",
}

export const GROUP_STATUS_LABEL: Record<GroupStatus, string> = {
  draft: "Qoralama",
  active: "Faol",
  finished: "Tugagan",
  cancelled: "Bekor qilingan",
}

export const ATTENDANCE_LABEL: Record<AttendanceStatus, string> = {
  present: "Keldi",
  absent: "Kelmadi",
  late: "Kechikdi",
  excused: "Sababli",
}

export const WEEK_DAYS = [
  { value: 1, short: "Du", long: "Dushanba" },
  { value: 2, short: "Se", long: "Seshanba" },
  { value: 3, short: "Ch", long: "Chorshanba" },
  { value: 4, short: "Pa", long: "Payshanba" },
  { value: 5, short: "Ju", long: "Juma" },
  { value: 6, short: "Sh", long: "Shanba" },
  { value: 7, short: "Ya", long: "Yakshanba" },
]

export const weekDaysText = (days: number[]) =>
  days.map((d) => WEEK_DAYS.find((w) => w.value === d)?.short ?? d).join(", ")

export const hhmm = (t: string) => t.slice(0, 5)

const MONTHS = ["yan", "fev", "mar", "apr", "may", "iyun", "iyul", "avg", "sen", "okt", "noy", "dek"]
export function date(d: string) {
  const [y, m, day] = d.slice(0, 10).split("-").map(Number)
  return `${day}-${MONTHS[m - 1]}, ${y}`
}

export function dateTime(d: string) {
  const dt = new Date(d)
  const pad = (n: number) => String(n).padStart(2, "0")
  const local = `${dt.getFullYear()}-${pad(dt.getMonth() + 1)}-${pad(dt.getDate())}`
  return `${date(local)} ${pad(dt.getHours())}:${pad(dt.getMinutes())}`
}

export const money = (n: number) => new Intl.NumberFormat("uz-UZ").format(n) + " so'm"
