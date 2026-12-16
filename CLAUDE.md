# training-center-it-park

IT Park o'quv markazi uchun tizim: boshqaruv paneli, landing va ota-onalarga Telegram (matn + ovoz) xabarnomalari.
Foydalanuvchi bilan **o'zbek tilida** muloqot qiling; UI matnlari, xato xabarlari va izohlar ham o'zbekcha (lotin).

## Tuzilma

| Papka | Stack | Port |
|---|---|---|
| `backend/crates/api` | Rust, Axum 0.8, sqlx 0.8, PostgreSQL | 8080 |
| `backend/crates/notifier` | Rust, TDLib (`tdlib-rs`), TTS (Azure yoki lokal), ffmpeg | — |
| `backend/migrations` | SQL migratsiyalar (API start'da avtomatik) | — |
| `admin/` | React 19, Vite, TanStack Router (fayl asosida) + Query, **shadcn/ui**, Tailwind v4 | 5173 |
| `landing/` | Next.js 16 (App Router, ISR), Tailwind v4 | 3000 |

## Skill'lar (.claude/skills)

- `training-center-domain` — biznes qoidalari (rollar, guruh/dars, yo'qlama, ota-ona nazorati). **Funksiya qo'shishdan oldin o'qing.**
- `rust-axum-backend` — backend konventsiyalari (endpoint, SQL, ruxsat, migratsiya).
- `telegram-notifier` — TDLib + TTS, login, diagnostika.
- `shadcn` — rasmiy shadcn/ui skill: komponent qoidalari (`FieldGroup`/`Field`, `ToggleGroup`, semantic ranglar...).
- `frontend-design` — dizayn yo'nalishi (landing uchun).
- `webapp-testing` — Playwright bilan UI tekshirish.

## Buyruqlar

```bash
docker compose up -d                       # PostgreSQL
cd backend && cp .env.example .env         # birinchi marta
cargo run -p api                           # API + migratsiyalar
cargo test -p api                          # unit testlar
bash scripts/smoke.sh                      # API end-to-end tekshiruv (bo'sh bazada)
cargo run -p notifier -- login             # Telegram akkauntga bir marta kirish
cargo run -p notifier -- run               # xabarnoma worker

cd admin && npm i && npm run dev           # panel (proxy: /api → :8080)
npm run build                              # tsc + vite build
npx shadcn@latest add <komponent>          # yangi shadcn komponent

cd landing && npm i && npm run dev
```

## Qoidalar

- Admin panelda UI faqat `src/components/ui` (shadcn) komponentlaridan yig'iladi; yangi komponent kerak bo'lsa `npx shadcn@latest add`.
  shadcn skill'idagi qoidalar majburiy: forma → `FieldGroup` + `Field`, 2–7 variant → `ToggleGroup`, `space-y-*` yo'q (`flex flex-col gap-*`), rang — faqat semantic token.
- Yangi route: `admin/src/routes/_app/...` (himoyalangan layout). `routeTree.gen.ts` avtomatik yaratiladi — qo'lda tahrirlamang.
- API tiplari `admin/src/lib/api.ts` da backend DTO'lari bilan bir xil saqlanadi.
- Rollar ierarxiyasi ikki joyda: `backend/crates/api/src/auth/mod.rs` (`Role::can_create`) va `admin/src/lib/auth.ts` (`creatableRoles`) — birga o'zgartiring.
- `/api/public/*` hech qachon shaxsiy ma'lumot (o'quvchi, telefon, ota-ona) qaytarmaydi.
- DB sxemasi faqat yangi migratsiya fayli orqali o'zgaradi.
- O'zgarishdan keyin: `cargo test -p api`, `cd admin && npm run build`.
