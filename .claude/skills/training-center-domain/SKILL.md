---
name: training-center-domain
description: IT Park o'quv markazi biznes qoidalari — rollar ierarxiyasi, kurs/guruh/dars modeli, yo'qlama va ota-ona nazorati. Yangi funksiya qo'shishdan, ruxsatlarni o'zgartirishdan yoki DB sxemasiga tegishdan oldin o'qing.
---

# O'quv markazi: domen qoidalari

Bu loyihadagi har qanday o'zgarish shu qoidalarga mos bo'lishi kerak. Qoida o'zgarsa — shu faylni ham yangilang.

## Odamlar va rollar

- Hamma bitta `persons` jadvalida: `owner`, `admin`, `manager`, `teacher`, `student`. Farq faqat `role`.
- **Owner yagona**: tizimda faqat bitta faol owner. Kafolatlar: `persons_single_owner` unique indeksi (baza),
  `Role::can_create` hech kimga owner yaratishga ruxsat bermaydi, owner'ni nofaol qilish yoki o'chirish taqiqlangan,
  bootstrap parallel ishga tushishda unique xatoni yutib yuboradi.
- **Default owner**: bazada owner bo'lmasa API start'da `OWNER_LOGIN`/`OWNER_PASSWORD` (default `owner`/`owner12345`)
  bilan `must_change_password = true` holda yaratiladi. Login javobidagi JWT'da `pwc: true` bo'ladi va
  `AuthUser` extractor `/api/auth/me` va `/api/auth/credentials` dan boshqa hamma joyda
  `403 password_change_required` qaytaradi. `POST /auth/credentials` yangi login (default'dan farqli)
  va parolni o'rnatadi, `pwc`siz yangi token beradi. Frontend: `/account` sahifasi, `_app` redirect.
- Kirish: **login (username) yoki telefon** + parol. Login `^[a-z0-9_.]{3,32}$`, faqat raqam bo'lmasin;
  parol ≥ 8 belgi, harf + raqam, loginni o'z ichiga olmasin (`modules/auth.rs` ↔ `routes/_app/account.tsx`).
- Kim kimni qo'shadi (`Role::can_create`, frontendda `creatableRoles`):
  - owner → **faqat admin** (har admin — alohida biznes egasi; owner menejer/o'qituvchi yaratmaydi)
  - admin → manager, teacher, student
  - manager → **faqat student** (o'qituvchini faqat admin qo'shadi)
- Boshqarish (tahrirlash, nofaol, parolni tiklash, o'chirish — `Role::can_manage`): owner → hamma; admin → manager/teacher/student;
  manager → faqat student. O'chirish — **soft delete** (`deleted_at`), tarix saqlanadi.
- `STAFF` = owner, admin, manager. Kurs, guruh, xona, bayram, lid, xabarnomalar — faqat STAFF.
- Menejer: kurs yaratadi, guruh ochib **bitta** o'qituvchini biriktiradi (`groups.teacher_id` — bitta), guruhga **ko'p** o'quvchi qo'shadi.
  O'qituvchilar ro'yxatini ko'ra oladi (`GET /persons?role=teacher`), lekin boshqarmaydi.
- O'qituvchi faqat **o'z** guruhlari, darslari va o'quvchilarini ko'radi.

## Tenant (admin bo'yicha ajratish)

- Har bir **admin = alohida biznes egasi (tenant)**. `persons/courses/rooms/groups.tenant_id` = shu admin id'si;
  admin'ning o'zida `tenant_id = id`. Menejer/o'qituvchi/o'quvchi yaratuvchisining tenant'ini oladi.
  `NULL` = owner'ga tegishli (faqat owner ko'radi). Owner (`AuthUser::tenant == None`) hamma tenant'ni ko'radi.
- Admin faqat o'zi yaratgan menejer/o'qituvchi/o'quvchilarni ko'radi va boshqaradi; boshqa tenant yozuvi **404** (mavjudligi sezilmaydi).
- Qoida: tenant'li har bir so'rovda `($N::uuid IS NULL OR x.tenant_id = $N)` + `user.scope()`; id bo'yicha handler'larda
  `tenant::ensure_course/room/group/lesson/person` (`api/src/tenant.rs`). Yangi endpoint qo'shsangiz — shuni unutmang.
- Guruh yaratishda kurs, o'qituvchi, mas'ul menejer, xona va o'quvchilar — bir tenant'dan bo'lishi shart.
- Hozircha **ajratilmagan** (hamma STAFF uchun umumiy): lidlar (landing arizalari), bayramlar, chatbot FAQ, landing (public).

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

## Dars rejasi (`lesson_plan_items`)

- Guruhga tegishli ketma-ket darslar: `position` (1,2,3 — guruhdagi `lesson_no` bilan mos), `title` (≤120), `content` (≤50 000 belgi).
- Kim: guruhning **o'z o'qituvchisi** va tenant ichidagi owner/admin/menejer (o'quvchi va begona o'qituvchi — 403, boshqa tenant — 404).
- `PUT /groups/{id}/plan` rejani **to'liq almashtiradi** (tartib = dars raqami). `POST /groups/{id}/plan/extract` (multipart `file`,
  ≤10 MB) faqat matn ajratib qaytaradi, **hech narsa saqlamaydi**; fayl o'zi ham saqlanmaydi (faqat matn va fayl nomi).
- Formatlar mazmuniga qarab aniqlanadi: PDF (matn qatlami bor), Word `.docx`, `.txt`/`.md`. Eski `.doc` va skaner PDF o'qilmaydi (aniq xato).
  Sarlavha qatorlari ("1-dars", "Dars 2", "Lesson 3", "Урок 4") bo'yicha darslarga bo'linadi (`domain/doc_text.rs`).

## Yo'qlama

- Statuslar: `present` (keldi), `late` (kechikdi), `excused` (sababli), `absent` (kelmadi).
- Yo'qlamani **faqat o'qituvchi** belgilaydi: faqat o'z darsini va faqat **dars vaqtida** (boshlanishidan tugaganidan
  keyin 30 daqiqagacha — `ATTENDANCE_GRACE_MINUTES`, `modules/lessons.rs`). Oyna yopilgach qulflanadi.
- Owner/admin/menejer yo'qlamani faqat **ko'radi** — belgilay ham, tuzata ham olmaydi (PUT → 403).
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

## Tillar va captcha

- 3 til: uz (asosiy), ru, en. Panel tili — `persons.language` (POST /auth/language), ota-ona xabar tili —
  `parent_contacts.language` → `notification_jobs.language` → matn shabloni va TTS ovozi.
- Markaz nomi har tilda: `CENTER_NAME`, `CENTER_NAME_RU`, `CENTER_NAME_EN`.
- Captcha: `GET /api/captcha` → `{id, image}`; himoyalangan so'rovlar `captcha_id` + `captcha` yuboradi.
  Javob `captchas` jadvalida, tekshiruvda (to'g'ri/noto'g'ri) o'chiriladi. Xato kodi `"captcha"` → frontend yangisini oladi.
- Kurs nomi/tavsifi hozircha bitta tilda (kiritilgan tilda) saqlanadi — ko'p tilli kurs kontenti keyingi bosqich.

## Dars audiosi

- Dars matnini (reja elementi) o'qib beradi: o'zbekcha so'zlar o'zbek, inglizcha atamalar ingliz, ruscha ruscha ovozda — bitta mp3.
  O'qilayotgan so'z panelda belgilanadi, so'zni bosib o'tish, pauza, tezlik; to'xtagan joy faqat brauzerda (localStorage).
- Audio **bir marta** yaratiladi (`lesson_audio`, kalit — `(group_id, text_hash)`; matn o'zgarsa eskirgan, tartib o'zgarsa saqlanadi)
  va hamma tinglaydi: tinglashda LLM/TTS chaqirilmaydi. Boshqa guruhda bir xil matn bo'lsa nusxa olinadi (`reused`).
- Yaratish qo'lda ("Audio yaratish" / "Hammasi uchun"): chatbot kaliti matnni tahlil qiladi (qaysi ibora qaysi tilda), `tts/` servisi
  (edge-tts, `127.0.0.1:8090`) ovozlaydi. Limit: matn ≤ 20 000 belgi, kuniga 30 ta (markaz bo'yicha), bir vaqtda 1 ta.
- Raqam/tinish: raqam o'zbekcha gap ichida o'zbekcha, ingliz atamadan keyin (Python 3) inglizcha, `15-martda` — tartib son; kod bloklari o'qilmaydi.
- Ruxsat: yaratish — owner/admin/manager va guruh o'qituvchisi; tinglash — shular + faol o'quvchi (o'quvchi sahifasi hali yo'q).
- Fayl `AUDIO_DIR` da (API va `tts/` uchun bir xil papka); panel faylni Authorization bilan blob qilib yuklaydi.

## Keyingi bosqichlar (hali yo'q)

To'lovlar va qarzdorlar, o'qituvchi maoshi, filiallar (`branch_id`), ota-ona kabineti, imtihon/sertifikat.
Ularni qo'shganda shu faylga bo'lim qo'shing.
