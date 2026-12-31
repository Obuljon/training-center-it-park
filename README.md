# IT Park o'quv markazi — training-center-it-park

O'quv markazi uchun to'liq tizim:

- **Boshqaruv paneli** (shadcn/ui): owner → admin → manager → o'qituvchi → o'quvchi rollari, kurslar, guruhlar, avtomatik dars jadvali, yo'qlama, arizalar.
- **Ota-ona nazorati**: o'quvchi qo'shilganda ota-onaning telefoni va Telegram username'i kiritiladi. O'quvchi darsga kelmasa, ota-onaga **matnli va ovozli** xabar avtomatik yuboriladi (TDLib orqali, xuddi odam yozgandek).
- **Landing**: o'qishga kirmoqchi bo'lganlar kurslar, dastur, yaqin guruhlar va bo'sh joylarni ko'radi va ariza qoldiradi (IT Park yashil dizayni).
- **3 til — o'zbekcha, ruscha, inglizcha**: panel, landing (`/uz`, `/ru`, `/en`), server xabarlari va ota-onaga boradigan xabarlar (har bir ota-ona o'z tilida).
- **(i) tugmalari**: panelda har bir maydon va sozlama yonida — bosilganda u aynan nima qilishi batafsil tushuntiriladi.
- **Ko'rinish**: yorug' / qorong'i / tizim rejimi va 10 ta asosiy rang (yashil, ko'k, moviy, sariq, pushti, malla, qizil, binafsha, to'q sariq, kulrang).
- **Captcha**: kirish, parolni yangilash va ariza formasida 5 belgili rasm (bir martalik — parolni terib ko'rishdan himoya).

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

Talablar: Rust (stable), Node 20+, **lokal PostgreSQL 16**, lokal Redis (ixtiyoriy), ffmpeg. Docker ishlatilmaydi.

```bash
# Ubuntu / Debian
sudo apt install -y postgresql redis-server
sudo systemctl enable --now postgresql redis-server
bash backend/scripts/setup-db.sh     # loyiha uchun alohida foydalanuvchi + baza, backend/.env ga DATABASE_URL
redis-cli ping                       # PONG
```

- **PostgreSQL** — majburiy. Barcha ma'lumotlar, xabarnomalar navbati (`notification_jobs`) va captcha shu yerda.
- **Redis** — ixtiyoriy (`REDIS_URL`, default `redis://127.0.0.1:6379`). Faqat limitlar uchun: chatbot (IP va suhbat
  bo'yicha daqiqasiga `CHAT_RATE_LIMIT`), panelga kirish (IP + login bo'yicha 5 daqiqada 10 urinish) va chatbot'ning
  kunlik LLM hisoblagichi. Redis'da saqlangani uchun API qayta ishga tushsa ham limitlar nollanmaydi.
  Redis ishlamasa API to'xtamaydi: limitlar API xotirasiga o'tadi va log'da bir marta ogohlantirish chiqadi.

### Bitta buyruq bilan

```bash
./start.sh                 # baza + API + panel + landing (+ notifier, agar sozlangan bo'lsa)
./start.sh --no-landing    # landing'siz
./start.sh --release       # Rust release rejimida
```

Skript o'zi: talablarni va band portlarni tekshiradi, `backend/.env` ni (tasodifiy `JWT_SECRET` bilan) yaratadi,
lokal PostgreSQL ishlayotganini tekshiradi (ishlamasa — `sudo systemctl start postgresql` ko'rsatmasi bilan to'xtaydi),
Redis'ni tekshiradi (topilmasa faqat ogohlantiradi), `npm install` va `cargo build` qiladi,
API tayyor bo'lishini kutadi, so'ng panel va landing'ni ishga tushiradi. Hamma loglar terminalda rangli prefiks bilan
va `./logs/*.log` da. **Ctrl+C** — hammasi birga to'xtaydi; xizmatlardan biri yiqilsa, qolganlari ham to'xtatiladi.

**Lokal PostgreSQL'da `password authentication failed` chiqsa** — `start.sh` buni o'zi aniqlab, loyiha uchun alohida
foydalanuvchi va baza yaratishni taklif qiladi. Qo'lda: `bash backend/scripts/setup-db.sh` (`sudo -u postgres` orqali
yoki superuser paroli so'raladi; `backend/.env` dagi `DATABASE_URL` avtomatik yangilanadi, qayta ishga tushirish xavfsiz).

| Xizmat | Manzil |
|---|---|
| API | http://localhost:8080 |
| Boshqaruv paneli | http://localhost:5173 |
| Landing | http://localhost:3000 |

### Qo'lda (alohida-alohida)

```bash
# 1. Baza (bir marta): lokal PostgreSQL + Redis ishlab turgan bo'lsin
sudo systemctl start postgresql redis-server
bash backend/scripts/setup-db.sh

# 2. API
cd backend
cp .env.example .env
cargo run -p api              # http://localhost:8080, migratsiyalar avtomatik, owner yaratiladi

# 3. Panel
cd ../admin
npm install
npm run dev                   # http://localhost:5173

# 4. Landing
cd ../landing
npm install
npm run dev                   # http://localhost:3000
```

## Birinchi kirish (default owner)

Tizimda **faqat bitta owner** bo'ladi (baza darajasida kafolatlangan; uni o'chirib yoki nofaol qilib bo'lmaydi).
API birinchi marta ishga tushganda bazada owner bo'lmasa, avtomatik yaratiladi:

| Login | Parol |
|---|---|
| `owner` | `owner12345` |

(`.env` dagi `OWNER_LOGIN` / `OWNER_PASSWORD` bilan o'zgartirish mumkin.)

Shu ma'lumotlar bilan kirganingizda panel **faqat "Hisobni sozlash" sahifasini** ochadi: yangi login, parol
(kamida 8 belgi, harf + raqam), ism va telefonni kiritmaguningizcha boshqa bo'limlar va API yopiq
(`403 password_change_required`). Keyin login **yoki** telefon raqam bilan kirasiz. Parolni keyinroq
"Profil va parol" sahifasidan o'zgartirish mumkin.

## Ota-onaga Telegram xabarlari (notifier)

> **Hozircha o'chiq** (`TELEGRAM_ENABLED=false`, default). `start.sh` notifier'ni yig'maydi ham, ishga ham
> tushirmaydi; `notifier` binary'si ham darhol chiqib ketadi. Yo'qlama xabarlarni navbatga yozaveradi —
> panelning "Ota-ona xabarlari" sahifasida ko'rinadi. Yoqilganda 24 soatdan eski xabarlar yuborilmaydi
> (`expired`). Yuboruvchi akkaunt keyinroq admin panelidan ulanadi — reja: `docs/telegram-account.md`.
> Quyidagi buyruqlar faqat `TELEGRAM_ENABLED=true` bo'lganda ishlaydi.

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

## Landing va chatbot

Landing (`landing/`, Next.js) uch tilda: `/uz`, `/ru`, `/en`. Matnlar `landing/content/{uz,ru,en}.ts` da,
IT Park haqidagi faktlar va ularning manbalari `landing/content/SOURCES.md` da. Kurslar, guruhlar, o'qituvchilar,
raqamlar va FAQ API'dan olinadi (sahifa 5 daqiqada bir yangilanadi).

`landing/.env.local` (namuna: `landing/.env.example`):

| O'zgaruvchi | Nima uchun |
|---|---|
| `API_URL` | Backend manzili (default `http://localhost:8080`) |
| `SITE_URL` | Saytning ommaviy manzili: canonical, hreflang, sitemap, OpenGraph uchun (masalan `https://edu.example.uz`) |

Footer'dagi manzil, telefon va ijtimoiy tarmoqlar **faqat** `backend/.env` dagi `CENTER_*` dan olinadi
(`CENTER_ADDRESS`, `CENTER_ADDRESS_RU`, `CENTER_ADDRESS_EN`, `CENTER_PHONE`, `CENTER_EMAIL`, `CENTER_TELEGRAM`,
`CENTER_INSTAGRAM`, `CENTER_MAP_URL`). Bo'sh bo'lsa, ko'rsatilmaydi.

### Chatbot

Landing'ning o'ng pastki burchagidagi yordamchi. Ikki rejimda ishlaydi:

- **FAQ (default, kalitsiz)** — javoblar FAQ, kurslar va guruhlar ma'lumotidan. Hech qanday tashqi xizmat kerak emas.
- **Claude (LLM)** — erkin savollarga ham javob beradi, lekin faqat markazning ochiq ma'lumotlariga tayanadi.

LLM'ni yoqish (`backend/.env`, keyin API'ni qayta ishga tushiring):

```bash
CHAT_PROVIDER=anthropic
ANTHROPIC_API_KEY=sk-ant-...        # console.anthropic.com → API keys
CHAT_MODEL=claude-opus-5-5          # arzonroq variant: claude-haiku-5-5
CHAT_DAILY_LIMIT=500                # kuniga LLM so'rovlari; tugasa — avtomatik FAQ rejimi
CHAT_RATE_LIMIT=10                  # bitta IP / suhbatdan daqiqasiga xabar
```

Kalit yo'q bo'lsa, LLM xato bersa yoki kunlik limit tugasa, chat o'zi FAQ rejimiga o'tadi. Bugungi sarf,
suhbatlar, chat orqali kelgan arizalar va FAQ tahriri — admin panelda **Chatbot** sahifasida.

Maxfiylik: mehmon IP manzili bazaga yozilmaydi, telefon raqamlar suhbat matnida `[telefon]` bilan yashiriladi,
suhbatlar 30 kundan keyin o'chiriladi. Bitta xabar ≤ 1000 belgi, tarix ≤ 20 xabar.

### Landing testi (Playwright)

API va landing ishlab turganda:

```bash
pip install playwright && playwright install chromium   # bir marta
python landing/tests/e2e_landing.py --out ./screens     # tizimdagi Chrome uchun: --chrome
```

3 til, chat (tez savol, Esc, sessionStorage), chat orqali ariza (captcha javobi test uchun bazadan) va
light/dark × desktop/375px skrinshotlar.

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
