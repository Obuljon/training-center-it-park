# training-center-it-park

IT Park o'quv markazi uchun tizim: boshqaruv paneli, landing va ota-onalarga Telegram (matn + ovoz) xabarnomalari.
Foydalanuvchi bilan **o'zbek tilida** muloqot qiling; UI matnlari, xato xabarlari va izohlar ham o'zbekcha (lotin).

## Tuzilma

| Papka | Stack | Port |
|---|---|---|
| `backend/crates/api` | Rust, Axum 0.8, sqlx 0.8, PostgreSQL | 8080 |
| `backend/crates/notifier` | Rust, TDLib (`tdlib-rs`), TTS (Azure yoki lokal), ffmpeg | — |
| `tts/` | Python 3.10, FastAPI, edge-tts, ffmpeg — dars audiosi (ko'p tilli ovoz + so'z vaqtlari) | 8090 |
| `backend/migrations` | SQL migratsiyalar (API start'da avtomatik) | — |
| lokal PostgreSQL / Redis | ma'lumotlar / faqat limitlar (chat, login, LLM kunlik hisob) | 5432 / 6379 |
| `admin/` | React 19, Vite, TanStack Router (fayl asosida) + Query, **shadcn/ui**, Tailwind v4 | 5173 |
| `landing/` | Next.js 16 (App Router, ISR, `[lang]` marshrut), Tailwind v4 | 3000 |

## Skill'lar (.claude/skills)

- `training-center-domain` — biznes qoidalari (rollar, guruh/dars, yo'qlama, ota-ona nazorati). **Funksiya qo'shishdan oldin o'qing.**
- `rust-axum-backend` — backend konventsiyalari (endpoint, SQL, ruxsat, migratsiya).
- `telegram-notifier` — TDLib + TTS, login, diagnostika.
- `shadcn` — rasmiy shadcn/ui skill: komponent qoidalari (`FieldGroup`/`Field`, `ToggleGroup`, semantic ranglar...).
- `frontend-design` — dizayn yo'nalishi (landing uchun).
- `webapp-testing` — Playwright bilan UI tekshirish.

## Buyruqlar

```bash
./start.sh                                 # HAMMASI: baza + API + TTS + panel + landing (+ notifier); Ctrl+C — to'xtatish
./start.sh --no-tts                        # dars audiosi servisisiz (python/ffmpeg kerak emas)
cd tts && .venv/bin/python -m pytest       # TTS testlari
bash backend/scripts/setup-db.sh           # lokal PostgreSQL: alohida user + baza, DATABASE_URL ni yozadi
sudo systemctl start postgresql redis-server  # lokal PostgreSQL (majburiy) + Redis (ixtiyoriy). Docker YO'Q
cd backend && cp .env.example .env         # birinchi marta
cargo run -p api                           # API + migratsiyalar
cargo test -p api                          # unit testlar
bash scripts/smoke.sh                      # API end-to-end tekshiruv (bo'sh bazada)
bash backend/scripts/build-tdlib.sh        # eski tizimda (glibc < 2.38) TDLib'ni shu yerda yig'ish; ./start.sh o'zi topadi
cargo run -p notifier -- login             # Telegram akkauntga kirish (faqat TELEGRAM_ENABLED=true)
cargo run -p notifier -- run               # xabarnoma worker

cd admin && npm i && npm run dev           # panel (proxy: /api → :8080)
npm run build                              # tsc + vite build
npx shadcn@latest add <komponent>          # yangi shadcn komponent

cd landing && npm i && npm run dev
```

## Qoidalar

### Tillar (uz / ru / en) — MAJBURIY
- **Admin:** hech qanday matn komponentga qattiq yozilmaydi. Avval `admin/src/i18n/uz.ts` ga kalit qo'shing, so'ng
  `ru.ts` va `en.ts` ga — `Dict` tipi tufayli biror tilda kalit qolib ketsa `npm run build` xato beradi.
  Komponentda: `const t = useT()`, sana/pul uchun `useFmt()`.
- **(i) yordam:** har bir yangi forma maydoni, sozlama yoki muhim tugma uchun `help.<kalit>` ga **batafsil** matn yozing
  (nima qiladi, nimaga ta'sir qiladi, nimaga e'tibor berish kerak) va `LabelInfo` / `InfoHint` bilan ulang.
- **Backend:** xabarlar kodda o'zbekcha yoziladi va `crates/api/src/i18n.rs` dagi `MESSAGES` jadvaliga ru/en tarjimasi
  qo'shiladi (`all_messages_translated` testi tekshiradi). Til `Accept-Language` yoki `?lang=` dan olinadi.
- **Landing:** `landing/lib/i18n.ts` (uz/ru/en), sahifalar `app/[lang]/...` ichida, `proxy.ts` tilsiz manzilni yo'naltiradi.
- **Telegram xabarnomalari vaqtincha o'chiq** (`TELEGRAM_ENABLED=false`): notifier ishlamaydi, job'lar navbatda qoladi,
  yoqilganda 24 soatdan eskilari `expired`. Akkaunt paneldan ulanadi (Sozlamalar → Telegram akkaunt, `docs/telegram-account.md`) — terminal login qo'shmang.
- **Ota-onaga xabar** tili — `parent_contacts.language`; shablonlar `domain/messages.rs`, TTS ovozi shu tilga qarab.

### Ko'rinish
- Ranglar faqat semantic token'lar orqali (`bg-primary`, `text-muted-foreground`). Asosiy rang `<html data-accent>`
  bilan almashadi (`admin/src/index.css`), default — `green` (IT Park). Yangi rang qo'shish: CSS'ga light+dark blok,
  `ACCENTS`/`ACCENT_SWATCH` (`theme-provider.tsx`) va 3 ta lug'atdagi `appearance.colors`.
- Landing — doim IT Park yashili (`--color-brand-*`), faqat yorug'/qorong'i rejim.

### Xavfsizlik
- Login, login/parolni yangilash va landing ariza formasi **captcha** bilan (`modules/captcha.rs`, bir martalik, 5 daqiqa).
  Captcha parol tekshiruvidan OLDIN tekshiriladi. Yangi ommaviy forma qo'shsangiz — captcha ham qo'shing.

- Admin panelda UI faqat `src/components/ui` (shadcn) komponentlaridan yig'iladi; yangi komponent kerak bo'lsa `npx shadcn@latest add`.
  shadcn skill'idagi qoidalar majburiy: forma → `FieldGroup` + `Field`, 2–7 variant → `ToggleGroup`, `space-y-*` yo'q (`flex flex-col gap-*`), rang — faqat semantic token.
- Yangi route: `admin/src/routes/_app/...` (himoyalangan layout). `routeTree.gen.ts` avtomatik yaratiladi — qo'lda tahrirlamang.
- API tiplari `admin/src/lib/api.ts` da backend DTO'lari bilan bir xil saqlanadi.
- Rollar ierarxiyasi ikki joyda: `backend/crates/api/src/auth/mod.rs` (`Role::can_create`) va `admin/src/lib/auth.ts` (`creatableRoles`) — birga o'zgartiring.
- Yangi endpoint qo'shganda: default owner `pwc` token bilan faqat `/api/auth/me` va `/api/auth/credentials` ga kira oladi (`auth/mod.rs`, `ALLOWED_BEFORE_PASSWORD_CHANGE`).
- `/api/public/*` hech qachon shaxsiy ma'lumot (o'quvchi, telefon, ota-ona) qaytarmaydi.
- DB sxemasi faqat yangi migratsiya fayli orqali o'zgaradi.
- O'zgarishdan keyin: `cargo test -p api`, `cd admin && npm run build`.
