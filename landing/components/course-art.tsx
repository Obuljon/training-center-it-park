import type { Course } from "@/lib/api"

export type ArtKind = "design" | "backend" | "frontend" | "english" | "video" | "smm" | "computer" | "generic"

/** Kurs nomidan (uz/ru/en so'zlar bo'yicha) mavzuni aniqlaydi */
export function artKind(name: string): ArtKind {
  const n = name.toLowerCase()
  if (/dizayn|дизайн|design|figma|photoshop/.test(n)) return "design"
  if (/backend|bekend|python|fastapi|django|sql|node|java\b|golang|rust|бэкенд/.test(n)) return "backend"
  if (/frontend|front-end|react|html|css|veb|web|фронтенд/.test(n)) return "frontend"
  if (/ingliz|english|англ|ielts|toefl|til\b/.test(n)) return "english"
  if (/video|montaj|premiere|монтаж|after effects/.test(n)) return "video"
  if (/smm|marketing|digital|target|маркетинг/.test(n)) return "smm"
  if (/kompyuter|computer|savodxon|компьют|excel|word/.test(n)) return "computer"
  return "generic"
}

const S = { stroke: "currentColor", strokeWidth: 2.4, fill: "none", strokeLinecap: "round", strokeLinejoin: "round" } as const

function Design() {
  return (
    <g>
      <circle cx="250" cy="150" r="74" fill="#ff6b9d" opacity="0.55" />
      <circle cx="320" cy="200" r="74" fill="#ffd166" opacity="0.55" />
      <circle cx="270" cy="240" r="74" fill="#4cc9f0" opacity="0.55" />
      <path d="M90 330 C 150 220, 210 380, 300 300 S 380 330, 380 330" {...S} />
      <path d="M90 330 L150 270 M300 300 L340 250" {...S} opacity="0.5" strokeDasharray="4 7" />
      {[[90, 330], [300, 300], [380, 330]].map(([x, y]) => (
        <rect key={x} x={x - 6} y={y - 6} width="12" height="12" rx="2" fill="white" stroke="currentColor" strokeWidth="2" />
      ))}
      <path d="M150 90 l22 10 -10 24 -24 -10z M162 124 l-8 30" {...S} />
    </g>
  )
}

function Backend() {
  const rows = ["01101001 00110101", "10010110 11001010", "01011100 00101101", "11100010 10110011", "00111001 01100110", "10101010 11010001", "01001101 10011100", "11010110 00100111"]
  return (
    <g fontFamily="ui-monospace, monospace" fontSize="21" fill="currentColor">
      {rows.map((r, i) => (
        <text key={i} x="60" y={96 + i * 34} opacity={i % 3 === 0 ? 0.95 : 0.45} letterSpacing="3">
          {r}
        </text>
      ))}
      <text x="270" y="150" fontSize="64" fontWeight="700" opacity="0.9">{"{ }"}</text>
      <text x="250" y="330" fontSize="52" fontWeight="700" opacity="0.8">{"</>"}</text>
    </g>
  )
}

function Frontend() {
  return (
    <g>
      <rect x="70" y="100" width="300" height="230" rx="14" {...S} />
      <path d="M70 140 H370" {...S} />
      {[92, 114, 136].map((x) => (
        <circle key={x} cx={x} cy="120" r="5" fill="currentColor" />
      ))}
      <rect x="92" y="162" width="120" height="70" rx="8" {...S} opacity="0.8" />
      <rect x="226" y="162" width="122" height="30" rx="8" {...S} opacity="0.8" />
      <rect x="226" y="204" width="122" height="28" rx="8" {...S} opacity="0.5" />
      <path d="M92 254 H348 M92 276 H300 M92 298 H240" {...S} opacity="0.55" />
      <path d="M300 250 l0 54 14 -14 12 24 10 -5 -12 -24 20 -2z" fill="currentColor" stroke="white" strokeWidth="2" />
    </g>
  )
}

/** Britaniya bayrog'i (soddalashtirilgan) + "Aa" va gap pufagi */
function English() {
  return (
    <g>
      <g transform="rotate(-8 215 190)">
        <rect x="70" y="100" width="290" height="190" rx="10" fill="#1d3f9a" opacity="0.8" />
        <path d="M70 100 L360 290 M360 100 L70 290" stroke="white" strokeWidth="26" opacity="0.9" />
        <path d="M70 100 L360 290 M360 100 L70 290" stroke="#d62839" strokeWidth="9" />
        <path d="M215 100 V290 M70 195 H360" stroke="white" strokeWidth="44" />
        <path d="M215 100 V290 M70 195 H360" stroke="#d62839" strokeWidth="24" />
      </g>
      <rect x="250" y="260" width="130" height="86" rx="18" fill="white" opacity="0.92" />
      <path d="M280 346 l-6 24 28 -24z" fill="white" opacity="0.92" />
      <text x="272" y="318" fontSize="46" fontWeight="800" fill="#1d3f9a" fontFamily="system-ui, sans-serif">Aa</text>
    </g>
  )
}

function Video() {
  return (
    <g>
      <rect x="70" y="110" width="300" height="170" rx="12" {...S} />
      {Array.from({ length: 7 }, (_, i) => (
        <g key={i}>
          <rect x={86 + i * 41} y="120" width="14" height="10" rx="2" fill="currentColor" opacity="0.7" />
          <rect x={86 + i * 41} y="260" width="14" height="10" rx="2" fill="currentColor" opacity="0.7" />
        </g>
      ))}
      <circle cx="220" cy="195" r="42" fill="currentColor" opacity="0.2" />
      <path d="M208 172 L248 195 L208 218z" fill="currentColor" />
      <path d="M70 330 H370" {...S} opacity="0.5" />
      <path d="M70 330 H210" {...S} strokeWidth="5" />
      <path d="M210 316 V344" {...S} />
    </g>
  )
}

function Smm() {
  return (
    <g>
      <rect x="80" y="110" width="150" height="62" rx="18" {...S} />
      <rect x="170" y="196" width="170" height="62" rx="18" fill="currentColor" opacity="0.25" stroke="currentColor" strokeWidth="2.4" />
      <rect x="90" y="282" width="140" height="56" rx="18" {...S} opacity="0.7" />
      <path d="M300 120 c-14 -24 -50 -4 -30 24 l30 30 30 -30 c20 -28 -16 -48 -30 -24z" fill="#ff6b9d" opacity="0.85" transform="translate(14 -10)" />
      <text x="262" y="330" fontSize="56" fontWeight="700" fill="currentColor" opacity="0.85" fontFamily="system-ui, sans-serif">@</text>
      <path d="M100 140 H190 M100 156 H160 M186 226 H320 M186 240 H290" {...S} opacity="0.55" />
    </g>
  )
}

function Computer() {
  return (
    <g>
      <rect x="90" y="100" width="260" height="170" rx="12" {...S} />
      <rect x="110" y="120" width="120" height="76" rx="6" {...S} opacity="0.7" />
      <path d="M250 130 H330 M250 150 H310 M250 170 H326 M110 216 H330 M110 236 H260" {...S} opacity="0.55" />
      <path d="M190 270 V300 M150 300 H290" {...S} />
      {Array.from({ length: 3 }, (_, r) =>
        Array.from({ length: 8 }, (_, c) => (
          <rect key={`${r}-${c}`} x={90 + c * 33} y={322 + r * 22} width="26" height="16" rx="3" fill="currentColor" opacity={0.3 + ((r + c) % 3) * 0.15} />
        )),
      )}
    </g>
  )
}

function Generic() {
  return (
    <g>
      {[40, 80, 120, 160].map((r) => (
        <circle key={r} cx="260" cy="230" r={r} {...S} opacity={0.7 - r / 300} strokeDasharray={r % 80 === 0 ? "6 10" : undefined} />
      ))}
      <circle cx="260" cy="230" r="14" fill="currentColor" />
    </g>
  )
}

const ART: Record<ArtKind, () => React.JSX.Element> = { design: Design, backend: Backend, frontend: Frontend, english: English, video: Video, smm: Smm, computer: Computer, generic: Generic }

/**
 * Kurs kartasi orqa foni. Admin `image_url` bergan bo'lsa — o'sha rasm; bo'lmasa kurs nomiga qarab
 * mavzuli rasm (dizayn — ijod, backend — raqamlar, ingliz tili — bayroq...) avtomatik chiziladi.
 * Matn o'qilishi uchun ustidan to'q qatlam qo'yiladi. Bezak: ekran o'qigichlardan yashirin.
 */
export function CourseArt({ course }: { course: Pick<Course, "name" | "image_url"> }) {
  const Art = ART[artKind(course.name)]
  return (
    <div aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden">
      {course.image_url ? (
        // eslint-disable-next-line @next/next/no-img-element
        <img src={course.image_url} alt="" loading="lazy" draggable={false} className="size-full object-cover" />
      ) : (
        <svg viewBox="0 0 440 440" preserveAspectRatio="xMaxYMax slice" className="absolute -right-6 -bottom-4 size-[115%] opacity-[0.34]">
          <Art />
        </svg>
      )}
      <div className={`absolute inset-0 bg-linear-to-b ${course.image_url ? "from-brand-950/55 to-brand-950/85" : "from-black/10 via-transparent to-black/35"}`} />
    </div>
  )
}
