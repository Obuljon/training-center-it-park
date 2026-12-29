//! Server xabarlarini 3 tilga (uz / ru / en) tarjima qilish.
//!
//! Kodda barcha xabarlar **o'zbekcha** yoziladi (asosiy til). So'rovdagi `Accept-Language`
//! (yoki `?lang=`) asosida `lang_layer` middleware joriy tilni task-local'ga yozadi va
//! `AppError::into_response` xabarni shu yerda tarjima qiladi.
//!
//! Yangi xabar qo'shganda shu jadvalga ham qo'shing (`cargo test -p api` qolib ketganini ko'rsatadi
//! — `all_messages_translated` testi).

use axum::{extract::Request, middleware::Next, response::Response};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Uz,
    Ru,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Uz => "uz",
            Lang::Ru => "ru",
            Lang::En => "en",
        }
    }

    pub fn parse(s: &str) -> Option<Lang> {
        match s.trim().get(..2)?.to_ascii_lowercase().as_str() {
            "uz" => Some(Lang::Uz),
            "ru" => Some(Lang::Ru),
            "en" => Some(Lang::En),
            _ => None,
        }
    }

    /// `Accept-Language: ru-RU,ru;q=0.9,en;q=0.8` → birinchi qo'llab-quvvatlanadigan til
    pub fn from_accept_language(h: &str) -> Lang {
        h.split(',')
            .find_map(|part| Lang::parse(part.split(';').next().unwrap_or("")))
            .unwrap_or_default()
    }
}

tokio::task_local! {
    static CURRENT: Lang;
}

/// Joriy so'rov tili (middleware tashqarisida — uz)
pub fn current() -> Lang {
    CURRENT.try_with(|l| *l).unwrap_or_default()
}

pub async fn lang_layer(req: Request, next: Next) -> Response {
    let from_query = req
        .uri()
        .query()
        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("lang=")))
        .and_then(Lang::parse);
    let lang = from_query.unwrap_or_else(|| {
        req.headers()
            .get(axum::http::header::ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok())
            .map(Lang::from_accept_language)
            .unwrap_or_default()
    });
    CURRENT.scope(lang, next.run(req)).await
}

/// (o'zbekcha, ruscha, inglizcha). `{}` — o'zgaruvchan qism (bitta).
const MESSAGES: &[(&str, &str, &str)] = &[
    ("O'rgatiladigan til ro'yxatda yo'q", "Изучаемый язык не из списка", "The studied language is not in the list"),
    ("Dars raqami noto'g'ri", "Неверный номер урока", "Invalid lesson number"),
    ("AI javobi uzilib qoldi. So'rovni qisqaroq qismlarga bo'ling", "Ответ ИИ оборвался. Разделите запрос на части", "The AI answer was cut off. Split your request into smaller parts"),
    ("So'rovni yozing (2000 belgigacha)", "Напишите запрос (до 2000 символов)", "Write your request (up to 2000 characters)"),
    ("AI matnni o'zgartirib yubordi. Qayta urinib ko'ring", "ИИ изменил текст. Попробуйте ещё раз", "The AI changed the text. Try again"),
    ("Dars matni bo'sh", "Текст урока пуст", "The lesson text is empty"),
    ("Matn juda uzun. Darsni ikki qismga bo'ling", "Текст слишком длинный. Разделите урок на две части", "The text is too long. Split the lesson in two"),
    ("Juda ko'p so'rov. Bir daqiqadan so'ng urinib ko'ring", "Слишком много запросов. Повторите через минуту", "Too many requests. Try again in a minute"),
    ("AI kalit sozlanmagan. Menejer yoki admin Sozlamalarda API kalit qo'shishi kerak", "ИИ-ключ не настроен. Менеджер или админ должен добавить API-ключ в настройках", "No AI key is set up. A manager or admin must add an API key in Settings"),
    ("AI javob bermadi. Birozdan so'ng qayta urinib ko'ring", "ИИ не ответил. Попробуйте чуть позже", "The AI did not respond. Try again shortly"),
    ("Davom etishdan oldin emailingizni tasdiqlang", "Прежде чем продолжить, подтвердите email", "Confirm your email before continuing"),
    ("Kod noto'g'ri", "Неверный код", "Wrong code"),
    ("Kod muddati tugagan. Qaytadan urinib ko'ring", "Срок действия кода истёк. Попробуйте ещё раз", "The code has expired. Try again"),
    ("Xat yuborib bo'lmadi. Birozdan so'ng qayta urinib ko'ring", "Не удалось отправить письмо. Попробуйте немного позже", "Could not send the email. Try again shortly"),
    ("Juda ko'p kod so'raldi. Bir soatdan so'ng urinib ko'ring", "Слишком много запросов кода. Попробуйте через час", "Too many code requests. Try again in an hour"),
    ("Xat yuborish sozlanmagan", "Отправка писем не настроена", "Email sending is not configured"),
    ("Qayta yuborish uchun bir daqiqa kuting", "Подождите минуту перед повторной отправкой", "Wait a minute before resending"),
    ("Email himoyasi yoqilmagan", "Защита по email не включена", "Email protection is not enabled"),
    ("Joriy emailga kelgan kodni kiriting", "Введите код, отправленный на текущий email", "Enter the code sent to your current email"),
    ("Email manzili noto'g'ri", "Неверный адрес email", "Invalid email address"),
    ("Xodimlar uchun email himoyasi majburiy", "Для сотрудников защита по email обязательна", "Email protection is mandatory for staff"),
    ("Juda ko'p urinish. 5 daqiqadan so'ng qayta urinib ko'ring", "Слишком много попыток. Повторите через 5 минут", "Too many attempts. Try again in 5 minutes"),
    (
        "Case bu holatda bu amalni qabul qilmaydi",
        "Кейс в этом состоянии не принимает это действие",
        "The case does not accept this action in its current state",
    ),
    ("Xabar matni bo'sh bo'lmasin", "Текст сообщения не должен быть пустым", "The message text must not be empty"),
    (
        "Xabar matni 1500 belgidan oshmasin",
        "Текст сообщения не должен превышать 1500 символов",
        "The message text must not exceed 1500 characters",
    ),
    ("Oylik summa noto'g'ri", "Неверная ежемесячная сумма", "The monthly amount is invalid"),
    (
        "To'lov boshlanadigan sana juda uzoq kelajakda",
        "Дата начала оплаты слишком далеко в будущем",
        "The billing start date is too far in the future",
    ),
    ("To'lov summasi noto'g'ri", "Неверная сумма платежа", "The payment amount is invalid"),
    ("To'lov usuli noto'g'ri", "Неверный способ оплаты", "The payment method is invalid"),
    (
        "To'lov sanasi kelajakda bo'lishi mumkin emas",
        "Дата платежа не может быть в будущем",
        "The payment date cannot be in the future",
    ),
    ("Izoh juda uzun", "Комментарий слишком длинный", "The note is too long"),
    (
        "Bekor qilish sababini yozing (200 belgigacha)",
        "Укажите причину отмены (до 200 символов)",
        "Enter the reason for voiding (up to 200 characters)",
    ),
    ("To'lov allaqachon bekor qilingan", "Платёж уже отменён", "The payment has already been voided"),
    (
        "Parol berish uchun login yoki telefon raqam kiriting",
        "Чтобы задать пароль, укажите логин или номер телефона",
        "To set a password, enter a login or a phone number",
    ),
    (
        "O'qituvchi tugamagan guruhlarda dars beryapti — avval guruhlariga boshqa o'qituvchi biriktiring",
        "Преподаватель ведёт незавершённые группы — сначала назначьте в эти группы другого преподавателя",
        "The teacher teaches unfinished groups — first assign another teacher to those groups",
    ),
    // Telegram akkaunt
    (
        "Telefon raqam noto'g'ri — +998901234567 ko'rinishida kiriting",
        "Неверный номер телефона — введите в формате +998901234567",
        "Invalid phone number — enter it like +998901234567",
    ),
    (
        "Kod faqat raqamlardan iborat (4–8 ta) bo'lishi kerak",
        "Код должен состоять только из цифр (4–8)",
        "The code must be digits only (4–8)",
    ),
    (
        "Ikki bosqichli parolni kiriting",
        "Введите пароль двухэтапной проверки",
        "Enter the two-step verification password",
    ),
    (
        "Juda ko'p urinish — 10 daqiqadan keyin qayta urinib ko'ring",
        "Слишком много попыток — повторите через 10 минут",
        "Too many attempts — try again in 10 minutes",
    ),
    (
        "Xabar yuboruvchi xizmat (notifier) ishlamayapti — TELEGRAM_ENABLED=true qilib ishga tushiring",
        "Служба отправки (notifier) не запущена — включите TELEGRAM_ENABLED=true и запустите её",
        "The sending service (notifier) is not running — set TELEGRAM_ENABLED=true and start it",
    ),
    (
        "Oldingi so'rov hali bajarilmoqda — bir oz kuting",
        "Предыдущий запрос ещё выполняется — подождите",
        "The previous request is still running — please wait",
    ),
    (
        "Bu bosqich hozir mumkin emas — sahifani yangilang",
        "Этот шаг сейчас недоступен — обновите страницу",
        "This step is not available now — refresh the page",
    ),
    // dars audiosi ovozlari
    (
        "Bu ovoz ro'yxatda yo'q yoki tilga mos kelmaydi",
        "Этого голоса нет в списке или он не подходит к языку",
        "This voice is not in the list or does not match the language",
    ),
    (
        "Ovoz servisi javob bermayapti — keyinroq urinib ko'ring",
        "Сервис озвучки не отвечает — попробуйте позже",
        "The voice service is not responding — try again later",
    ),
    (
        "Ovoz namunasini yaratib bo'lmadi — keyinroq urinib ko'ring",
        "Не удалось создать образец голоса — попробуйте позже",
        "Could not create the voice sample — try again later",
    ),
    // dars audiosi
    (
        "Dars matni bo'sh — avval matn kiriting",
        "Текст урока пуст — сначала введите текст",
        "The lesson text is empty — enter the text first",
    ),
    (
        "Matn juda uzun (audio uchun {} belgigacha)",
        "Текст слишком длинный (для аудио — до {} символов)",
        "The text is too long (up to {} characters for audio)",
    ),
    (
        "O'qib berish hozircha ishlamayapti, o'qituvchingizga ayting",
        "Озвучка сейчас не работает, сообщите преподавателю",
        "Read-aloud is not available right now, tell your teacher",
    ),
    (
        "Audio uchun AI kalit kerak: Sozlamalar → API kalitlar bo'limida kalitni \"Chatbot uchun\" deb belgilang",
        "Для аудио нужен AI-ключ: в разделе «Настройки → API-ключи» отметьте ключ «Для чат-бота»",
        "Audio needs an AI key: in Settings → API keys, mark a key \"For chatbot\"",
    ),
    (
        "Bugungi audio yaratish limiti tugadi, ertaga qayta urinib ko'ring",
        "Дневной лимит создания аудио исчерпан, попробуйте завтра",
        "Today's audio creation limit is reached, try again tomorrow",
    ),
    ("Audio hali tayyor emas", "Аудио ещё не готово", "The audio is not ready yet"),
    // AI agentlar
    (
        "Agent nomi 1–40 belgidan iborat bo'lishi kerak",
        "Название агента — от 1 до 40 символов",
        "The agent name must be 1–40 characters",
    ),
    (
        "Ko'rsatma 2000 belgidan oshmasligi kerak",
        "Инструкция не должна превышать 2000 символов",
        "The instructions must not exceed 2000 characters",
    ),
    ("Noma'lum vosita tanlandi", "Выбран неизвестный инструмент", "An unknown tool was selected"),
    ("Tanlangan API kalit topilmadi", "Выбранный API-ключ не найден", "The selected API key was not found"),
    (
        "Agentlar soni 12 tadan oshmasligi kerak",
        "Агентов не может быть больше 12",
        "There can be at most 12 agents",
    ),
    ("Bunday nomli agent allaqachon bor", "Агент с таким названием уже есть", "An agent with this name already exists"),
    // xodimlarni boshqarish
    (
        "Telefon raqamni +998 XX XXX XX XX ko'rinishida kiriting",
        "Введите номер телефона в формате +998 XX XXX XX XX",
        "Enter the phone number as +998 XX XXX XX XX",
    ),
    ("Login kiriting", "Введите логин", "Enter a login"),
    ("Vaqtinchalik parol kiriting", "Введите временный пароль", "Enter a temporary password"),
    ("Owner'ni o'zgartirib bo'lmaydi", "Владельца нельзя изменить", "The owner can't be changed"),
    ("O'zingizni o'chira olmaysiz", "Нельзя удалить самого себя", "You can't delete yourself"),
    (
        "Menejerning faol guruhlari bor — avval ularni boshqa menejerga o'tkazing",
        "У менеджера есть активные группы — сначала передайте их другому менеджеру",
        "This manager has active groups — transfer them to another manager first",
    ),
    (
        "Guruhlarni o'tkazish uchun boshqa faol menejerni tanlang",
        "Выберите другого активного менеджера для передачи групп",
        "Choose another active manager to transfer the groups to",
    ),
    (
        "Tanlangan odam faol menejer emas",
        "Выбранный человек не является активным менеджером",
        "The selected person is not an active manager",
    ),
    (
        "Tuman nomi 60 belgidan oshmasin",
        "Название района не длиннее 60 символов",
        "The district name must be at most 60 characters",
    ),
    // auth / umumiy
    (
        "Avtorizatsiya talab qilinadi",
        "Требуется авторизация",
        "Authorization required",
    ),
    (
        "Bu amal uchun ruxsat yo'q",
        "Нет прав на это действие",
        "You don't have permission for this action",
    ),
    (
        "Davom etishdan oldin login va parolni yangilang",
        "Перед продолжением смените логин и пароль",
        "Update your login and password before continuing",
    ),
    (
        "Login yoki parol noto'g'ri",
        "Неверный логин или пароль",
        "Invalid login or password",
    ),
    ("Serverda xato yuz berdi", "Ошибка на сервере", "Server error"),
    (
        "Bunday yozuv allaqachon mavjud (masalan, telefon raqam)",
        "Такая запись уже существует (например, номер телефона)",
        "This record already exists (e.g. phone number)",
    ),
    ("{} topilmadi", "{} не найден(а)", "{} not found"),
    // dars rejasi
    ("Rejada 200 tadan ortiq dars bo'lmaydi", "В плане не может быть больше 200 уроков", "A plan can't have more than 200 lessons"),
    ("Dars nomini kiriting (120 belgigacha)", "Введите название урока (до 120 символов)", "Enter a lesson title (up to 120 characters)"),
    ("Dars matni juda uzun (50 000 belgigacha)", "Текст урока слишком длинный (до 50 000 символов)", "Lesson text is too long (up to 50,000 characters)"),
    ("Faylni qabul qilib bo'lmadi", "Не удалось принять файл", "The file could not be received"),
    ("Fayl juda katta (10 MB gacha)", "Файл слишком большой (до 10 МБ)", "The file is too large (up to 10 MB)"),
    ("Fayl tanlanmagan", "Файл не выбран", "No file selected"),
    ("Rasm juda katta (5 MB gacha)", "Изображение слишком большое (до 5 МБ)", "The image is too large (up to 5 MB)"),
    ("Faqat JPG, PNG yoki WEBP rasm yuklang", "Загрузите изображение JPG, PNG или WEBP", "Upload a JPG, PNG or WEBP image"),
    ("Rasm o'lchami juda katta (8000 pikselgacha)", "Слишком большое разрешение (до 8000 пикселей)", "The image dimensions are too large (up to 8000 pixels)"),
    ("Fayl omboriga ulanib bo'lmadi, birozdan keyin urinib ko'ring", "Не удалось подключиться к хранилищу файлов, попробуйте чуть позже", "Couldn't reach file storage, please try again shortly"),
    (
        "Bu format qo'llab-quvvatlanmaydi. PDF, Word (.docx) yoki matn (.txt) yuklang",
        "Этот формат не поддерживается. Загрузите PDF, Word (.docx) или текст (.txt)",
        "This format isn't supported. Upload a PDF, Word (.docx) or text (.txt) file",
    ),
    (
        "Faylni o'qib bo'lmadi (buzilgan yoki parol bilan himoyalangan)",
        "Не удалось прочитать файл (повреждён или защищён паролем)",
        "The file could not be read (corrupted or password-protected)",
    ),
    (
        "Faylda matn topilmadi (skaner qilingan PDF bo'lishi mumkin) — matnni qo'lda kiriting",
        "В файле не найден текст (возможно, это скан PDF) — введите текст вручную",
        "No text found in the file (it may be a scanned PDF) — enter the text manually",
    ),
    // API kalitlar
    ("Noma'lum kalit turi", "Неизвестный тип ключа", "Unknown key type"),
    ("API kalitni kiriting", "Введите API-ключ", "Enter the API key"),
    (
        "API kalit noto'g'ri: 8–512 belgi, bo'shliqsiz bo'lishi kerak",
        "Некорректный API-ключ: 8–512 символов, без пробелов",
        "Invalid API key: 8–512 characters, no spaces",
    ),
    (
        "Kalit nomini kiriting (40 belgigacha)",
        "Введите название ключа (до 40 символов)",
        "Enter a key name (up to 40 characters)",
    ),
    (
        "Bu nomli kalit allaqachon bor",
        "Ключ с таким названием уже есть",
        "A key with this name already exists",
    ),
    (
        "Kalitlar soni chegaraga yetdi (20 ta)",
        "Достигнут лимит ключей (20)",
        "Key limit reached (20)",
    ),
    (
        "Kalit boshqa provayderga tegishli ko'rinadi (gsk_ — Groq, sk-ant- — Anthropic, AIza — Gemini). Provayderni tekshiring",
        "Похоже, ключ принадлежит другому провайдеру (gsk_ — Groq, sk-ant- — Anthropic, AIza — Gemini). Проверьте провайдера",
        "The key looks like it belongs to another provider (gsk_ — Groq, sk-ant- — Anthropic, AIza — Gemini). Check the provider",
    ),
    (
        "Murojaat manzili noto'g'ri: https:// bilan boshlanadigan ochiq domen manzili bo'lishi kerak",
        "Неверный адрес запроса: нужен публичный адрес с доменом, начинающийся с https://",
        "Invalid request URL: it must be a public domain address starting with https://",
    ),
    (
        "Chatbot boshqa egasining kaliti bilan sozlangan: uni faqat o'sha egasi yoki owner almashtira oladi",
        "Чат-бот настроен на ключ другого владельца: заменить его может только он сам или owner",
        "The chatbot is set to another owner's key: only that owner or the owner role can replace it",
    ),
    (
        "Model nomi noto'g'ri",
        "Неверное название модели",
        "Invalid model name",
    ),
    (
        "Xabar noto'g'ri: 1–30 ta, har biri 4000 belgigacha, oxirgisi sizdan",
        "Неверное сообщение: от 1 до 30, каждое до 4000 символов, последнее — ваше",
        "Invalid message: 1–30 messages, up to 4000 characters each, the last one from you",
    ),
    (
        "Kalitni ochib bo'lmadi: uni qayta qo'shing",
        "Не удалось расшифровать ключ: добавьте его заново",
        "Could not decrypt the key: add it again",
    ),
    (
        "Bog'langan yozuv topilmadi — sahifani yangilang",
        "Связанная запись не найдена — обновите страницу",
        "Related record not found — refresh the page",
    ),
    // captcha
    (
        "Rasmdagi belgilarni kiriting",
        "Введите символы с картинки",
        "Enter the characters from the image",
    ),
    (
        "Rasmdagi belgilar noto'g'ri kiritildi",
        "Символы с картинки введены неверно",
        "The characters from the image are incorrect",
    ),
    (
        "Captcha eskirgan — yangisini kiriting",
        "Капча устарела — введите новую",
        "Captcha expired — enter the new one",
    ),
    (
        "Juda ko'p so'rov — birozdan keyin urinib ko'ring",
        "Слишком много запросов — попробуйте позже",
        "Too many requests — try again later",
    ),
    // login / parol
    (
        "Joriy parol noto'g'ri",
        "Текущий пароль неверен",
        "Current password is incorrect",
    ),
    ("Yangi login kiriting", "Введите новый логин", "Enter a new login"),
    ("Yangi parol kiriting", "Введите новый пароль", "Enter a new password"),
    (
        "Default login (\"{}\") dan boshqa login tanlang",
        "Выберите логин, отличный от стандартного («{}»)",
        "Choose a login other than the default (\"{}\")",
    ),
    (
        "Faqat kichik lotin harf, raqam va _ . - @ belgilari (3–64)",
        "Только строчные латинские буквы, цифры и символы _ . - @ (3–64)",
        "Lowercase letters, digits and _ . - @ only (3–64)",
    ),
    (
        "Login faqat raqamlardan iborat bo'lmasin (telefon bilan adashadi)",
        "Логин не должен состоять только из цифр (путается с телефоном)",
        "Login must not be digits only (it would be confused with a phone number)",
    ),
    (
        "Parol kamida 8 belgidan iborat bo'lsin",
        "Пароль должен быть не короче 8 символов",
        "Password must be at least 8 characters",
    ),
    (
        "Parolda kamida bitta harf va bitta raqam bo'lsin",
        "Пароль должен содержать хотя бы одну букву и одну цифру",
        "Password must contain at least one letter and one digit",
    ),
    (
        "Parol loginni o'z ichiga olmasin",
        "Пароль не должен содержать логин",
        "Password must not contain the login",
    ),
    (
        "Yangi parol eskisidan farq qilishi kerak",
        "Новый пароль должен отличаться от старого",
        "The new password must differ from the old one",
    ),
    (
        "Bu login yoki telefon boshqa foydalanuvchida bor",
        "Этот логин или телефон уже занят другим пользователем",
        "This login or phone is already used by another user",
    ),
    (
        "Parol kamida 6 belgi",
        "Пароль — минимум 6 символов",
        "Password must be at least 6 characters",
    ),
    // odamlar
    (
        "Owner'ni nofaol qilib bo'lmaydi",
        "Владельца нельзя деактивировать",
        "The owner cannot be deactivated",
    ),
    (
        "Owner'ni o'chirib bo'lmaydi",
        "Владельца нельзя удалить",
        "The owner cannot be deleted",
    ),
    (
        "Ism kamida 2 harf",
        "Имя — минимум 2 буквы",
        "Name must be at least 2 letters",
    ),
    (
        "Ota-ona ismi kamida 2 harf",
        "Имя родителя — минимум 2 буквы",
        "Parent name must be at least 2 letters",
    ),
    (
        "Telefon raqam noto'g'ri",
        "Неверный номер телефона",
        "Invalid phone number",
    ),
    (
        "Telegram username noto'g'ri: {}",
        "Неверный Telegram username: {}",
        "Invalid Telegram username: {}",
    ),
    (
        "Tanlangan odam faol o'qituvchi emas",
        "Выбранный человек не является активным преподавателем",
        "The selected person is not an active teacher",
    ),
    // kurs / guruh / dars
    (
        "Kursda guruhlar bor — o'chirish o'rniga nashrdan olib tashlang",
        "У курса есть группы — вместо удаления снимите его с публикации",
        "The course has groups — unpublish it instead of deleting",
    ),
    (
        "Tugash vaqti boshlanish vaqtidan keyin bo'lishi kerak",
        "Время окончания должно быть позже времени начала",
        "End time must be after start time",
    ),
    (
        "Hafta kunlari 1..7 oralig'ida va kamida bitta bo'lishi kerak",
        "Дни недели должны быть в диапазоне 1..7, хотя бы один",
        "Week days must be 1..7 and at least one must be selected",
    ),
    (
        "Hafta kunlari tanlanmagan",
        "Не выбраны дни недели",
        "No week days selected",
    ),
    (
        "Noto'g'ri hafta kuni: {}",
        "Неверный день недели: {}",
        "Invalid week day: {}",
    ),
    (
        "Darslar 3 yildan oshib ketdi — sozlamalarni tekshiring",
        "Занятия выходят за 3 года — проверьте настройки",
        "Lessons span more than 3 years — check the settings",
    ),
    (
        "Guruh boshlangan: jadvalni o'zgartirish uchun alohida darslarni ko'chiring yoki o'qituvchini dars bo'yicha almashtiring",
        "Группа уже запущена: чтобы изменить расписание, переносите отдельные занятия или меняйте преподавателя на конкретном занятии",
        "The group has started: to change the schedule, move individual lessons or replace the teacher per lesson",
    ),
    (
        "Guruh allaqachon boshlangan",
        "Группа уже запущена",
        "The group has already started",
    ),
    ("Guruh yopilgan", "Группа закрыта", "The group is closed"),
    ("Guruh to'lgan ({})", "Группа заполнена ({})", "The group is full ({})"),
    (
        "Jadval to'qnashuvi: {}",
        "Конфликт расписания: {}",
        "Schedule conflict: {}",
    ),
    ("Noto'g'ri status: {}", "Неверный статус: {}", "Invalid status: {}"),
    ("Noto'g'ri status", "Неверный статус", "Invalid status"),
    (
        "O'quvchi bu guruhda emas",
        "Ученик не состоит в этой группе",
        "The student is not in this group",
    ),
    (
        "Yo'qlama faqat dars vaqtida qilinadi: {}",
        "Отметка посещаемости доступна только во время занятия: {}",
        "Attendance can only be taken during the lesson: {}",
    ),
    ("Dars bekor qilingan", "Занятие отменено", "The lesson is cancelled"),
    // lid / xabarnoma
    (
        "Lid allaqachon o'quvchiga aylantirilgan",
        "Заявка уже превращена в ученика",
        "The lead has already been converted to a student",
    ),
    (
        "Arizangiz qabul qilingan, tez orada bog'lanamiz",
        "Ваша заявка уже принята, мы скоро свяжемся",
        "Your application has already been received, we'll contact you soon",
    ),
    (
        "Rahmat! Menejerimiz tez orada siz bilan bog'lanadi.",
        "Спасибо! Наш менеджер скоро с вами свяжется.",
        "Thank you! Our manager will contact you soon.",
    ),
    (
        "Faqat xato, bekor qilingan yoki eskirgan xabarni qayta yuborish mumkin",
        "Повторно отправить можно только неудачное, отменённое или устаревшее сообщение",
        "Only failed, cancelled or expired messages can be resent",
    ),
    // chatbot / FAQ
    (
        "Xabarlar ro'yxati bo'sh bo'lmasligi kerak",
        "Список сообщений не должен быть пустым",
        "The message list must not be empty",
    ),
    (
        "Suhbat tarixi 20 ta xabardan oshmasligi kerak",
        "История диалога не должна превышать 20 сообщений",
        "The conversation history must not exceed 20 messages",
    ),
    ("Noto'g'ri xabar turi", "Неверный тип сообщения", "Invalid message type"),
    (
        "Xabar 1000 belgidan oshmasligi kerak",
        "Сообщение не должно превышать 1000 символов",
        "A message must not exceed 1000 characters",
    ),
    (
        "Oxirgi xabar foydalanuvchidan bo'lishi kerak",
        "Последнее сообщение должно быть от пользователя",
        "The last message must come from the user",
    ),
    ("Bo'sh xabar yuborib bo'lmaydi", "Нельзя отправить пустое сообщение", "You can't send an empty message"),
    (
        "Juda ko'p xabar yuborildi. Bir daqiqadan so'ng qayta urinib ko'ring",
        "Слишком много сообщений. Попробуйте снова через минуту",
        "Too many messages. Please try again in a minute",
    ),
    (
        "Juda ko'p kirish urinishi. 5 daqiqadan so'ng qayta urinib ko'ring",
        "Слишком много попыток входа. Попробуйте снова через 5 минут",
        "Too many sign-in attempts. Please try again in 5 minutes",
    ),
    ("Noto'g'ri ariza manbasi", "Неверный источник заявки", "Invalid request source"),
    (
        "TODO belgisi bor javobni e'lon qilib bo'lmaydi",
        "Нельзя опубликовать ответ с пометкой TODO",
        "An answer marked TODO can't be published",
    ),
];

/// Xabar ichidagi bo'laklar (dinamik qismlar, entity nomlari)
const FRAGMENTS: &[(&str, &str, &str)] = &[
    ("o'qituvchi band", "преподаватель занят", "teacher is busy"),
    ("xona band", "аудитория занята", "room is busy"),
    ("o'rin", "мест", "seats"),
    ("1..7 bo'lishi kerak", "должно быть 1..7", "must be 1..7"),
    ("O'quvchi", "Ученик", "Student"),
    ("Odam", "Человек", "Person"),
    ("Kurs", "Курс", "Course"),
    ("Rasm", "Изображение", "Image"),
    ("Case", "Кейс", "Case"),
    ("Sessiya", "Сессия", "Session"),
    ("Rejalashtirilgan o'chirish", "Запланированное удаление", "Scheduled deletion"),
    ("Kalit", "Ключ", "Key"),
    ("Guruh", "Группа", "Group"),
    ("Dars", "Занятие", "Lesson"),
    ("To'lov", "Платёж", "Payment"),
    ("Lid", "Заявка", "Lead"),
    ("Suhbat", "Диалог", "Conversation"),
    ("Audio fayl", "Аудиофайл", "Audio file"),
    ("Audio", "Аудио", "Audio"),
    ("Agent", "Агент", "Agent"),
];

fn pick<'a>(lang: Lang, row: &(&'a str, &'a str, &'a str)) -> &'a str {
    match lang {
        Lang::Uz => row.0,
        Lang::Ru => row.1,
        Lang::En => row.2,
    }
}

fn fragments(lang: Lang, s: &str) -> String {
    let mut out = s.to_string();
    for row in FRAGMENTS {
        out = out.replace(row.0, pick(lang, row));
    }
    out
}

/// O'zbekcha xabarni `lang` ga tarjima qiladi. Topilmasa — o'zgarishsiz (uz) qaytaradi.
pub fn translate(lang: Lang, uz: &str) -> String {
    if lang == Lang::Uz {
        return uz.to_string();
    }
    // validator: "field: xabar, field2: xabar2" — har bir qismni alohida
    if uz.contains(": ")
        && uz.split(", ").all(|p| {
            p.split_once(": ")
                .is_some_and(|(f, _)| f.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        })
    {
        return uz
            .split(", ")
            .map(|p| {
                let (f, m) = p.split_once(": ").unwrap();
                format!("{f}: {}", translate(lang, m))
            })
            .collect::<Vec<_>>()
            .join(", ");
    }
    for row in MESSAGES {
        match row.0.split_once("{}") {
            None if row.0 == uz => return pick(lang, row).to_string(),
            Some((pre, post)) if uz.starts_with(pre) && uz.ends_with(post) && uz.len() >= pre.len() + post.len() => {
                let middle = &uz[pre.len()..uz.len() - post.len()];
                return pick(lang, row).replace("{}", &fragments(lang, middle));
            }
            _ => {}
        }
    }
    uz.to_string()
}

pub fn t(uz: &str) -> String {
    translate(current(), uz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_language() {
        assert_eq!(Lang::from_accept_language("ru-RU,ru;q=0.9,en;q=0.8"), Lang::Ru);
        assert_eq!(Lang::from_accept_language("de-DE,en;q=0.5"), Lang::En);
        assert_eq!(Lang::from_accept_language("fr"), Lang::Uz);
    }

    #[test]
    fn exact_and_templates() {
        assert_eq!(translate(Lang::Ru, "Guruh yopilgan"), "Группа закрыта");
        assert_eq!(translate(Lang::En, "Kurs topilmadi"), "Course not found");
        assert_eq!(
            translate(Lang::Ru, "Guruh to'lgan (15 o'rin)"),
            "Группа заполнена (15 мест)"
        );
        assert_eq!(
            translate(Lang::En, "Jadval to'qnashuvi: 2027-01-04 — FE-1 (o'qituvchi band)"),
            "Schedule conflict: 2027-01-04 — FE-1 (teacher is busy)"
        );
        assert_eq!(
            translate(Lang::En, "full_name: Ism kamida 2 harf"),
            "full_name: Name must be at least 2 letters"
        );
        assert_eq!(translate(Lang::Uz, "Guruh yopilgan"), "Guruh yopilgan");
    }

    /// Kodda ishlatilgan har bir o'zbekcha xabar jadvalda bo'lishi kerak
    #[test]
    fn all_messages_translated() {
        let src = [
            include_str!("error.rs"),
            include_str!("modules/agent/crud.rs"),
            include_str!("modules/agent/rest.rs"),
            include_str!("modules/agent/run.rs"),
            include_str!("modules/agent/socket.rs"),
            include_str!("modules/api_keys.rs"),
            include_str!("modules/auth.rs"),
            include_str!("modules/two_factor.rs"),
            include_str!("modules/captcha.rs"),
            include_str!("modules/cases/service.rs"),
            include_str!("modules/chat.rs"),
            include_str!("modules/faq.rs"),
            include_str!("modules/courses.rs"),
            include_str!("modules/groups.rs"),
            include_str!("modules/leads.rs"),
            include_str!("modules/lesson_audio.rs"),
            include_str!("modules/lesson_assist.rs"),
            include_str!("modules/lesson_chat.rs"),
            include_str!("modules/lesson_plan.rs"),
            include_str!("modules/lessons.rs"),
            include_str!("modules/notifications.rs"),
            include_str!("modules/payments/http.rs"),
            include_str!("modules/payments/service.rs"),
            include_str!("modules/persons.rs"),
            include_str!("modules/public.rs"),
            include_str!("modules/students.rs"),
            include_str!("domain/schedule.rs"),
        ]
        .join("\n");
        let mut missing = vec![];
        for marker in [
            "bad(\"",
            "Conflict(\"",
            "Captcha(\"",
            "TooManyRequests(\"",
            "message = \"",
            "BAD_CREDENTIALS: &str = \"",
        ] {
            for part in src.split(marker).skip(1) {
                let msg = part.split('"').next().unwrap();
                if msg.contains('|') || msg.contains('{') {
                    continue; // texnik (enum ro'yxati) yoki format!
                }
                if translate(Lang::En, msg) == msg {
                    missing.push(msg.to_string());
                }
            }
        }
        assert!(missing.is_empty(), "Tarjimasi yo'q xabarlar: {missing:#?}");
    }
}
