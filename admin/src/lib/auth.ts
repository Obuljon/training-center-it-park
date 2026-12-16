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
