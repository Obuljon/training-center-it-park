//! Ota-onaga yuboriladigan xabar matnlari — 3 tilda (uz / ru / en).
//! Bir xil matn ham Telegram'ga matn sifatida, ham TTS orqali ovozli xabar sifatida ketadi,
//! shuning uchun ovoz chiqarib o'qishga qulay, emoji va qisqartmalarsiz yoziladi.

use chrono::{Datelike, NaiveDate, NaiveTime};

use crate::i18n::Lang;

const MONTHS_UZ: [&str; 12] = [
    "yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr", "noyabr", "dekabr",
];
const MONTHS_RU: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];
const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub fn human_date(lang: Lang, d: NaiveDate) -> String {
    let m = d.month0() as usize;
    match lang {
        Lang::Uz => format!("{}-{}", d.day(), MONTHS_UZ[m]),
        Lang::Ru => format!("{} {}", d.day(), MONTHS_RU[m]),
        Lang::En => format!("{} {}", MONTHS_EN[m], d.day()),
    }
}

pub struct AbsenceMessage<'a> {
    pub lang: Lang,
    pub parent_name: &'a str,
    pub student_name: &'a str,
    pub course_name: &'a str,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub center_name: &'a str,
}

pub fn absence_text(m: &AbsenceMessage) -> String {
    let date = human_date(m.lang, m.date);
    let time = m.start_time.format("%H:%M");
    let (p, s, c, n) = (m.parent_name, m.student_name, m.course_name, m.center_name);
    match m.lang {
        Lang::Uz => format!(
            "Assalomu alaykum, {p}. Farzandingiz {s} bugun, {date} kuni soat {time} da boshlangan «{c}» darsiga kelmadi. \
Iltimos, sababini bilib, biz bilan bog'laning. Hurmat bilan, {n}."
        ),
        Lang::Ru => format!(
            "Здравствуйте, {p}. Ваш ребёнок {s} сегодня, {date}, не пришёл на занятие «{c}», которое началось в {time}. \
Пожалуйста, уточните причину и свяжитесь с нами. С уважением, {n}."
        ),
        Lang::En => format!(
            "Hello, {p}. Your child {s} did not attend today's «{c}» lesson, which started at {time} on {date}. \
Please find out the reason and contact us. Best regards, {n}."
        ),
    }
}

pub struct PaymentMessage<'a> {
    pub lang: Lang,
    pub parent_name: &'a str,
    pub student_name: &'a str,
    /// Muddati o'tgan summa (butun so'm)
    pub amount: i64,
    pub center_name: &'a str,
}

/// 300000 → "300 000"
pub fn group_digits(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// To'lov muddati o'tgani haqida ota-onaga eslatma (matn ham, ovoz ham shundan)
pub fn payment_text(m: &PaymentMessage) -> String {
    let amount = group_digits(m.amount);
    let (p, s, n) = (m.parent_name, m.student_name, m.center_name);
    match m.lang {
        Lang::Uz => format!(
            "Assalomu alaykum, {p}. Farzandingiz {s} uchun oylik to'lov muddati o'tgan. Qarz summasi {amount} so'm. \
Iltimos, to'lovni amalga oshirib qo'ying. Hurmat bilan, {n}."
        ),
        Lang::Ru => format!(
            "Здравствуйте, {p}. По оплате обучения вашего ребёнка {s} есть просрочка. Сумма задолженности {amount} сум. \
Пожалуйста, внесите оплату. С уважением, {n}."
        ),
        Lang::En => format!(
            "Hello, {p}. The monthly tuition for your child {s} is overdue. The outstanding amount is {amount} UZS. \
Please make the payment. Best regards, {n}."
        ),
    }
}

pub struct CaseMessage<'a> {
    pub lang: Lang,
    pub parent_name: &'a str,
    pub student_name: &'a str,
    pub course_name: &'a str,
    /// Ketma-ket qoldirilgan darslar soni
    pub absent_count: i64,
    pub center_name: &'a str,
}

/// Ketma-ket dars qoldirganda ota-onaga birinchi xabar (LLM bo'lmasa shu shablon ketadi)
pub fn case_text(m: &CaseMessage) -> String {
    let (p, s, c, n, k) = (m.parent_name, m.student_name, m.course_name, m.center_name, m.absent_count);
    match m.lang {
        Lang::Uz => format!(
            "Assalomu alaykum, {p}. Farzandingiz {s} «{c}» kursining ketma-ket {k} ta darsiga kelmadi. \
Hammasi yaxshimi? Iltimos, sababini yozib yuboring, imkon qadar yordam beramiz. Hurmat bilan, {n}."
        ),
        Lang::Ru => format!(
            "Здравствуйте, {p}. Ваш ребёнок {s} пропустил {k} занятия подряд на курсе «{c}». \
Всё ли в порядке? Пожалуйста, напишите причину, мы постараемся помочь. С уважением, {n}."
        ),
        Lang::En => format!(
            "Hello, {p}. Your child {s} has missed {k} lessons in a row of the «{c}» course. \
Is everything all right? Please write the reason and we will try to help. Best regards, {n}."
        ),
    }
}

/// Ota-ona javobiga standart minnatdorchilik (LLM bo'lmasa)
pub fn case_thanks_text(lang: Lang, parent_name: &str, student_name: &str, center_name: &str) -> String {
    match lang {
        Lang::Uz => format!(
            "Rahmat, {parent_name}, javobingiz uchun. {student_name} darslarga qaytishi uchun yordam kerak bo'lsa, bizga yozing. Hurmat bilan, {center_name}."
        ),
        Lang::Ru => format!(
            "Спасибо за ответ, {parent_name}. Если {student_name} понадобится помощь, чтобы вернуться к занятиям, напишите нам. С уважением, {center_name}."
        ),
        Lang::En => format!(
            "Thank you for your reply, {parent_name}. If {student_name} needs help getting back to lessons, please write to us. Best regards, {center_name}."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(lang: Lang) -> String {
        absence_text(&AbsenceMessage {
            lang,
            parent_name: "Karimova Dilnoza",
            student_name: "Karimov Aziz",
            course_name: "Frontend",
            date: "2027-01-06".parse().unwrap(),
            start_time: "14:00".parse().unwrap(),
            center_name: "IT Park",
        })
    }

    #[test]
    fn three_languages() {
        let uz = msg(Lang::Uz);
        assert!(
            uz.contains("Karimov Aziz") && uz.contains("6-yanvar") && uz.contains("14:00") && uz.contains("«Frontend»")
        );
        assert!(msg(Lang::Ru).contains("6 января") && msg(Lang::Ru).contains("Здравствуйте"));
        assert!(msg(Lang::En).contains("January 6") && msg(Lang::En).starts_with("Hello"));
    }

    #[test]
    fn payment_reminder_has_amount_in_three_languages() {
        assert_eq!(group_digits(300000), "300 000");
        assert_eq!(group_digits(950), "950");
        assert_eq!(group_digits(1250000), "1 250 000");
        let m = |lang| {
            payment_text(&PaymentMessage {
                lang,
                parent_name: "Karimova Dilnoza",
                student_name: "Karimov Aziz",
                amount: 450000,
                center_name: "IT Park",
            })
        };
        assert!(m(Lang::Uz).contains("450 000 so'm") && m(Lang::Uz).contains("Karimov Aziz"));
        assert!(m(Lang::Ru).contains("450 000 сум") && m(Lang::Ru).starts_with("Здравствуйте"));
        assert!(m(Lang::En).contains("450 000 UZS") && m(Lang::En).starts_with("Hello"));
    }
}
