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

/** Backend'dagi Role::can_create bilan bir xil */
export function creatableRoles(r?: Role): Role[] {
  switch (r) {
    case "owner":
      return ["admin", "manager", "teacher"]
    case "admin":
      return ["manager", "teacher"]
    case "manager":
      return ["teacher"]
    default:
      return []
  }
}

const RANK: Record<Role, number> = { student: 0, teacher: 1, manager: 2, admin: 3, owner: 4 }

/** Backend'dagi Role::can_manage bilan bir xil: pastga tranzitiv, owner'ga hech kim tegmaydi */
export function canManage(actor: Role | undefined, target: Role): boolean {
  return !!actor && RANK[actor] > RANK[target] && target !== "owner" && RANK[actor] >= RANK.manager
}

/** Xodimlar sahifasidagi tablar: shu rol boshqara oladigan xodim rollari */
export function manageableStaffRoles(r?: Role): Role[] {
  return (["admin", "manager", "teacher"] as Role[]).filter((x) => canManage(r, x))
}

/** Xodimlar ro'yxati sahifasida ochiq turgan tab (URL'da rol bo'lmasa — default) */
export function staffTab(actor: Role | undefined, searchRole?: unknown): Role | undefined {
  const tabs = manageableStaffRoles(actor)
  return tabs.includes(searchRole as Role) ? (searchRole as Role) : tabs[0]
}
