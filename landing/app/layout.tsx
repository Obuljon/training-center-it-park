import type { Metadata } from "next"
import Link from "next/link"
import "./globals.css"

export const metadata: Metadata = {
  title: "IT Park o'quv markazi — dasturlash kurslari",
  description: "Frontend, backend va boshqa IT kurslar. Amaliy darslar, tajribali o'qituvchilar, ota-onalar uchun davomat nazorati.",
}

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="uz">
      <body>
        <header className="sticky top-0 z-10 border-b border-black/5 bg-white/80 backdrop-blur">
          <nav className="mx-auto flex max-w-6xl items-center justify-between px-6 py-4">
            <Link href="/" className="text-lg font-bold">
              IT Park <span className="text-brand">o'quv markazi</span>
            </Link>
            <div className="flex items-center gap-6 text-sm">
              <Link href="/#kurslar" className="hover:text-brand">Kurslar</Link>
              <Link href="/#ustozlar" className="hover:text-brand">Ustozlar</Link>
              <Link href="/#ariza" className="rounded-full bg-brand px-4 py-2 font-medium text-white hover:bg-brand-dark">
                Kursga yozilish
              </Link>
            </div>
          </nav>
        </header>
        {children}
        <footer className="mt-24 border-t border-black/5">
          <div className="mx-auto flex max-w-6xl flex-wrap justify-between gap-4 px-6 py-8 text-sm text-black/60">
            <span>© {new Date().getFullYear()} IT Park o'quv markazi</span>
            <span>Xonqa, Xorazm viloyati</span>
          </div>
        </footer>
      </body>
    </html>
  )
}
