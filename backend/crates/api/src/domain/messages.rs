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
}
