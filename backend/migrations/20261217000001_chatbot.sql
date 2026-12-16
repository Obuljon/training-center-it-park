-- Chatbot: FAQ (landing + bot uchun, uch tilda), suhbatlar statistikasi va kunlik LLM sarfi.
-- Suhbatlar 30 kundan keyin fon vazifasida o'chiriladi (jobs.rs).

CREATE TABLE faq_items (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    position     INT  NOT NULL DEFAULT 0,
    question_uz  TEXT NOT NULL,
    question_ru  TEXT NOT NULL,
    question_en  TEXT NOT NULL,
    answer_uz    TEXT NOT NULL,
    answer_ru    TEXT NOT NULL,
    answer_en    TEXT NOT NULL,
    -- Bot qidiruvi uchun kalit so'zlar (istalgan tilda, vergul bilan): "narx, цена, price"
    keywords     TEXT NOT NULL DEFAULT '',
    is_published BOOLEAN NOT NULL DEFAULT TRUE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX faq_items_position_idx ON faq_items(position);

-- session_id brauzerda yaratiladi (sessionStorage). IP saqlanmaydi.
CREATE TABLE chat_sessions (
    id            UUID PRIMARY KEY,
    lang          TEXT NOT NULL DEFAULT 'uz' CHECK (lang IN ('uz','ru','en')),
    message_count INT  NOT NULL DEFAULT 0,
    lead_id       UUID REFERENCES leads(id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX chat_sessions_last_idx ON chat_sessions(last_at DESC);

-- Matnlardagi telefon raqamlar saqlashdan oldin yashiriladi
CREATE TABLE chat_messages (
    id          BIGSERIAL PRIMARY KEY,
    session_id  UUID NOT NULL REFERENCES chat_sessions(id) ON DELETE CASCADE,
    role        TEXT NOT NULL CHECK (role IN ('user','assistant')),
    content     TEXT NOT NULL,
    provider    TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX chat_messages_session_idx ON chat_messages(session_id, id);

-- Kunlik LLM so'rovlari (CHAT_DAILY_LIMIT) va FAQ'ga qaytishlar soni
CREATE TABLE chat_usage (
    day           DATE PRIMARY KEY,
    llm_requests  INT NOT NULL DEFAULT 0,
    faq_replies   INT NOT NULL DEFAULT 0,
    llm_errors    INT NOT NULL DEFAULT 0
);

-- ===== FAQ boshlang'ich ro'yxati =====
-- Faqat tizimning o'zi kafolatlaydigan narsalar va landing/content/SOURCES.md dagi faktlar.
-- Aniq bo'lmagan javoblar "TODO: tasdiqlash kerak" bilan va is_published = FALSE holida:
-- administrator panelda ("Chatbot" → FAQ) to'ldirib, keyin e'lon qiladi.
INSERT INTO faq_items (position, is_published, keywords, question_uz, question_ru, question_en, answer_uz, answer_ru, answer_en) VALUES
(10, TRUE, 'kurs, kurslar, yo''nalish, курс, курсы, направление, course, courses, program',
 'Qanday kurslar bor?', 'Какие есть курсы?', 'What courses do you offer?',
 'Hozir qabul ochiq kurslar ro''yxati, ularning darajasi, darslar soni va oylik narxi "Kurslar" bo''limida. Kurs kartochkasini bossangiz, to''liq dastur va ochiq guruhlarni ko''rasiz.',
 'Список курсов с открытым набором, их уровень, количество занятий и стоимость в месяц — в разделе «Курсы». Нажмите на карточку курса, чтобы увидеть полную программу и открытые группы.',
 'The courses currently open for enrolment, with their level, number of lessons and monthly price, are listed in the "Courses" section. Open a course card to see the full syllabus and open groups.'),
(20, TRUE, 'narx, narxi, qancha, pul, to''lov, цена, стоимость, сколько, оплата, price, cost, fee, how much',
 'Kurslar narxi qancha?', 'Сколько стоят курсы?', 'How much do the courses cost?',
 'Har bir kursning oylik narxi kurs kartochkasida ko''rsatilgan va doim joriy holatda. To''lov tartibi bo''yicha savollar uchun ariza qoldiring — menejer bog''lanadi.',
 'Стоимость каждого курса в месяц указана на его карточке и всегда актуальна. По вопросам порядка оплаты оставьте заявку — менеджер свяжется с вами.',
 'The monthly price of each course is shown on its card and is always up to date. For payment questions, leave a request and a manager will contact you.'),
(30, TRUE, 'qachon, boshlanadi, start, guruh, jadval, когда, начало, старт, группа, расписание, when, start, group, schedule',
 'Yangi guruhlar qachon boshlanadi?', 'Когда стартуют новые группы?', 'When do new groups start?',
 'Yaqin boshlanadigan guruhlar — boshlanish sanasi, dars kunlari, vaqti va bo''sh joylar soni bilan — "Yaqin guruhlar" bo''limida.',
 'Ближайшие группы — с датой старта, днями и временем занятий и количеством свободных мест — в разделе «Ближайшие группы».',
 'Upcoming groups, with start date, lesson days and times and the number of free seats, are listed in the "Upcoming groups" section.'),
(40, TRUE, 'yozil, ariza, ro''yxat, запис, заявк, поступ, apply, enrol, enroll, sign up, register',
 'Kursga qanday yozilaman?', 'Как записаться на курс?', 'How do I enrol?',
 'Saytdagi forma yoki shu chat orqali ariza qoldirasiz. Menejer qo''ng''iroq qilib, sizga mos kurs va guruhni aniqlaydi, so''ng guruhga qo''shilasiz.',
 'Оставьте заявку через форму на сайте или в этом чате. Менеджер позвонит, поможет выбрать курс и группу, после чего вас добавят в группу.',
 'Leave a request using the form on this page or in this chat. A manager will call you, help you pick a course and group, and then add you to the group.'),
(50, TRUE, 'ota-ona, ota, ona, davomat, telegram, xabar, родител, посещаем, уведомлен, parent, attendance, notification',
 'Ota-onalar davomat haqida qanday xabar oladi?', 'Как родители узнают о посещаемости?', 'How are parents told about attendance?',
 'O''quvchi darsga kelmasa, ota-onaga Telegram orqali matnli va ovozli xabar avtomatik yuboriladi — ota-onaning o''z tilida (o''zbek, rus yoki ingliz). O''qituvchi xato belgilagan bo''lsa, tuzatishga vaqt beriladi va xabar bekor qilinadi.',
 'Если ученик пропустил занятие, родителям автоматически приходит текстовое и голосовое сообщение в Telegram — на их языке (узбекском, русском или английском). Если преподаватель ошибся при отметке, есть время исправить — тогда сообщение отменяется.',
 'If a student misses a lesson, their parents automatically receive a text and a voice message on Telegram in their own language (Uzbek, Russian or English). If the teacher marked it by mistake, there is time to correct it and the message is cancelled.'),
(60, TRUE, 'daraja, boshlang''ich, noldan, tajriba, уровень, с нуля, опыт, level, beginner, experience, from scratch',
 'Tajribam yo''q, qaysi kursdan boshlayman?', 'У меня нет опыта, с какого курса начать?', 'I have no experience. Where do I start?',
 'Har bir kursda daraja ko''rsatilgan: boshlang''ich, o''rta yoki yuqori. Kurslar bo''limida daraja bo''yicha filtrlang yoki ariza qoldiring — menejer mos kursni tavsiya qiladi.',
 'У каждого курса указан уровень: начальный, средний или продвинутый. Отфильтруйте курсы по уровню или оставьте заявку — менеджер подберёт подходящий курс.',
 'Each course shows its level: beginner, intermediate or advanced. Filter the courses by level, or leave a request and a manager will recommend one.'),
(70, TRUE, 'joy, o''rin, guruhda, nechta, мест, сколько человек, seats, places, group size',
 'Guruhda bo''sh joy bormi?', 'Есть ли свободные места в группе?', 'Are there free seats in a group?',
 'Har bir ochiq guruhning bo''sh joylar soni "Yaqin guruhlar" bo''limida va kurs sahifasida real vaqtda ko''rsatiladi.',
 'Количество свободных мест в каждой открытой группе показано в разделе «Ближайшие группы» и на странице курса в реальном времени.',
 'The number of free seats in each open group is shown live in the "Upcoming groups" section and on the course page.'),
(80, TRUE, 'it park nima, itpark nima, it park haqida, что такое it park, об it park, what is it park, about it park',
 'IT Park nima?', 'Что такое IT Park?', 'What is IT Park?',
 'IT Park 2019-yilda O''zbekiston Prezidenti tashabbusi bilan tashkil etilgan. Uning vazifasi — IT sohasi rivoji uchun qulay huquqiy, iqtisodiy va infratuzilma muhitini yaratish. Ustuvor yo''nalishlari: IT eksport, startaplarni qo''llab-quvvatlash, IT ta''lim va hududiy infratuzilma.',
 'IT Park создан в 2019 году по инициативе Президента Республики Узбекистан. Его задача — создать благоприятную правовую, экономическую и инфраструктурную среду для развития IT. Приоритеты: IT-экспорт, поддержка стартапов, IT-образование и региональная инфраструктура.',
 'IT Park was established in 2019 on the initiative of the President of Uzbekistan. Its mission is to create a favourable legal, economic and infrastructure environment for the IT sector. Its priorities are IT exports, startup support, IT education and regional infrastructure.'),
(90, TRUE, 'manzil, qayerda, telefon, aloqa, bog''lanish, адрес, где, телефон, контакт, address, where, phone, contact',
 'Markaz qayerda joylashgan?', 'Где находится центр?', 'Where is the centre?',
 'Manzil, telefon va ijtimoiy tarmoqlar sahifaning pastki qismida ko''rsatilgan.',
 'Адрес, телефон и соцсети указаны внизу страницы.',
 'The address, phone number and social links are at the bottom of the page.'),
-- ===== TODO: tasdiqlash kerak (e'lon qilinmagan) =====
(100, FALSE, 'sinov, bepul, probnoy, пробн, бесплатн, trial, free lesson',
 'Bepul sinov darsi bormi?', 'Есть ли бесплатное пробное занятие?', 'Is there a free trial lesson?',
 'TODO: tasdiqlash kerak — sinov darsi bormi, bepulmi, qanday yoziladi.',
 'TODO: tasdiqlash kerak — есть ли пробное занятие, бесплатно ли оно, как записаться.',
 'TODO: tasdiqlash kerak — is there a trial lesson, is it free, how to book it.'),
(110, FALSE, 'sertifikat, diplom, сертификат, диплом, certificate',
 'Kurs oxirida sertifikat beriladimi?', 'Выдаётся ли сертификат?', 'Do I get a certificate?',
 'TODO: tasdiqlash kerak — sertifikat beriladimi, qanday shartlarda.',
 'TODO: tasdiqlash kerak — выдаётся ли сертификат и на каких условиях.',
 'TODO: tasdiqlash kerak — is a certificate issued and on what conditions.'),
(120, FALSE, 'bo''lib, muddatli, chegirma, рассрочк, скидк, installment, discount',
 'To''lovni bo''lib to''lash yoki chegirma bormi?', 'Есть ли рассрочка или скидки?', 'Can I pay in instalments or get a discount?',
 'TODO: tasdiqlash kerak — to''lov usullari, bo''lib to''lash, chegirmalar.',
 'TODO: tasdiqlash kerak — способы оплаты, рассрочка, скидки.',
 'TODO: tasdiqlash kerak — payment methods, instalments, discounts.'),
(130, FALSE, 'yosh, necha yosh, bola, maktab, возраст, ребён, детск, age, kids, children',
 'Necha yoshdan qabul qilinadi?', 'С какого возраста принимают?', 'What is the minimum age?',
 'TODO: tasdiqlash kerak — yosh chegarasi va bolalar uchun kurslar bormi.',
 'TODO: tasdiqlash kerak — возрастные ограничения и есть ли детские курсы.',
 'TODO: tasdiqlash kerak — age limits and whether there are courses for children.');
