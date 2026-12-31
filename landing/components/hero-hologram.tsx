/**
 * Hero orqasidagi gologramma: proyektor diskidan ko'tarilgan nur ichida aylanib turuvchi
 * bitirgan qalpoq, kitob, kod belgilari va atom. Faqat SVG + CSS (rasm fayli ham, JS ham yo'q),
 * bezak sifatida ekran o'qigichlardan yashirin; harakat kamaytirilganda statik qoladi.
 */
const GLOW = { filter: "drop-shadow(0 0 5px var(--color-brand-400)) drop-shadow(0 0 14px var(--color-brand-500))" }
const LINE = { stroke: "var(--color-brand-200)", strokeWidth: 2.2, fill: "none", strokeLinecap: "round", strokeLinejoin: "round" } as const

const DOTS = [
  [150, 500, 0], [210, 520, 1.4], [270, 505, 3.1], [330, 525, 0.8], [390, 508, 2.4], [450, 515, 4.2],
  [180, 490, 5.1], [300, 495, 2.9], [420, 495, 1.9], [240, 512, 4.8], [360, 500, 3.6], [330, 490, 5.9],
]

export function HeroHologram() {
  return (
    <div aria-hidden className="pointer-events-none absolute inset-y-0 right-[-12%] flex w-[88%] items-center justify-center opacity-45 sm:right-[-4%] sm:w-3/5 sm:opacity-70 lg:right-[17%] lg:w-[48%] lg:opacity-90">
      <div className="aspect-square w-full max-w-[40rem] animate-holo">
        <svg viewBox="0 0 600 600" className="size-full animate-flicker overflow-visible" style={GLOW}>
          <defs>
            <linearGradient id="holo-beam" x1="0" y1="1" x2="0" y2="0">
              <stop offset="0" stopColor="var(--color-brand-500)" stopOpacity="0.1" />
              <stop offset="1" stopColor="var(--color-brand-400)" stopOpacity="0" />
            </linearGradient>
            <pattern id="holo-lines" width="6" height="6" patternUnits="userSpaceOnUse">
              <rect width="6" height="1.4" fill="white" opacity="0.5" />
            </pattern>
            <clipPath id="holo-clip">
              <rect x="120" y="150" width="360" height="360" />
            </clipPath>
          </defs>

          {/* Proyektordan chiqayotgan nur */}
          <polygon points="150,535 450,535 410,160 190,160" fill="url(#holo-beam)" />
          <polygon points="150,535 450,535 410,160 190,160" fill="url(#holo-lines)" opacity="0.1" />

          {/* Disk: ikkita aylanuvchi halqa */}
          <ellipse cx="300" cy="540" rx="170" ry="30" {...LINE} opacity="0.9" />
          <g className="origin-[300px_540px] animate-orbit" style={{ transformBox: "fill-box" }}>
            <ellipse cx="300" cy="540" rx="210" ry="40" {...LINE} strokeDasharray="14 12" opacity="0.7" />
          </g>
          <ellipse cx="300" cy="540" rx="120" ry="20" {...LINE} opacity="0.6" />

          {/* Aylanuvchi orbitalar */}
          <g style={{ transformOrigin: "300px 330px" }} className="animate-orbit">
            <ellipse cx="300" cy="330" rx="250" ry="70" {...LINE} strokeDasharray="4 14" opacity="0.55" transform="rotate(-18 300 330)" />
            <circle cx="550" cy="330" r="6" fill="var(--color-brand-200)" transform="rotate(-18 300 330)" />
          </g>
          <g style={{ transformOrigin: "300px 330px" }} className="animate-orbit-rev">
            <ellipse cx="300" cy="330" rx="200" ry="55" {...LINE} strokeDasharray="2 10" opacity="0.5" transform="rotate(24 300 330)" />
            <circle cx="100" cy="330" r="5" fill="var(--color-brand-300)" transform="rotate(24 300 330)" />
          </g>

          <g className="animate-bob">
            {/* Bitiruvchi qalpog'i */}
            <path d="M300 170 L430 225 L300 280 L170 225 Z" {...LINE} />
            <path d="M300 170 L300 280 M170 225 L430 225" {...LINE} opacity="0.35" />
            <path d="M232 255 V312 Q300 350 368 312 V255" {...LINE} />
            <path d="M430 225 V300" {...LINE} />
            <circle cx="430" cy="308" r="7" {...LINE} />

            {/* Ochiq kitob */}
            <path d="M175 400 Q238 372 300 400 Q362 372 425 400 V470 Q362 442 300 470 Q238 442 175 470 Z" {...LINE} />
            <path d="M300 400 V470" {...LINE} />
            <path d="M200 415 Q238 402 276 416 M200 435 Q238 422 276 436 M324 416 Q362 402 400 415 M324 436 Q362 422 400 435" {...LINE} opacity="0.55" />
          </g>

          {/* Kod belgilari */}
          <g className="animate-bob" style={{ animationDelay: "-2s" }}>
            <text x="92" y="250" fill="none" stroke="var(--color-brand-200)" strokeWidth="1.6" fontFamily="ui-monospace, monospace" fontSize="46" fontWeight="700">
              {"</>"}
            </text>
          </g>
          <g className="animate-bob" style={{ animationDelay: "-4s" }}>
            <text x="456" y="400" fill="none" stroke="var(--color-brand-200)" strokeWidth="1.6" fontFamily="ui-monospace, monospace" fontSize="46" fontWeight="700">
              {"{ }"}
            </text>
          </g>

          {/* Atom */}
          <g className="animate-bob" style={{ animationDelay: "-1s" }} transform="translate(470 150)">
            <ellipse rx="38" ry="14" {...LINE} />
            <ellipse rx="38" ry="14" {...LINE} transform="rotate(60)" />
            <ellipse rx="38" ry="14" {...LINE} transform="rotate(120)" />
            <circle r="5" fill="var(--color-brand-200)" />
          </g>

          {/* Skanerlovchi chiziq */}
          <g clipPath="url(#holo-clip)">
            <rect x="120" y="150" width="360" height="4" fill="var(--color-brand-200)" opacity="0.85" className="animate-scan" />
          </g>

          {/* Yuqoriga ko'tarilayotgan zarralar */}
          {DOTS.map(([x, y, d]) => (
            <circle key={`${x}-${y}`} cx={x} cy={y} r="2.6" fill="var(--color-brand-200)" className="animate-rise" style={{ animationDelay: `${-d}s` }} />
          ))}
        </svg>
      </div>
    </div>
  )
}
