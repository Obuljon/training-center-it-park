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
        "Login 3–32 belgi: kichik lotin harflar, raqamlar, _ yoki .",
        "Логин 3–32 символа: строчные латинские буквы, цифры, _ или .",
        "Login must be 3–32 characters: lowercase latin letters, digits, _ or .",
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
        "Yo'qlama faqat dars kuni qilinadi. Tuzatish uchun managerga murojaat qiling",
        "Отметка посещаемости доступна только в день занятия. Для исправления обратитесь к менеджеру",
        "Attendance can only be taken on the lesson day. Ask a manager to correct it",
    ),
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
    ("Guruh", "Группа", "Group"),
    ("Dars", "Занятие", "Lesson"),
    ("Lid", "Заявка", "Lead"),
    ("Suhbat", "Диалог", "Conversation"),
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
            include_str!("modules/auth.rs"),
            include_str!("modules/captcha.rs"),
            include_str!("modules/chat.rs"),
            include_str!("modules/faq.rs"),
            include_str!("modules/courses.rs"),
            include_str!("modules/groups.rs"),
            include_str!("modules/leads.rs"),
            include_str!("modules/lessons.rs"),
            include_str!("modules/notifications.rs"),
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
