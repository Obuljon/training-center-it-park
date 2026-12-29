import type { Person, Role } from "@/lib/api"

const TOKEN = "tc_token"
const USER = "tc_user"
const DEVICE = "tc_device"

export const auth = {
  /** Shu brauzerning barqaror id'si: qayta kirish o'z sessiyasining o'rnini oladi (chiqishda o'chirilmaydi) */
  deviceId(): string {
    let id = localStorage.getItem(DEVICE)
    if (!id) {
      // randomUUID faqat https/localhost'da bor — oddiy http'da ham kirish ishlashi kerak
      id = "10000000-1000-4000-8000-100000000000".replace(/[018]/g, (c) =>
        (Number(c) ^ (crypto.getRandomValues(new Uint8Array(1))[0] & (15 >> (Number(c) / 4)))).toString(16),
      )
      localStorage.setItem(DEVICE, id)
    }
    return id
  },
  getToken: () => localStorage.getItem(TOKEN),
  getUser: (): Person | null => {
    const raw = localStorage.getItem(USER)
    return raw ? (JSON.parse(raw) as Person) : null
  },
  login(token: string, user: Person) {
    localStorage.setItem(TOKEN, token)
    localStorage.setItem(USER, JSON.stringify(user))
  },
  setUser(user: Person) {
    localStorage.setItem(USER, JSON.stringify(user))
  },
  logout() {
    localStorage.removeItem(TOKEN)
    localStorage.removeItem(USER)
  },
}

export const STAFF: Role[] = ["owner", "admin", "manager"]
export const isStaff = (r?: Role) => !!r && STAFF.includes(r)

/** Ish bo'limlari: o'quvchidan boshqa hamma */
const WORK: Role[] = [...STAFF, "teacher"]

/**
 * Manzilni qo'lda yozib kirishdan himoya (menyu bilan bir xil: app-sidebar.tsx). Haqiqiy ruxsatni backend tekshiradi.
 * `/staff`, `/admins` va `/agent` o'z `beforeLoad` tekshiruviga ega.
 */
const SECTION_ROLES: Record<string, Role[]> = {
  attendance: WORK,
  groups: WORK,
  students: WORK,
  teachers: STAFF,
  courses: STAFF,
  leads: STAFF,
  chatbot: STAFF,
  debtors: STAFF,
  cases: STAFF,
  notifications: STAFF,
  settings: STAFF,
}

export function canOpen(pathname: string, r?: Role): boolean {
  const roles = SECTION_ROLES[pathname.split("/")[1]]
  return !roles || (!!r && roles.includes(r))
}

/**
 * Backend'dagi Role::can_create bilan bir xil (xodim yaratish formasi uchun; o'quvchini hamma STAFF "O'quvchilar" sahifasidan qo'shadi):
 * owner → faqat admin; admin → menejer va o'qituvchi; menejer — xodim yaratmaydi.
 */
export function creatableRoles(r?: Role): Role[] {
  switch (r) {
    case "owner":
      return ["admin"]
    case "admin":
      return ["manager", "teacher"]
    default:
      return []
  }
}

/** Backend'dagi Role::can_manage bilan bir xil: owner → hamma; admin → menejer/o'qituvchi/o'quvchi; menejer → faqat o'quvchi */
export function canManage(actor: Role | undefined, target: Role): boolean {
  switch (actor) {
    case "owner":
      return target !== "owner"
    case "admin":
      return target === "manager" || target === "teacher" || target === "student"
    case "manager":
      return target === "student"
    default:
      return false
  }
}

/** Xodimlar sahifasidagi tablar: faqat menejer (adminlar va o'qituvchilar — alohida sahifalarda) */
export function manageableStaffRoles(r?: Role): Role[] {
  return (["manager"] as Role[]).filter((x) => canManage(r, x))
}

/** Xodimlar ro'yxati sahifasida ochiq turgan tab (URL'da rol bo'lmasa — default) */
export function staffTab(actor: Role | undefined, searchRole?: unknown): Role | undefined {
  const tabs = manageableStaffRoles(actor)
  return tabs.includes(searchRole as Role) ? (searchRole as Role) : tabs[0]
}
