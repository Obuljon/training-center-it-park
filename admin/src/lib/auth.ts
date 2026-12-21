import type { Person, Role } from "@/lib/api"

const TOKEN = "tc_token"
const USER = "tc_user"

export const auth = {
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

/** Xodimlar sahifasidagi tablar (adminlar — alohida "Adminlar" sahifasida): menejer va o'qituvchi */
export function manageableStaffRoles(r?: Role): Role[] {
  return (["manager", "teacher"] as Role[]).filter((x) => canManage(r, x))
}

/** Xodimlar ro'yxati sahifasida ochiq turgan tab (URL'da rol bo'lmasa — default) */
export function staffTab(actor: Role | undefined, searchRole?: unknown): Role | undefined {
  const tabs = manageableStaffRoles(actor)
  return tabs.includes(searchRole as Role) ? (searchRole as Role) : tabs[0]
}
