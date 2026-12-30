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
- **O'quvchi kirishi:** o'quvchiga admin/menejer login (yoki telefon) + vaqtinchalik parol beradi (yaratishda `username`/`password` yoki o'quvchi sahifasidagi «Kirish» tabi; `POST /persons/{id}/reset-password`). Birinchi kirishda parolni almashtiradi. O'quvchi panelda faqat **o'z bosh sahifasini** (jadval, davomat, guruhlar — `Dashboard::Student`) va profilini ko'radi; yo'qlama/guruhlar/o'quvchilar bo'limlari yopiq (backend `require` 403). Shuningdek o'z guruhlarining **tayyor dars audiolarini tinglaydi** (`GET /groups/{id}/plan/audio`, `/lesson-audio/{id}[/file]` — faqat guruhning faol o'quvchisi; yaratish faqat xodimlarda).
- Har yangi o'quvchiga (yaratish va lid konvertatsiyasi) login va vaqtinchalik parol **avtomatik** yaratiladi, javobda `credentials` bilan bir marta qaytadi. Logini yo'q eski o'quvchiga `reset-password` login ham yaratadi. «Darslarim» (`/my-lessons`, `GET /my/lessons`, `modules/my.rs`): faqat o'z guruhlari — dars vaqti, davomati, qoldirilganlar soni, dars rejasidagi mavzu matni. «Darsni ochish» → matnni o'qish, «O'qib ber» (`POST /my/groups/{id}/lessons/{no}/audio`): tayyor audio o'ynaladi, bo'lmasa navbatga qo'yiladi (faqat faol o'quvchi, kunlik limit umumiy, xatodan keyin 10 daqiqa kutish). Video darslar — keyingi bosqich.
- **O'qituvchi va o'quvchi — guruhdan ALOHIDA tizim:** ular o'z bo'limida (`/teachers`, `/students`) yaratiladi, ko'riladi, yangilanadi, o'chiriladi; yaratishda guruh so'ralmaydi (`POST /students` `group_id` olmaydi). Biriktirish — alohida qadam:
  o'quvchi → `POST /groups/{id}/students` (ko'p guruhga; o'quvchi sahifasi yoki guruh sahifasi); o'qituvchi → `PATCH /groups/{id} {teacher_id}` (faqat `draft` guruhda, bitta guruhda bitta o'qituvchi; menejer qiladi), o'qituvchi sahifasida uning guruhlari `GET /groups?teacher_id=`.
  Bir o'qituvchi ko'p guruhda dars beradi, bir o'quvchi ko'p kursda o'qiydi. Tugamagan guruhi bor o'qituvchini nofaol/o'chirib bo'lmaydi — avval guruhlarga boshqa o'qituvchi biriktiriladi.

## Email kod (ikki bosqichli kirish, `modules/two_factor.rs`)

- Xodimlar (`STAFF`) uchun majburiy (SMTP sozlangan bo'lsa): emailsiz xodim `403 email_required` oladi, faqat profil va `/auth/2fa*` ochiq. O'qituvchi/o'quvchi o'zi yoqadi.
- Yoqilgan akkauntda `/auth/login` token o'rniga `two_factor.challenge` qaytaradi; kod 6 xonali, 5 daqiqa, 5 urinish, bir martalik; 10 ta zaxira kod. Yangi endpoint token bermasin — sessiyani faqat `two_factor::open_session` ochadi.
- Tiklash: rahbar `DELETE /persons/{id}/two-factor` (`can_manage`, sessiyalar bekor bo'ladi); owner — serverda `api reset-2fa <login>`.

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

## AI agentlar (admin chati + qo'ng'iroqcha)

- Sahifa `/agent` (owner, admin): bitta chatda bir nechta agent almashtiriladi. Agent = `agents` qatori (nom, ko'rsatma, `api_key_id` — NULL bo'lsa "Chatbot uchun" kalit,
  `tools[]` — ruxsat etilgan vositalar). Har adminning o'z agentlari (≤ 12), birinchi ochilishda 4 tayyor agent yaratiladi (Umumiy yordamchi, Moliya, Qabul, Davomat nazoratchisi). Tayyorlar faqat agenti yo'q adminga beriladi; mavjud adminlar yangisini panelda o'zi yaratadi.
  CRUD: `/agents*`; panelda "Agentlar" oynasi (`agents-manager.tsx`).
- Ulanish: `POST /api/agent/ticket` (Bearer) → bir martalik 30 s bilet → `GET /api/agent/ws?ticket=…`. Token havolaga qo'yilmaydi.
  Foydalanuvchida bitta multipleks oqim: hamma ochiq oynalar bir xil hodisalarni oladi, har hodisada `conversation` va `agent`. Protokol — `modules/agent.rs` sarlavhasida.
  Panelda ulanish `AgentLinkProvider` (`lib/agent-link.tsx`, layout darajasida) — sahifa almashganda uzilmaydi.
- **Agent ishi fonda** (tokio task, `AgentHub.runs`): oyna yopilsa ham davom etadi; bir foydalanuvchida ≤ 3 ta, bir suhbatda 1 ta. Savol/tasdiq kutayotgani `pending` da saqlanadi
  (yangi oyna `sync` hodisasi yoki `GET /agent/conversations/{id}` orqali ko'radi).
- **Qo'ng'iroqcha** (`agent-bell.tsx`, hover-card): agent savol bersa (`ask`), tasdiq kutsa (`confirm`), tugatsa (`done`) yoki xato bo'lsa (`failed`) `agent_notifications` ga yoziladi.
  Ustiga olib borilsa — "agent nomi + nima demoqchi"; bosilsa `/agent?agent=…&conversation=…` ochiladi. Javob berilgach ask/confirm o'qilgan hisoblanadi; ochiq suhbat bildirishnomasi avtomatik o'qiladi.
- Agent sikli: LLM + vositalar (`llm::complete_tools`, OpenAI uslubidagi `chat/completions`; Gemini/Groq manzillari avtomatik moslanadi, Anthropic hali yo'q). Kunlik limit landing chatbot bilan umumiy.
- Vositalar mavjud REST handler'larni admin nomidan chaqiradi (ruxsat/tenant bir xil). O'qish vositalari darhol, yozuvchilar
  (`enroll_students`, `record_payment`) — adminning tasdig'idan keyin va `audit_log` ga `agent.tool` bilan yoziladi. `ask_user` — adminga savol (har agentda bor).
  Davomat vositalari (`get_attendance_summary`, `get_student_attendance`) faqat o'qiydi: yo'qlamani belgilash faqat o'qituvchida qoladi. Agent faqat o'z `tools` ro'yxatidagi vositani bajaradi (`exec_call` tekshiradi). O'chirish va sozlamalarni o'zgartirish vositasi yo'q.
  Yangi vosita: `tool_kind` + `all_tool_defs` + `run_tool` (+ yozuvchi bo'lsa `prepare_write`), `ALL_TOOLS`, panelda `agent.tools` matni va `AGENT_TOOLS`.
- Bazadan kelgan matn (ism, ariza izohi) ishonchsiz: tizim ko'rsatmasi LLM'ga unga bo'ysunmaslikni aytadi; admin ko'rsatmasi qoidalardan past turadi. Vosita natijasi 40 qator / 8000 belgigacha qisqartiriladi.
- Suhbatlar `agent_conversations` (agentga bog'langan) / `agent_messages` da; agent o'chirilsa suhbatlari ham o'chadi (faqat egasi ko'radi).

## Landing chatbot: qiziqishlarni yig'ish

- Chatbot (AI kalit bilan) suhbat davomida mehmondan bitta qisqa savol berib, qiziqishini o'zi aniqlaydi va `record_interest` vositasi bilan `chat_interests` ga yozadi
  (nima yozilishini AI o'zi hal qiladi: yo'nalish `topic`, katalogdagi kurs `course_slug`, `strength` 1–3, `level`, `goal`). Ism/telefon so'ralmaydi, faqat anonim `chat_sessions` ga bog'lanadi.
- Provayderlar: OpenAI uslubidagilar (Gemini, Groq, OpenAI...) — `reply_tools` (vositalar sikli, ≤ 3 aylanish), Anthropic — `tool_use` + natijani qaytarish. Vositasiz yo'l (FAQ yoki marker) qiziqish yozmaydi.
- Argumentlar `parse_interest` da tekshiriladi (noma'lum kurs tashlanadi, maydonlar oq ro'yxat/uzunlik bilan, telefon yashiriladi); javob boshiga 5, sessiya boshiga 30 ta chegara.
- Tuman (filial): guruhda `groups.district` (matn, ixtiyoriy; panelda guruh formasi/sahifasida). Chatbot guruhlarni tumani bilan ko'radi, mehmondan qulay tumanni so'raydi va `record_interest` ning `district` maydoniga yozadi (`chat_interests.district`). Bir kurs turli tumanlarda alohida guruh bo'lib ochiladi; tuman nomini hamma joyda bir xil yozing.
- Panel: Chatbot → "Qiziqishlar" (`GET /chat/interests?days=7|30|90`): kurs bo'yicha talab, kursi yo'q yo'nalishlar, maqsad/daraja. Kurs qatorlari tenant bo'yicha cheklangan.

## Dars audiosi

- Dars matnini (reja elementi) o'qib beradi: o'zbekcha so'zlar o'zbek, inglizcha atamalar ingliz, ruscha ruscha ovozda — bitta mp3.
  O'qilayotgan so'z panelda belgilanadi, so'zni bosib o'tish, pauza, tezlik; to'xtagan joy faqat brauzerda (localStorage).
- Audio **bir marta** yaratiladi (`lesson_audio`, kalit — `(group_id, text_hash)`; matn o'zgarsa eskirgan, tartib o'zgarsa saqlanadi)
  va hamma tinglaydi: tinglashda LLM/TTS chaqirilmaydi. Boshqa guruhda bir xil matn bo'lsa nusxa olinadi (`reused`).
- Ovoz: har admin (tenant) har til uchun ovozni Sozlamalar → "Dars ovozi" da tanlaydi (`tts_voices`, katalog — `domain/voices.rs`). Tanlov audio hash'iga qo'shiladi: ovoz almashsa eski audio eskiradi, standart ovozda hash o'zgarmaydi. Tinglab ko'rish — `POST /tts/voices/sample` (tts `/sample`).
- Yaratish qo'lda ("Audio yaratish" / "Hammasi uchun"): chatbot kaliti matnni tahlil qiladi (qaysi ibora qaysi tilda), `tts/` servisi
  (edge-tts, `127.0.0.1:8090`) ovozlaydi. Limit: matn ≤ 20 000 belgi, kuniga 30 ta (markaz bo'yicha), bir vaqtda 1 ta.
- Raqam/tinish: raqam o'zbekcha gap ichida o'zbekcha, ingliz atamadan keyin (Python 3) inglizcha, `15-martda` — tartib son; kod bloklari o'qilmaydi.
- Ruxsat: yaratish — owner/admin/manager va guruh o'qituvchisi; tinglash — shular + faol o'quvchi (o'quvchi sahifasi hali yo'q).
- `tts/` mp3 ni `AUDIO_DIR` ga yozadi (API bilan bir xil papka), API uni fayl omborining yopiq qismiga (`audio/<hash>.mp3`) ko'chiradi; panel faylni API orqali Authorization bilan blob qilib yuklaydi.

## Fayllar (`storage.rs`, `modules/files.rs`)

- Ombor: `STORAGE_DRIVER=local` (standart, `data/storage`) yoki `s3` (Cloudflare R2). Ochiq (suratlar) va yopiq (audio) joylar alohida.
- Surat yuklash: `POST /files/images?purpose=course|teacher` (STAFF, ≤5 MB, JPG/PNG/WEBP; JPEG qilib qayta yoziladi, EXIF o'chadi) → `/api/public/files/<uuid>.jpg`, forma uni `image_url`/`photo_url` ga saqlaydi.
- Ochiq suratga faqat xodim va kurs rasmi kiradi — **o'quvchi surati yoki hujjat bu yerga qo'yilmaydi**.
- Hali yo'q: Word/PDF saqlash, ishlatilmay qolgan suratlarni tozalash.

- **Til belgilari:** matnda `{en:...}` / `{ru:...}` bo'lsa AI tahlili ishlatilmaydi — belgilangan joy shu tilda, qolgani o'zbekcha o'qiladi (`domain/audio.rs`, `tts/textplan.py`); o'quvchiga belgisiz matn beriladi. «AI yordamchi» (`POST /groups/{id}/plan/assist`, `modules/lesson_assist.rs`) belgilarni markaz (tenant) kalitlari bilan qo'yadi; so'zlar o'zgargan javob rad etiladi.

- **Dars yozuvchi chat** (`modules/lesson_chat.rs`, `GET/POST /groups/{id}/plan/{position}/chat`): o'qituvchi matn ostida so'rov yozadi, AI faqat joriy dars nomi+matnini ko'radi va yangi matn qaytaradi (bazaga o'zi yozmaydi — o'qituvchi saqlaydi; panelda "Qaytarish"). Tarix `lesson_chat_messages` da har dars uchun; reja qayta saqlanganda darsga ergashadi (`moved`).

- **Til kurslari:** `courses.study_language` (en, ru, tr, ko yoki bo'sh) — chat va talaffuz yordamchisi shu tilni biladi (`domain/audio.rs::course_hint`). Audio tillari: uz, en, ru, tr, ko; koreys va kirill belgisiz ham yozuvidan taniladi, turkcha faqat `{tr:...}` yoki AI tahlili bilan. Turk/koreys gapida raqamni ovozning o'zi o'qiydi.

## To'lovlar (`modules/payments.rs`)

- Faqat owner/admin/manager (`STAFF`); o'qituvchi va o'quvchi ko'rmaydi. Alohida "kassir" roli yo'q.
- Oylik summa **har o'quvchi × guruh** uchun (`enrollments.monthly_fee`, butun so'm); `billing_start` — birinchi davr sanasi (narx birinchi marta qo'yilganda, bo'sh bo'lsa bugun).
- Davr — `billing_start` dan har **30 kun**. Davr boshlanganda summa `charges` ga yoziladi va **qotadi** (narx keyin o'zgarsa faqat keyingi davrlarga ta'sir qiladi). Yozish: `payments::accrue` (fon vazifasi `jobs.rs` + narx qo'yilganda + guruhdan chiqarishdan oldin + hisob ochilganda); `UNIQUE(enrollment_id, period_no)` takrorni to'sadi.
- Qoldiq SAQLANMAYDI: to'lovlar o'quvchining hamma guruhlari bo'yicha eng eski davrdan boshlab yopiladi (`payments::allocate`), ortig'i avans. Davr boshidan `GRACE_DAYS` (3) kun o'tib to'lanmagan summa — muddati o'tgan qarz (Qarzdorlar ro'yxati).
- To'lov yozuvi o'zgartirilmaydi va o'chirilmaydi: sabab bilan **bekor qilinadi** (`voided_*`), audit'ga yoziladi. Narxni olib tashlash (`null`/0) hisobni to'xtatadi va `billing_start` ni tozalaydi; guruhdan chiqqan o'quvchiga yangi davr yozilmaydi (boshlangan davr qarzi qoladi).
- Hali yo'q: ota-onaga to'lov eslatmasi, to'lovni to'xtatib turish (zamorozka), onlayn to'lov, AI agent.

## Davomat nazoratchisi (case'lar)

- `agent_cases` (migratsiya `20261227000001`): faol guruhda oxirgi `STREAK_MIN` (2) ta dars ketma-ket `absent` bo'lsa (sababli `excused` ketma-ketlikni uzadi) `modules/cases.rs::scan` ish ochadi. Skaner `jobs.rs` da ish vaqtida (08–20) har 10 daqiqada, shuningdek panelda "Hozir tekshirish" (`POST /agent/cases/run`). Bir o'quvchi-guruhga bitta ochiq case; yopilgan/rad etilgandan keyin 7 kun qayta ochilmaydi.
- Holatlar: `pending_approval` → (menejer yuboradi) `awaiting_reply` → (ota-ona javobi kiritiladi, LLM tahlil qiladi) `reply_review` → (menejer javob yuboradi) `closed`; `pending_approval` → `rejected`.
- **Menejer tasdig'isiz ota-onaga hech narsa ketmaydi**: xabar tasdiqlangach `notification_jobs` (`kind = 'agent_case'`) ga tushadi. Matnni LLM (`chat_llm`, kunlik limit bilan) yozadi, kalit yo'q bo'lsa `domain/messages.rs::case_text` shabloni.
- Ota-ona javobi ishonchsiz kirish: LLM faqat JSON qaytaradi (`parse_analysis` oq ro'yxat: sabab turi, jiddiylik, sana); javob matni menejer tasdig'idan o'tadi. Telegram'dan kelgan javobni notifier (`inbox.rs`) `agent_cases.parent_reply` ga yozadi — faqat javob kutilayotgan ota-onadan kelganini; API 30 soniyada bir tekshirib, 1 daqiqa jimlikdan keyin tahlil qiladi. Qo'lda kiritish ham mumkin.

## Landing tashrifchilari (cookie va sessiya)

- `POST /api/public/visit` (`modules/visits.rs`, landingda `components/visit-tracker.tsx`): `tc_vid` cookie — qurilma (1 yil), `tc_sid` — sessiya (15 daqiqa faolsizlikdan keyin yangisi ochiladi). Ikkalasi HttpOnly, SameSite=Lax, `Path=/api/public`, https'da Secure.
- `visitors` / `visitor_sessions` (migratsiya `20261227000002`): IP va User-Agent saqlanmaydi (faqat qurilma turi, referrer domeni). Sessiyalar 90 kun, qurilma 1 yil ko'rinmasa o'chiriladi.
- Chat suhbati `chat_sessions.visitor_id` orqali qurilmaga bog'lanadi; brauzerda suhbat `localStorage` da 7 kun saqlanadi.

## Panelga kirgan qurilmalar

- `auth_sessions` (migratsiya `20261227000003`, `modules/sessions.rs`): har login — sessiya; JWT'dagi `sid` har so'rovda tekshiriladi. Bitta akkaunt bir vaqtda `MAX_ACTIVE` (2) qurilmada; uchinchisi kirsa eng uzoq ishlatilmagani yopiladi (`replaced`). Shu brauzerdan qayta kirish (`device_id`) o'z o'rnini oladi.
- O'zi: "Profil" sahifasi. Rahbar: xodim sahifasida (`can_manage` + tenant). Parol tiklansa/o'zgarsa boshqa sessiyalar bekor (`token_version`). Tugagan sessiya (chiqilgan, chiqarib yuborilgan, o'rni olingan, muddati o'tgan, parol o'zgargan) 24 soatdan keyin bazadan o'chiriladi (`sessions::cleanup`, fon vazifasi). Saqlanadi: OS, brauzer, qurilma turi, IP (to'liq User-Agent emas).

## Adminni o'chirish (24 soat muhlat)

- Faqat owner. `DELETE /persons/{id}` admin uchun darhol o'chirmaydi: `persons.deletion_at = now()+24h` (`modules/deletion.rs`). Shu vaqtda admin va xodimlari ishlayveradi va ogohlantirish ko'radi (`GET /auth/deletion`); owner `DELETE /persons/{id}/deletion` bilan to'xtatadi.
- Muhlat o'tgach (fon vazifasi, 30 s) tenant **arxivlanadi**: odamlar `deleted_at`, guruh/dars bekor, o'quvchilik `left`, kurslar landingdan olinadi, navbatdagi xabarlar bekor. Hech narsa bazadan o'chirilmaydi; oldingi holat `tenant_archives.snapshot` da. Paneldan tiklash hali yo'q.
- Menejer/o'qituvchi/o'quvchini o'chirish o'zgarmagan (darhol soft delete).

## AI kalitlar navbati va agent vazifalari

- `modules/llm_pool.rs`: doiradagi (admin tenant yoki owner umumiy) hamma kalit; har so'rov eng bo'sh (ustida eng kam so'rov turgan) kalitga boradi, teng bo'lsa paneldagi tartibda birinchisiga (`api_keys.priority`, `POST /api-keys/{id}/move`); xatoda keyingisiga o'tadi, xato bergan kalit dam oladi (limit 60 s, yaroqsiz 1 soat). Agent, landing chat, davomat ishlari va audio tahlili shu navbatdan foydalanadi. Ommaviy chat admin kalitlarini ishlatmaydi.
- Agentlar owner, admin va menejerga. Yozuvchi vositalar (`update_lead`, `convert_lead`, `send_debt_reminders`, `send_case_message`, ...) har doim tasdiq so'raydi. Yaratilgan login-parol LLM'ga va suhbat tarixiga yozilmaydi (`credentials` hodisasi).

## So'rov limitlari (`guard.rs`, `limits.rs`)

- Barcha `/api` so'rovlari daqiqalik limitda (429 + `Retry-After`): sessiya 100 (`RATE_LIMIT_PER_MIN`), kirmagan so'rov IP bo'yicha 200, bitta IP'dan jami 1000. `/api/public/files/*` sanalmaydi.
- Qimmat amallar (AI prompt, audio, fayl ishlovi, agent chat xabari) — foydalanuvchi bo'yicha 15 (`HEAVY_LIMIT`). Yangi shunday endpoint qo'shsangiz `guard::is_heavy` ga yozing.

## Keyingi bosqichlar (hali yo'q)

O'qituvchi maoshi, filiallar (`branch_id`), ota-ona kabineti, imtihon/sertifikat.
Ularni qo'shganda shu faylga bo'lim qo'shing.
