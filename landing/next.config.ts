import type { NextConfig } from "next"

const config: NextConfig = {
  // Brauzerdan /api/... so'rovlari Rust backend'ga o'tadi (ariza formasi uchun)
  async rewrites() {
    return [{ source: "/api/:path*", destination: `${process.env.API_URL ?? "http://localhost:8080"}/api/:path*` }]
  },
}
export default config
