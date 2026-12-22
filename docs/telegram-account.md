# Telegram yuboruvchi akkauntni admin paneldan ulash — reja

> Holat: **amalga oshirilgan** (A variant). Panel: Sozlamalar → Telegram akkaunt. API: `modules/telegram.rs`,
> notifier: `crates/notifier/src/account.rs`, jadval: `telegram_auth` (migratsiya `20261222000001`).
> `TELEGRAM_ENABLED=false` bo'lsa notifier ishga tushmaydi va panel "xizmat ishlamayapti" deb ko'rsatadi;
> yo'qlama xabarlarni `notification_jobs` ga yozaveradi.
>
> Reja bilan farqlar: `LISTEN/NOTIFY` o'rniga notifier jadvalni har soniyada so'raydi (+ `heartbeat_at`:
> panel notifier tirikligini shundan biladi); `logout` endpoint ulanish bosqichida "Bekor qilish" vazifasini ham
> bajaradi (jarayonni yopib, sessiyani o'chiradi va TDLib klientini qaytadan yaratadi, notifier qayta ishga tushmaydi).
> Akkaunt butun tizim uchun bitta — uni har qanday owner/admin uzishi mumkin.

## Maqsad

Ota-onaga xabar yuboradigan markaz Telegram akkaunti **terminal orqali emas**, admin panelning
*Sozlamalar → Telegram akkaunt* bo'limidan ulanadi, uziladi va almashtiriladi.
Faqat `owner` va `admin` ko'radi va boshqaradi (backend `require(&[Owner, Admin])`).

## Foydalanuvchi oqimi

1. **Telefon** — admin markaz raqamini kiritadi (`+998…`), "Kod yuborish".
2. **Kod** — Telegram ilovasiga (yoki SMS) kelgan 5 xonali kod. Muddati o'tsa — "Qayta yuborish".
3. **2FA parol** — akkauntda ikki bosqichli tekshiruv yoqilgan bo'lsa (TDLib `WaitPassword`), parol so'raladi;
   parol eslatmasi (hint) ko'rsatiladi.
4. **Tayyor** — ulangan akkaunt: ism, @username, telefon (oxirgi 4 raqamdan boshqasi yashirin), ulangan sana.
5. **Uzish** — AlertDialog bilan tasdiqlash → TDLib `logOut`, sessiya papkasi tozalanadi.
   **Almashtirish** = uzish + 1-qadamdan qayta.

Har bir bosqichda xato matni 3 tilda (noto'g'ri kod, kod muddati o'tdi, juda ko'p urinish — Telegram
`FLOOD_WAIT` soniyalari bilan, noto'g'ri parol).

## API ↔ notifier aloqasi

TDLib klienti faqat **notifier** jarayonida yashaydi (bitta sessiya, bitta jarayon). API bilan ikkita variant:

| Variant | Qanday | Afzallik | Kamchilik |
|---|---|---|---|
| **A. `telegram_auth` jadvali** (tavsiya) | API holat/so'rovni jadvalga yozadi, notifier `LISTEN/NOTIFY` bilan o'qiydi va javobni shu jadvalga yozadi; panel holatni so'rab turadi (polling 1–2 s) | Yangi port/tarmoq yo'q; notifier qayta ishga tushsa holat yo'qolmaydi; bir nechta API nusxasi bilan ishlaydi | Biroz kechikish (polling) |
| B. Notifier'da ichki HTTP endpoint | Notifier `127.0.0.1:8090` da faqat localhost'dan qabul qiladi, API proxy qiladi | Sinxron, oddiy | Qo'shimcha port; notifier o'chiq bo'lsa API xato beradi; konteyner/serverga ajratilganda murakkab |

**A variant sxemasi (taxminiy):**

```sql
CREATE TABLE telegram_auth (
    id           SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),   -- yagona qator
    state        TEXT NOT NULL DEFAULT 'disconnected'
                 CHECK (state IN ('disconnected','wait_phone','wait_code','wait_password','ready','error')),
    request      TEXT,          -- 'send_phone' | 'send_code' | 'send_password' | 'logout' (bajarilgach NULL)
    payload      TEXT,          -- telefon/kod/parol — notifier o'qishi bilan DARHOL NULL qilinadi
    account_name TEXT, account_username TEXT, account_phone_masked TEXT,
    password_hint TEXT,
    error_code   TEXT, retry_after TIMESTAMPTZ,
    updated_by   UUID REFERENCES persons(id),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

- Kod va parol **hech qachon** logga, audit'ga yoki uzoq muddat bazaga yozilmaydi: notifier o'qigan zahoti
  `payload = NULL`. Audit'ga faqat "kim, qaysi bosqich, qachon".
- API endpoint'lari: `GET /api/telegram/account`, `POST /api/telegram/phone`, `POST /api/telegram/code`,
  `POST /api/telegram/password`, `POST /api/telegram/logout` — hammasi owner/admin, captcha shart emas
  (avtorizatsiyadan o'tgan), lekin Redis limiti bilan (masalan 5 urinish / 10 daqiqa).

## Sessiya qayerda saqlanadi

- TDLib sessiyasi — notifier serveridagi `TDLIB_DIR` (`./data/tdlib`), `.gitignore` da. Bazaga ko'chirilmaydi.
- Papka huquqi `0700`, faqat notifier foydalanuvchisi o'qiydi. Zaxira nusxasiga kiritilmaydi
  (sessiya o'g'irlansa akkaunt o'g'irlanadi) — yo'qolsa qayta ulanadi.
- `TG_API_ID` / `TG_API_HASH` — faqat `backend/.env` da (git'ga tushmaydi).

## TDLib eski tizimda (glibc < 2.38)

Tayyor `libtdjson` glibc 2.38+ va `libc++` talab qiladi. Ubuntu 22.04 kabi tizimda notifier
"GLIBC_2.38 not found" bilan ishga tushmaydi. `bash backend/scripts/build-tdlib.sh` TDLib 1.8.61 ni shu yerda
yig'adi (`backend/data/tdlib-build/`, sudo kerak emas, 20–40 daqiqa), `./start.sh` esa uni `local-tdlib` rejimida
ishlatadi. Kutubxona mos kelmasa notifier ishga tushirilmaydi (ogohlantirish chiqadi), qolgan tizim ishlayveradi.

## Yoqish tartibi

1. `TELEGRAM_ENABLED=true`, notifier "ulanmagan" holatida ishga tushadi va xabar yubormaydi.
2. Admin paneldan akkaunt ulanadi → `state = 'ready'` → worker navbatni o'qiy boshlaydi.
3. Ishga tushishda 24 soatdan eski `pending` xabarlar `expired` qilinadi (allaqachon amalga oshirilgan).

## Ochiq savollar

- Akkaunt uzilganda (Telegram tomonidan chiqarib yuborilsa) — owner'ga panelda ogohlantirish va email?
- Bir nechta filial — har biriga alohida akkaunt kerakmi?
