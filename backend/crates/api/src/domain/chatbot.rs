//! Kalitsiz ishlaydigan chatbot mantiqi (FaqProvider asosi): faqat ommaviy ma'lumot — kurslar,
//! ochiq guruhlar, FAQ va markaz kontaktlari — bo'yicha kalit so'z orqali javob tanlaydi.
//! DB'siz, sof funksiya: testlar shu yerda.
//!
//! Tartib: ariza niyati → aniq kurs nomi → narx → boshlanish sanasi → kontakt → FAQ
//! → kurslar ro'yxati → salomlashish → "topilmadi" (ariza/telefon taklifi).

use chrono::{NaiveDate, NaiveTime};
use serde::Serialize;

use crate::i18n::Lang;

#[derive(Debug, Clone)]
pub struct CourseInfo {
    pub name: String,
    pub slug: String,
    pub level: String,
    pub price: i64,
    pub total_lessons: i32,
    pub short_desc: String,
    /// To'liq tavsif (admin yozgan) — LLM kontekstiga qisqartirilgan holda beriladi
    pub description: String,
    /// Kurs dasturi: modullar va mavzular
    pub modules: Vec<ModuleInfo>,
}

#[derive(Debug, Clone)]
pub struct ModuleInfo {
    pub title: String,
    pub topics: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct GroupInfo {
    pub course_name: String,
    /// Guruh o'tadigan tuman (filial)
    pub district: Option<String>,
    pub start_date: NaiveDate,
    pub week_days: Vec<i16>,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub seats_left: i64,
}

#[derive(Debug, Clone)]
pub struct FaqEntry {
    pub question: String,
    pub answer: String,
    pub keywords: String,
}

#[derive(Debug, Clone, Default)]
pub struct ContactInfo {
    pub center_name: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub telegram: Option<String>,
    pub instagram: Option<String>,
}

/// Botga beriladigan yagona ma'lumot manbai. Bu yerga hech qachon shaxsiy ma'lumot qo'shilmaydi.
#[derive(Debug, Clone)]
pub struct PublicContext {
    pub lang: Lang,
    pub courses: Vec<CourseInfo>,
    pub groups: Vec<GroupInfo>,
    pub faq: Vec<FaqEntry>,
    pub contacts: ContactInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Intent {
    /// Chat ichida ariza mini-formasini ko'rsatish
    Lead,
}

/// Chatbot (agent) aniqlagan mehmon qiziqishi; bazaga `chat_interests` ga yoziladi
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interest {
    /// Mehmon aytgan qulay tuman (guruhlardagi nom bilan bir xil)
    pub district: Option<String>,
    /// Katalogdagi kurs slug'i (bo'lsa)
    pub course_slug: Option<String>,
    /// Yo'nalish nomi (kursi bo'lmasa ham)
    pub topic: String,
    /// 1..=3
    pub strength: i16,
    pub level: Option<String>,
    pub goal: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotReply {
    pub text: String,
    pub intent: Option<Intent>,
    pub interests: Vec<Interest>,
}

// ---------- matn yordamchilari ----------

/// Kichik harf, apostrof turlari → `'`, tinish belgilari → bo'sh joy
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'ʻ' | 'ʼ' | '‘' | '’' | '`' | '´' => '\'',
            'ё' => 'е',
            c if c.is_alphanumeric() || c == '\'' || c == '#' || c == '+' => c,
            _ => ' ',
        };
        out.push(c);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tokens(norm: &str) -> Vec<&str> {
    norm.split(' ').filter(|t| !t.is_empty()).collect()
}

/// `stem` bo'sh joyli bo'lsa — ibora sifatida qidiriladi, aks holda biror so'z shu bilan boshlanadi
fn matches_stem(norm: &str, toks: &[&str], stem: &str) -> bool {
    if stem.contains(' ') {
        format!(" {norm} ").contains(&format!(" {stem}"))
    } else {
        toks.iter().any(|t| t.starts_with(stem))
    }
}

fn has_any(norm: &str, toks: &[&str], stems: &[&str]) -> bool {
    stems.iter().any(|s| matches_stem(norm, toks, s))
}

const LEAD: &[&str] = &[
    "ariza", "yozil", "ro'yxatdan o't", "qatnash", "o'qimoqchi", "o'qishga kir", "запис", "заявк", "хочу учиться",
    "поступ", "apply", "sign up", "enrol", "register", "join",
];
const PRICE: &[&str] = &[
    "narx", "qancha", "necha pul", "pul", "so'm", "цен", "стоим", "сколько", "сто ит", "price", "cost", "fee", "how much",
];
const START: &[&str] = &[
    "qachon", "boshlan", "start", "jadval", "guruh", "когда", "начина", "начало", "старт", "расписан", "групп", "when",
    "schedule", "group", "begin",
];
const CONTACT: &[&str] = &[
    "manzil", "qayerda", "qayerga", "telefon", "aloqa", "bog'lan", "адрес", "где", "телефон", "контакт", "address",
    "where", "phone", "contact", "location",
];
const COURSES: &[&str] = &["kurs", "yo'nalish", "курс", "направлен", "course", "program"];
const GREETING: &[&str] = &["salom", "assalom", "привет", "здравств", "добрый", "hello", "hi", "hey", "good "];

/// Kurs nomidagi umumiy so'zlar — ular bo'yicha "aniq kurs" deb topilmaydi
const GENERIC_NAME_WORDS: &[&str] = &[
    "kurs", "kursi", "course", "курс", "dasturlash", "programming", "программирование", "asoslari", "basics", "основы",
    "and", "for", "va", "и", "для", "it",
];

// ---------- lokalizatsiya ----------

struct Texts {
    levels: [&'static str; 3],
    days: [&'static str; 7],
    currency: &'static str,
    per_month: &'static str,
    lessons: &'static str,
    seats: &'static str,
    no_courses: &'static str,
    courses_head: &'static str,
    prices_head: &'static str,
    groups_head: &'static str,
    no_groups: &'static str,
    next_group: &'static str,
    no_group_for_course: &'static str,
    lead: &'static str,
    greeting: &'static str,
    contacts_head: &'static str,
    no_contacts: &'static str,
    not_found: &'static str,
    call_us: &'static str,
    address: &'static str,
    phone: &'static str,
    more: &'static str,
}

const UZ: Texts = Texts {
    levels: ["Boshlang'ich", "O'rta", "Yuqori"],
    days: ["Du", "Se", "Ch", "Pa", "Ju", "Sh", "Ya"],
    currency: "so'm",
    per_month: "oyiga",
    lessons: "dars",
    seats: "bo'sh joy",
    no_courses: "Hozircha e'lon qilingan kurs yo'q. Ariza qoldiring — yangi guruh ochilganda menejer xabar beradi.",
    courses_head: "Hozir qabul ochiq kurslar:",
    prices_head: "Kurslarning oylik narxi:",
    groups_head: "Yaqin boshlanadigan guruhlar:",
    no_groups: "Hozircha qabul ochiq guruh yo'q. Ariza qoldiring — yangi guruh ochilganda birinchi bo'lib xabar olasiz.",
    next_group: "Yaqin guruh",
    no_group_for_course: "Bu kurs bo'yicha ochiq guruh hozircha yo'q — ariza qoldirsangiz, ochilganda xabar beramiz.",
    lead: "Ajoyib! Ism va telefon raqamingizni qoldiring — menejer siz bilan bog'lanib, mos guruhni tanlashga yordam beradi.",
    greeting: "Assalomu alaykum! Kurslar, narxlar, guruhlar yoki yozilish haqida so'rang.",
    contacts_head: "Biz bilan bog'lanish:",
    no_contacts: "Kontakt ma'lumotlari hali saytga kiritilmagan. Ariza qoldiring — menejer o'zi qo'ng'iroq qiladi.",
    not_found: "Bu savolga aniq javob topa olmadim. Ariza qoldiring — menejer barcha savollaringizga javob beradi.",
    call_us: "Yoki qo'ng'iroq qiling:",
    address: "Manzil",
    phone: "Telefon",
    more: "Batafsil: kurs sahifasida.",
};

const RU: Texts = Texts {
    levels: ["Начальный", "Средний", "Продвинутый"],
    days: ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"],
    currency: "сум",
    per_month: "в месяц",
    lessons: "занятий",
    seats: "свободных мест",
    no_courses: "Пока нет опубликованных курсов. Оставьте заявку — менеджер сообщит, когда откроется набор.",
    courses_head: "Курсы с открытым набором:",
    prices_head: "Стоимость курсов в месяц:",
    groups_head: "Ближайшие группы:",
    no_groups: "Сейчас нет групп с открытым набором. Оставьте заявку — вы узнаете о новой группе первыми.",
    next_group: "Ближайшая группа",
    no_group_for_course: "По этому курсу пока нет открытых групп — оставьте заявку, и мы сообщим об открытии.",
    lead: "Отлично! Оставьте имя и телефон — менеджер свяжется с вами и поможет подобрать группу.",
    greeting: "Здравствуйте! Спросите о курсах, ценах, группах или записи.",
    contacts_head: "Как с нами связаться:",
    no_contacts: "Контакты пока не добавлены на сайт. Оставьте заявку — менеджер сам вам позвонит.",
    not_found: "Не нашёл точного ответа на этот вопрос. Оставьте заявку — менеджер ответит на все вопросы.",
    call_us: "Или позвоните:",
    address: "Адрес",
    phone: "Телефон",
    more: "Подробнее — на странице курса.",
};

const EN: Texts = Texts {
    levels: ["Beginner", "Intermediate", "Advanced"],
    days: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    currency: "UZS",
    per_month: "per month",
    lessons: "lessons",
    seats: "free seats",
    no_courses: "No courses are published yet. Leave a request and a manager will let you know when enrolment opens.",
    courses_head: "Courses open for enrolment:",
    prices_head: "Monthly course prices:",
    groups_head: "Upcoming groups:",
    no_groups: "There are no groups open for enrolment right now. Leave a request and you will hear about the next one first.",
    next_group: "Next group",
    no_group_for_course: "There is no open group for this course yet. Leave a request and we will tell you when one opens.",
    lead: "Great! Leave your name and phone number and a manager will contact you to help you pick a group.",
    greeting: "Hello! Ask me about courses, prices, groups or how to enrol.",
    contacts_head: "How to reach us:",
    no_contacts: "Contact details haven't been added to the site yet. Leave a request and a manager will call you.",
    not_found: "I couldn't find an exact answer to that. Leave a request and a manager will answer all your questions.",
    call_us: "Or call us:",
    address: "Address",
    phone: "Phone",
    more: "More details on the course page.",
};

fn texts(lang: Lang) -> &'static Texts {
    match lang {
        Lang::Uz => &UZ,
        Lang::Ru => &RU,
        Lang::En => &EN,
    }
}

/// Ariza formasini taklif qiluvchi matn (LLM faqat tool chaqirib, matn yozmagan holat uchun ham)
pub fn lead_text(lang: Lang) -> &'static str {
    texts(lang).lead
}

/// Bot javobi ostidagi tez savol tugmalari
pub fn suggestions(lang: Lang) -> Vec<String> {
    let s: [&str; 4] = match lang {
        Lang::Uz => ["Qaysi kurslar bor?", "Narxi qancha?", "Qachon boshlanadi?", "Ariza qoldirish"],
        Lang::Ru => ["Какие есть курсы?", "Сколько стоит?", "Когда старт?", "Оставить заявку"],
        Lang::En => ["What courses are there?", "How much does it cost?", "When does it start?", "Apply now"],
    };
    s.iter().map(|x| x.to_string()).collect()
}

pub fn money(lang: Lang, v: i64) -> String {
    let digits = v.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    if v < 0 {
        out.insert(0, '-');
    }
    format!("{out} {}", texts(lang).currency)
}

fn level(lang: Lang, l: &str) -> &'static str {
    let t = texts(lang);
    match l {
        "intermediate" => t.levels[1],
        "advanced" => t.levels[2],
        _ => t.levels[0],
    }
}

fn days(lang: Lang, d: &[i16]) -> String {
    let t = texts(lang);
    d.iter()
        .filter_map(|x| usize::try_from(*x - 1).ok().and_then(|i| t.days.get(i)))
        .copied()
        .collect::<Vec<_>>()
        .join(", ")
}

fn group_line(lang: Lang, g: &GroupInfo, with_course: bool) -> String {
    let t = texts(lang);
    let mut head = if with_course { format!("{} — ", g.course_name) } else { String::new() };
    if let Some(d) = &g.district {
        head.push_str(&format!("{d}, "));
    }
    format!(
        "• {head}{}, {} {}–{}, {} {}",
        g.start_date.format("%d.%m.%Y"),
        days(lang, &g.week_days),
        g.start_time.format("%H:%M"),
        g.end_time.format("%H:%M"),
        g.seats_left,
        t.seats
    )
}

fn contact_lines(lang: Lang, c: &ContactInfo) -> Vec<String> {
    let t = texts(lang);
    let mut v = vec![];
    if let Some(a) = &c.address {
        v.push(format!("{}: {a}", t.address));
    }
    if let Some(p) = &c.phone {
        v.push(format!("{}: {p}", t.phone));
    }
    if let Some(x) = &c.telegram {
        v.push(format!("Telegram: {x}"));
    }
    if let Some(x) = &c.instagram {
        v.push(format!("Instagram: {x}"));
    }
    if let Some(x) = &c.email {
        v.push(format!("E-mail: {x}"));
    }
    v
}

// ---------- asosiy funksiya ----------

/// FAQ bo'yicha moslik: xabardagi nechta so'z biror kalit so'zga mos keldi
fn faq_score(toks: &[&str], norm: &str, entry: &FaqEntry) -> usize {
    let kws: Vec<String> = entry
        .keywords
        .split(',')
        .map(normalize)
        .filter(|k| !k.is_empty())
        .collect();
    let mut score = toks
        .iter()
        .filter(|t| {
            kws.iter().any(|k| {
                !k.contains(' ') && (t.starts_with(k.as_str()) || (t.chars().count() >= 4 && k.starts_with(**t)))
            })
        })
        .count();
    score += kws.iter().filter(|k| k.contains(' ') && matches_stem(norm, toks, k)).count();
    score
}

fn mentioned_course<'a>(ctx: &'a PublicContext, toks: &[&str]) -> Option<&'a CourseInfo> {
    ctx.courses.iter().find(|c| {
        let name = normalize(&c.name);
        let slug = c.slug.replace('-', " ");
        tokens(&name)
            .into_iter()
            .chain(slug.split(' '))
            .filter(|w| w.chars().count() >= 3 && !GENERIC_NAME_WORDS.contains(w))
            .any(|w| toks.iter().any(|t| *t == w || (w.chars().count() >= 4 && t.starts_with(w))))
    })
}

pub fn faq_answer(ctx: &PublicContext, message: &str) -> BotReply {
    let lang = ctx.lang;
    let t = texts(lang);
    let norm = normalize(message);
    let toks = tokens(&norm);
    let reply = |text: String| BotReply { text, intent: None, interests: vec![] };

    if toks.is_empty() {
        return reply(t.greeting.to_string());
    }
    // Telefon raqamini chatga yozgan bo'lsa (u allaqachon yashirilgan) — formaga yo'naltiramiz
    if has_any(&norm, &toks, LEAD) || message.contains(crate::domain::redact::PHONE_MASK) {
        return BotReply { text: t.lead.to_string(), intent: Some(Intent::Lead), interests: vec![] };
    }
    if let Some(c) = mentioned_course(ctx, &toks) {
        let mut text = format!(
            "{} — {}, {} {}, {} {}.",
            c.name,
            level(lang, &c.level),
            c.total_lessons,
            t.lessons,
            money(lang, c.price),
            t.per_month
        );
        if !c.short_desc.trim().is_empty() {
            text.push_str(&format!("\n{}", c.short_desc.trim()));
        }
        match ctx.groups.iter().find(|g| g.course_name == c.name) {
            Some(g) => text.push_str(&format!("\n{}:\n{}", t.next_group, group_line(lang, g, false))),
            None => text.push_str(&format!("\n{}", t.no_group_for_course)),
        }
        text.push_str(&format!("\n{}", t.more));
        return reply(text);
    }
    if has_any(&norm, &toks, PRICE) {
        if ctx.courses.is_empty() {
            return reply(t.no_courses.to_string());
        }
        let lines: Vec<String> = ctx
            .courses
            .iter()
            .take(10)
            .map(|c| format!("• {} — {} {}", c.name, money(lang, c.price), t.per_month))
            .collect();
        return reply(format!("{}\n{}", t.prices_head, lines.join("\n")));
    }
    if has_any(&norm, &toks, START) {
        if ctx.groups.is_empty() {
            return reply(t.no_groups.to_string());
        }
        let lines: Vec<String> = ctx.groups.iter().take(6).map(|g| group_line(lang, g, true)).collect();
        return reply(format!("{}\n{}", t.groups_head, lines.join("\n")));
    }
    if has_any(&norm, &toks, CONTACT) {
        let lines = contact_lines(lang, &ctx.contacts);
        if lines.is_empty() {
            return reply(t.no_contacts.to_string());
        }
        return reply(format!("{}\n{}", t.contacts_head, lines.join("\n")));
    }

    // "kurs", "salom" kabi umumiy so'zlar FAQ'ni tanlashda hisobga olinmaydi
    let specific: Vec<&str> = toks
        .iter()
        .copied()
        .filter(|t| !COURSES.iter().chain(GREETING).any(|s| !s.contains(' ') && t.starts_with(s)))
        .collect();
    let best = ctx
        .faq
        .iter()
        .map(|f| (faq_score(&specific, &norm, f), f))
        .filter(|(s, _)| *s > 0)
        .max_by_key(|(s, _)| *s);
    if let Some((_, f)) = best {
        return reply(f.answer.clone());
    }
    if has_any(&norm, &toks, COURSES) {
        if ctx.courses.is_empty() {
            return reply(t.no_courses.to_string());
        }
        let lines: Vec<String> = ctx
            .courses
            .iter()
            .take(10)
            .map(|c| format!("• {} ({}, {} {})", c.name, level(lang, &c.level), c.total_lessons, t.lessons))
            .collect();
        return reply(format!("{}\n{}", t.courses_head, lines.join("\n")));
    }
    if toks.len() <= 4 && has_any(&norm, &toks, GREETING) {
        return reply(t.greeting.to_string());
    }
    let mut text = t.not_found.to_string();
    if let Some(p) = &ctx.contacts.phone {
        text.push_str(&format!(" {} {p}", t.call_us));
    }
    reply(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(lang: Lang) -> PublicContext {
        PublicContext {
            lang,
            courses: vec![
                CourseInfo {
                    name: "Frontend (React)".into(),
                    slug: "frontend-react".into(),
                    level: "beginner".into(),
                    price: 800_000,
                    total_lessons: 48,
                    short_desc: "Noldan React".into(),
                    description: String::new(),
                    modules: vec![],
                },
                CourseInfo {
                    name: "Python backend".into(),
                    slug: "python-backend".into(),
                    level: "intermediate".into(),
                    price: 1_200_000,
                    total_lessons: 60,
                    short_desc: String::new(),
                    description: String::new(),
                    modules: vec![],
                },
            ],
            groups: vec![GroupInfo {
                course_name: "Frontend (React)".into(),
                district: None,
                start_date: NaiveDate::from_ymd_opt(2027, 1, 11).unwrap(),
                week_days: vec![1, 3, 5],
                start_time: NaiveTime::from_hms_opt(14, 0, 0).unwrap(),
                end_time: NaiveTime::from_hms_opt(16, 0, 0).unwrap(),
                seats_left: 4,
            }],
            faq: vec![
                FaqEntry {
                    question: "Ota-onalar qanday xabar oladi?".into(),
                    answer: "FAQ: ota-ona".into(),
                    keywords: "ota-ona, davomat, telegram, родител, parent".into(),
                },
                FaqEntry {
                    question: "Tajribam yo'q".into(),
                    answer: "FAQ: daraja".into(),
                    keywords: "daraja, tajriba, noldan, опыт, experience".into(),
                },
            ],
            contacts: ContactInfo {
                center_name: "IT Park".into(),
                phone: Some("+998 00 000 00 00".into()),
                ..Default::default()
            },
        }
    }

    #[test]
    fn normalize_apostrophes_and_punctuation() {
        assert_eq!(normalize("Ro‘yxatdan  O`TISH?!"), "ro'yxatdan o'tish");
        assert_eq!(normalize("Ещё, курсы."), "еще курсы");
    }

    #[test]
    fn quick_questions_in_three_languages() {
        for lang in [Lang::Uz, Lang::Ru, Lang::En] {
            let c = ctx(lang);
            let s = suggestions(lang);
            let courses = faq_answer(&c, &s[0]);
            assert!(courses.text.contains("Python backend"), "{lang:?}: {}", courses.text);
            let price = faq_answer(&c, &s[1]);
            assert!(price.text.contains("1 200 000"), "{lang:?}: {}", price.text);
            let start = faq_answer(&c, &s[2]);
            assert!(start.text.contains("11.01.2027"), "{lang:?}: {}", start.text);
            assert_eq!(faq_answer(&c, &s[3]).intent, Some(Intent::Lead), "{lang:?}");
        }
    }

    #[test]
    fn lead_intent() {
        let c = ctx(Lang::Uz);
        assert_eq!(faq_answer(&c, "Kursga yozilmoqchiman").intent, Some(Intent::Lead));
        assert_eq!(faq_answer(&ctx(Lang::Ru), "Хочу записаться").intent, Some(Intent::Lead));
        assert_eq!(faq_answer(&ctx(Lang::En), "How do I sign up?").intent, Some(Intent::Lead));
        assert_eq!(faq_answer(&c, "Narxi qancha?").intent, None);
        assert_eq!(faq_answer(&c, "Raqamim [telefon]").intent, Some(Intent::Lead));
    }

    #[test]
    fn specific_course() {
        let r = faq_answer(&ctx(Lang::Uz), "React kursi haqida aytib bering");
        assert!(r.text.starts_with("Frontend (React)"), "{}", r.text);
        assert!(r.text.contains("800 000 so'm"));
        assert!(r.text.contains("Du, Ch, Ju 14:00–16:00"), "{}", r.text);
        let r = faq_answer(&ctx(Lang::En), "python price?");
        assert!(r.text.contains("1 200 000 UZS"), "{}", r.text);
        assert!(r.text.contains("no open group"), "{}", r.text);
    }

    #[test]
    fn faq_match() {
        assert_eq!(faq_answer(&ctx(Lang::Uz), "Ota-onaga davomat qanday boradi").text, "FAQ: ota-ona");
        assert_eq!(faq_answer(&ctx(Lang::Uz), "Tajribam yo'q, qaysi kursdan boshlay?").text, "FAQ: daraja");
    }

    #[test]
    fn contacts_and_fallback() {
        let r = faq_answer(&ctx(Lang::Uz), "Manzilingiz qayerda?");
        assert!(r.text.contains("+998 00 000 00 00"), "{}", r.text);
        let r = faq_answer(&ctx(Lang::Uz), "Ob-havo qanday bugun?");
        assert!(r.text.starts_with("Bu savolga aniq javob topa olmadim"), "{}", r.text);
        assert!(r.text.contains("+998 00 000 00 00"));
        assert_eq!(r.intent, None);
    }

    #[test]
    fn empty_data() {
        let mut c = ctx(Lang::Ru);
        c.courses.clear();
        c.groups.clear();
        assert!(faq_answer(&c, "Какие есть курсы?").text.starts_with("Пока нет"));
        assert!(faq_answer(&c, "Когда старт?").text.starts_with("Сейчас нет групп"));
    }

    #[test]
    fn money_format() {
        assert_eq!(money(Lang::Uz, 800_000), "800 000 so'm");
        assert_eq!(money(Lang::Ru, 1_200_000), "1 200 000 сум");
        assert_eq!(money(Lang::En, 999), "999 UZS");
    }
}
