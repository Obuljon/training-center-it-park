# IT Park o'quv markazi — training-center-it-park

O'quv markazi uchun to'liq tizim:

- **Boshqaruv paneli** (shadcn/ui): owner → admin → manager → o'qituvchi → o'quvchi rollari, kurslar, guruhlar, avtomatik dars jadvali, yo'qlama, arizalar.
- **Ota-ona nazorati**: o'quvchi qo'shilganda ota-onaning telefoni va Telegram username'i kiritiladi. O'quvchi darsga kelmasa, ota-onaga **matnli va ovozli** xabar avtomatik yuboriladi (TDLib orqali, xuddi odam yozgandek).
- **Landing**: o'qishga kirmoqchi bo'lganlar kurslar, dastur, yaqin guruhlar va bo'sh joylarni ko'radi va ariza qoldiradi.

```
landing (Next.js) ──┐                    ┌── admin (React + shadcn/ui)
  /api/public/*     │                    │   /api/* (JWT)
                    └──► api (Rust/Axum) ◄┘
                            │  PostgreSQL
                            ▼
                   notification_jobs (navbat)
                            │
                    notifier (TDLib + TTS) ──► ota-onaning Telegram'i: matn + ovoz
```

## Tez boshlash

Talablar: Rust (stable), Node 20+, Docker (yoki PostgreSQL 16), ffmpeg.

```bash
# 1. Baza
docker compose up -d

# 2. API
cd backend
cp .env.example .env
cargo run -p api              # http://localhost:8080, migratsiyalar avtomatik, owner yaratiladi

# 3. Panel
cd ../admin
npm install
npm run dev                   # http://localhost:5173  (login: OWNER_PHONE / OWNER_PASSWORD)

# 4. Landing
cd ../landing
npm install
npm run dev                   # http://localhost:3000
```

## Ota-onaga Telegram xabarlari (notifier)

```bash
sudo apt install -y libc++1 libc++abi1 ffmpeg   # TDLib va ovoz uchun
cd backend
# .env: TG_API_ID, TG_API_HASH (my.telegram.org), TTS_PROVIDER
cargo run -p notifier -- login                   # markaz raqami + Telegram'dan kelgan kod (bir marta)
cargo run -p notifier -- tts "Sinov matni"       # ./data/voice/test.ogg — ovozni tekshirish
cargo run -p notifier -- send-test @username     # bitta test xabar
cargo run --release -p notifier -- run           # doimiy ishlaydi
```

Birinchi build TDLib'ni (~50 MB) avtomatik yuklab oladi.

**Ovoz (TTS)**:
- `TTS_PROVIDER=azure` — Azure Speech, o'zbek ovozlari `uz-UZ-MadinaNeural` / `uz-UZ-SardorNeural` (production uchun tavsiya).
- `TTS_PROVIDER=command` + `scripts/mms_tts.py` — lokal, bepul (Meta MMS, notijorat litsenziya).
- `TTS_PROVIDER=none` — faqat matn.

> Markaz uchun alohida Telegram raqam oling. Notanish odamlarga ko'p yozish akkauntni cheklatishi mumkin, batafsil: `.claude/skills/telegram-notifier/SKILL.md`.

## Qanday ishlaydi

1. Manager kurs yaratadi (dastur, narx, darslar soni) va guruh ochadi: o'qituvchi, xona, hafta kunlari, vaqt.
2. O'quvchilarni qo'shadi; har biriga **Ota-ona nazorati** bo'limida telefon va Telegram kiritiladi.
3. **Start** bosilganda darslar avtomatik yaratiladi. Bayram kunlari tashlab ketiladi, o'qituvchi yoki xona bandligi tekshiriladi.
4. O'qituvchi dars kuni yo'qlama qiladi. "Kelmadi" deb belgilanganlar uchun `NOTIFY_DELAY_MINUTES` dan keyin ota-onaga xabar ketadi. Shu orada xato tuzatilsa, xabar bekor bo'ladi.
5. "Ota-ona xabarlari" sahifasida har bir xabarning holati ko'rinadi va xato bo'lganini qayta yuborish mumkin.

## Claude Code

Loyiha Claude Code uchun tayyorlangan: `CLAUDE.md` va `.claude/skills/` (shadcn rasmiy skill, frontend-design, webapp-testing, hamda loyihaga xos domen, backend va notifier skill'lari). `.mcp.json` da shadcn MCP server ulangan.

## Keyingi bosqichlar

To'lovlar va qarzdorlar, o'qituvchi maoshi, filiallar, ota-ona va o'quvchi kabineti, imtihon va sertifikat.
