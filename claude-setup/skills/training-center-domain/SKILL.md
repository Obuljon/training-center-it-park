---
name: training-center-domain
description: IT Park o'quv markazi biznes qoidalari — rollar ierarxiyasi, kurs/guruh/dars modeli, yo'qlama va ota-ona nazorati. Yangi funksiya qo'shishdan, ruxsatlarni o'zgartirishdan yoki DB sxemasiga tegishdan oldin o'qing.
---

# O'quv markazi: domen qoidalari

Bu loyihadagi har qanday o'zgarish shu qoidalarga mos bo'lishi kerak. Qoida o'zgarsa — shu faylni ham yangilang.

## Odamlar va rollar

- Hamma bitta `persons` jadvalida: `owner`, `admin`, `manager`, `teacher`, `student`. Farq faqat `role`.
- Kim kimni qo'shadi (`Role::can_create`, frontendda `creatableRoles`):
  - owner → admin, manager, teacher, student
  - admin → manager, teacher, student
  - manager → teacher, student
- Tahrirlash/o'chirish ham shu ierarxiya bo'yicha. O'chirish — **soft delete** (`deleted_at`), tarix saqlanadi.
- `STAFF` = owner, admin, manager. Kurs, guruh, xona, bayram, lid, xabarnomalar — faqat STAFF.
- O'qituvchi faqat **o'z** guruhlari, darslari va o'quvchilarini ko'radi.

## Kurs → Guruh → Dars

- **Kurs** (`courses`): yo'nalish — nomi, narxi (oylik, so'm), `total_lessons`, dastur (`course_modules`), `is_published` (landingda ko'rinishi).
- **Guruh** (`groups`): kursning aniq oqimi — o'qituvchi, xona, `start_date`, `week_days` (1=Du … 7=Ya), `start_time`/`end_time`, `total_lessons`, `capacity`.
  - Holatlar: `draft → active → finished` (yoki `cancelled`).
  - Jadval maydonlarini faqat `draft` holatida o'zgartirish mumkin.
- **Start** (`POST /groups/:id/start`): `domain::schedule::generate_lesson_dates` dars sanalarini hisoblaydi:
  - `start_date` dan kunma-kun yuradi, `week_days` ga mos va `holidays` da bo'lmagan kunlar → dars.
  - `total_lessons` ga yetganda to'xtaydi ⇒ bayram tufayli tushgan dars oxiriga suriladi.
  - O'qituvchi yoki xona shu vaqtda boshqa guruhda band bo'lsa — 409 (to'qnashuv ro'yxati bilan).
  - Hammasi bitta transaction ichida.
- Fon vazifasi (`api/src/jobs.rs`, har 10 daqiqa): vaqti o'tgan darslar → `completed`; barcha darsi o'tgan guruh → `finished`.

## Yo'qlama

- Statuslar: `present` (keldi), `late` (kechikdi), `excused` (sababli), `absent` (kelmadi).
- O'qituvchi **faqat dars kuni** va faqat o'z darsini belgilaydi. Keyin qulflanadi.
- STAFF istalgan vaqtda tuzata oladi → `audit_log` ga yoziladi.
- Sana/vaqt hisoblari markaz vaqt zonasida (`APP_TIMEZONE`, default `Asia/Tashkent`) — `AppState::today()`.

## Ota-ona nazorati (eng muhim xususiyat)

- O'quvchi yaratilganda `parent_contacts` ga 0..N ota-ona: F.I.Sh., `relation` (mother/father/guardian), telefon, `telegram_username` (@siz, kichik harf), `notify_text`, `notify_voice`.
- Oqim:
  1. Yo'qlamada `absent` → har bir faol ota-ona uchun `notification_jobs` ga yozuv (`UNIQUE(parent_contact_id, lesson_id)` — dublikat yo'q).
  2. `send_after = now() + NOTIFY_DELAY_MINUTES` — o'qituvchi xatoni tuzatishga ulgursin.
  3. Shu orada `present`/`late`/`excused` ga o'zgartirilsa — `pending` xabar `cancelled` bo'ladi.
  4. Faqat **bugungi** dars uchun xabar yaratiladi (matnda "bugun" deyiladi).
  5. `notifier` worker navbatni o'qiydi va TDLib orqali **matn** va/yoki **ovozli** (TTS) xabar yuboradi.
- Xabar matni: `api/src/domain/messages.rs` — ovoz chiqarib o'qishga qulay (emoji yo'q), o'zbek lotin.

## Landing va lidlar

- `/api/public/*` — auth yo'q. **Hech qachon** o'quvchilar, telefonlar, ota-ona ma'lumotlarini qaytarmang.
- Ariza → `leads` (`new → contacted → trial → enrolled/rejected`). `convert` lidni o'quvchiga aylantiradi.
- Spam himoyasi: honeypot maydon `website` + bitta raqamdan 10 daqiqada ≤3 ariza.

## Keyingi bosqichlar (hali yo'q)

To'lovlar va qarzdorlar, o'qituvchi maoshi, filiallar (`branch_id`), ota-ona kabineti, imtihon/sertifikat.
Ularni qo'shganda shu faylga bo'lim qo'shing.
