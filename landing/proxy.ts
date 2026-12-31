import { NextResponse, type NextRequest } from "next/server"

const LANGS = ["uz", "ru", "en"]

/** Tilsiz manzil (/, /courses/x) → /{til}/... : avval cookie, keyin Accept-Language, default uz */
function pickLang(req: NextRequest) {
  const cookie = req.cookies.get("lang")?.value
  if (cookie && LANGS.includes(cookie)) return cookie
  const header = req.headers.get("accept-language") ?? ""
  for (const part of header.split(",")) {
    const code = part.split(";")[0].trim().slice(0, 2).toLowerCase()
    if (LANGS.includes(code)) return code
  }
  return "uz"
}

export function proxy(req: NextRequest) {
  const { pathname } = req.nextUrl
  if (LANGS.some((l) => pathname === `/${l}` || pathname.startsWith(`/${l}/`))) return
  req.nextUrl.pathname = `/${pickLang(req)}${pathname === "/" ? "" : pathname}`
  return NextResponse.redirect(req.nextUrl)
}

export const config = {
  // _next, /api (Rust backend'ga rewrite) va fayllar (favicon.ico, rasm) bundan mustasno
  matcher: ["/((?!_next|api|.*\\..*).*)"],
}
