#!/usr/bin/env bash
# Loyihaning git tarixini mantiqiy commit'lar bilan shakllantiradi (bir marta ishga tushiring).
# Commit'lar sizning `git config user.name / user.email` nomingizdan yoziladi.
#
#   bash git-history.sh
#   gh repo create Obuljon/training-center-it-park --private --source=. --push   # ixtiyoriy
set -euo pipefail
cd "$(dirname "$0")"

# Ba'zi muharrirlar bo'sh .git papka yaratib qo'yadi — haqiqiy repozitoriy bo'lmasa olib tashlaymiz
if [ -d .git ] && [ ! -f .git/HEAD ] && [ -z "$(ls -A .git)" ]; then
  rmdir .git
fi
if [ -e .git ]; then
  echo "Bu papkada allaqachon git repozitoriy bor — to'xtatildi." >&2
  exit 1
fi
if ! git config user.name >/dev/null || ! git config user.email >/dev/null; then
  echo "Avval git identifikatsiyasini sozlang:" >&2
  echo '  git config --global user.name "Ismingiz"' >&2
  echo '  git config --global user.email "email@example.com"' >&2
  exit 1
fi

# Eski versiyadan qolgan landing fayllari (yangi tuzilma: landing/app/[lang]/)
rm -rf landing/app/page.tsx landing/app/layout.tsx landing/app/courses

# Claude Code fayllari hali ko'chirilmagan bo'lsa — avval joyiga qo'yamiz
if [ -d claude-setup ]; then
  mkdir -p .claude .vscode
  cp -r claude-setup/skills .claude/
  cp claude-setup/mcp.json .mcp.json
  cp claude-setup/vscode-extensions.json .vscode/extensions.json
  rm -rf claude-setup setup-claude.sh
fi
chmod +x start.sh backend/scripts/*.sh backend/scripts/*.py 2>/dev/null || true

git init -q -b main

commit() {
  local msg="$1"; shift
  git add -- "$@"
  if git diff --cached --quiet; then return; fi
  git commit -q -m "$msg"
  echo "✓ $(git log -1 --format='%h %s')"
}

A=backend/crates/api/src
M=$A/modules

commit "chore: loyiha tuzilmasi, README va lokal PostgreSQL

- monorepo: backend (Rust), admin (React), landing (Next.js)
- docker-compose: PostgreSQL 16
- .gitignore: target, node_modules, .env, logs va TDLib sessiyasi" \
  README.md .gitignore docker-compose.yml

commit "feat(db): boshlang'ich sxema

persons (bitta jadval, role bilan), parent_contacts, courses, course_modules,
rooms, holidays, groups, enrollments, lessons, attendance, leads,
notification_jobs (outbox) va audit_log" \
  backend/migrations

commit "feat(api): Axum skeleti, auth va rollar ierarxiyasi

- JWT + argon2, AuthUser extractor
- owner → admin → manager → teacher/student: Role::can_create
- login yoki telefon bilan kirish; 5 belgili rasm captcha (bir martalik, 5 daqiqa)
- 3 til (uz/ru/en): Accept-Language bo'yicha barcha xabarlar tarjimasi
- yagona owner (unique indeks; o'chirib/nofaol qilib bo'lmaydi)
- default owner (owner / owner12345) birinchi ishga tushishda yaratiladi;
  birinchi kirishda login va parolni yangilamaguncha API yopiq
  (pwc token, 403 password_change_required, POST /auth/credentials)
- yagona AppError (o'zbekcha xabarlar), .env konfiguratsiya, migratsiyalar avtomatik" \
  backend/Cargo.toml backend/Cargo.lock backend/.env.example backend/rustfmt.toml \
  backend/crates/api/Cargo.toml $A/main.rs $A/config.rs $A/error.rs $A/state.rs $A/i18n.rs \
  $A/auth $M/mod.rs $M/auth.rs $M/persons.rs $M/audit.rs $M/captcha.rs

commit "feat(api): kurslar (dastur modullari bilan), xonalar va bayramlar" \
  $M/courses.rs $M/rooms.rs

commit "feat(api): guruhlar va dars jadvalini avtomatik yaratish

- start: hafta kunlari bo'yicha darslar, bayramlar tashlab ketiladi
  (tushgan dars oxiriga suriladi)
- o'qituvchi yoki xona bandligini tekshirish (409 + to'qnashuvlar ro'yxati)
- guruhga o'quvchi qo'shish, sig'im nazorati" \
  $A/domain/mod.rs $A/domain/schedule.rs $M/groups.rs

commit "feat(api): yo'qlama va ota-ona nazorati

- o'quvchi + ota-onalar (telefon, Telegram username) bitta tranzaksiyada
- o'qituvchi faqat dars kuni belgilaydi, manager tuzatadi (audit)
- 'kelmadi' → notification_jobs navbatiga xabar ota-onaning tilida (uz/ru/en); tuzatilsa bekor qilinadi
- NOTIFY_DELAY_MINUTES: xatoni tuzatish uchun vaqt" \
  $A/domain/messages.rs $M/students.rs $M/lessons.rs $M/notifications.rs

commit "feat(api): landing uchun public API, lidlar, statistika va fon vazifalari

- /api/public: kurslar, yaqin guruhlar va bo'sh joylar, o'qituvchilar, ariza
- spam himoyasi: honeypot + telefon bo'yicha limit
- lidni o'quvchiga aylantirish
- har 10 daqiqada: o'tgan darslar completed, tugagan guruhlar finished" \
  $M/public.rs $M/leads.rs $M/stats.rs $A/jobs.rs

commit "feat(notifier): ota-onaga Telegram orqali matn va ovozli xabar

- TDLib (tdlib-rs): user-akkaunt nomidan, botga /start shart emas
- qabul qiluvchi: keshlangan user_id → username → telefon (importContacts)
- TTS: Azure (uz/ru/en ovozlari) yoki lokal buyruq + ffmpeg → OGG/Opus voice note; ovoz ota-ona tiliga qarab
- MessageSendSucceeded tasdig'ini kutish, eksponensial qayta urinish
- buyruqlar: login | run | tts | send-test" \
  backend/crates/notifier backend/scripts/mms_tts.py

commit "test(api): end-to-end smoke test skripti" \
  backend/scripts/smoke.sh

commit "chore(db): lokal PostgreSQL uchun setup-db.sh

- loyiha uchun alohida foydalanuvchi va baza (tasodifiy parol)
- superuser: sudo -u postgres yoki parol bilan
- DATABASE_URL ni backend/.env ga yozadi, ulanishni tekshiradi; qayta ishga tushirish xavfsiz" \
  backend/scripts/setup-db.sh

commit "feat(admin): Vite + TanStack Router + shadcn/ui asosi

- shadcn komponentlari (new-york, neutral), Tailwind v4, dark mode
- login (login yoki telefon) + captcha, himoyalangan layout, rollarga qarab sidebar
- 3 til (uz/ru/en, typed lug'at), har bir maydon yonida batafsil (i) yordam tugmasi
- ko'rinish: yorug'/qorong'i/tizim rejimi va 10 ta asosiy rang (default — IT Park yashili)
- \"Hisobni sozlash\": default owner birinchi kirishda login/parolni yangilaydi
- axios + TanStack Query, API tiplari" \
  admin/package.json admin/package-lock.json admin/components.json admin/index.html \
  admin/vite.config.ts admin/tsconfig.json admin/tsconfig.app.json admin/tsconfig.node.json \
  admin/.gitignore admin/.oxlintrc.json admin/.prettierrc admin/.env.example admin/public \
  admin/src/components/ui admin/src/hooks admin/src/lib admin/src/index.css admin/src/main.tsx \
  admin/src/routeTree.gen.ts admin/src/routes/__root.tsx admin/src/routes/_app.tsx admin/src/routes/login.tsx admin/src/routes/_app/account.tsx \
  admin/src/components/app-sidebar.tsx admin/src/components/page.tsx admin/src/components/theme-provider.tsx \
  admin/src/i18n admin/src/components/info-hint.tsx admin/src/components/appearance-menu.tsx admin/src/components/captcha-field.tsx

commit "feat(admin): o'quvchilar va 'Ota-ona nazorati' bo'limi

- yangi o'quvchi formasi: ota-ona, telefon, Telegram username,
  matn/ovozli xabar sozlamasi (react-hook-form + zod)
- o'quvchi sahifasi: ota-onalarni tahrirlash, guruhlar, davomat tarixi" \
  admin/src/components/parents-fields.tsx admin/src/routes/_app/students

commit "feat(admin): kurslar, guruhlar va yo'qlama sahifalari

- kurs muharriri: dastur modullari, landingda ko'rsatish
- guruh ochish, o'quvchi biriktirish, start berish, darsni bekor qilish
- o'qituvchi uchun bugungi darslar va yo'qlama (ToggleGroup)" \
  admin/src/routes/_app/courses.tsx admin/src/routes/_app/groups admin/src/routes/_app/attendance

commit "feat(admin): bosh sahifa, arizalar, ota-ona xabarlari, xodimlar va sozlamalar" \
  admin/src/routes/_app/index.tsx admin/src/routes/_app/leads.tsx admin/src/routes/_app/notifications.tsx \
  admin/src/routes/_app/staff.tsx admin/src/routes/_app/settings.tsx

commit "feat(landing): Next.js landing — kurslar, dastur, yaqin guruhlar va ariza

- IT Park yashil dizayni, yorug'/qorong'i rejim
- 3 til: /uz /ru /en (proxy.ts — cookie yoki Accept-Language bo'yicha yo'naltirish)
- ISR (5 daqiqa), SEO metadata, hreflang
- ariza formasi: captcha + honeypot" \
  landing

commit "chore(claude): CLAUDE.md, Claude Code skill'lari va shadcn MCP

- rasmiy shadcn skill, frontend-design, webapp-testing
- loyihaga xos: training-center-domain, rust-axum-backend, telegram-notifier" \
  CLAUDE.md .claude .mcp.json .vscode

commit "chore: start.sh — butun tizimni bitta buyruq bilan ishga tushirish

- talablar va band portlarni tekshirish, .env ni tasodifiy JWT_SECRET bilan yaratish
- PostgreSQL: Docker yoki lokal; ulanish xato bo'lsa setup-db.sh ni taklif qiladi
- npm install va cargo build avtomatik
- API /health ni kutib, panel va landing'ni ishga tushirish; notifier sozlangan bo'lsa
- rangli loglar + ./logs, Ctrl+C yoki bitta xizmat yiqilsa hammasini to'xtatish" \
  start.sh

# Skript o'zi tarixga kirmaydi
rm -f git-history.sh
# Qolgan hamma narsa (agar bo'lsa)
git add -A
git diff --cached --quiet || git commit -q -m "chore: qolgan fayllar"
echo
echo "Tayyor: $(git rev-list --count HEAD) ta commit. Ko'rish: git log --oneline"
echo "GitHub'ga: gh repo create Obuljon/training-center-it-park --private --source=. --push"
