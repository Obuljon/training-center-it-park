//! Ota-onaga yuboriladigan xabar matnlari (o'zbek tilida).
//! Bir xil matn ham Telegram'ga matn sifatida, ham TTS orqali ovozli xabar sifatida ketadi,
//! shuning uchun ovoz chiqarib o'qishga qulay, emoji va qisqartmalarsiz yoziladi.

use chrono::{Datelike, NaiveDate, NaiveTime};

const MONTHS: [&str; 12] = [
    "yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr",
    "noyabr", "dekabr",
];

pub fn uz_date(d: NaiveDate) -> String {
    format!("{}-{}", d.day(), MONTHS[d.month0() as usize])
}

pub struct AbsenceMessage<'a> {
    pub parent_name: &'a str,
    pub student_name: &'a str,
    pub course_name: &'a str,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub center_name: &'a str,
}

pub fn absence_text(m: &AbsenceMessage) -> String {
    format!(
        "Assalomu alaykum, {parent}. Farzandingiz {student} bugun, {date} kuni soat {time} da boshlangan \
«{course}» darsiga kelmadi. Iltimos, sababini bilib, biz bilan bog'laning. Hurmat bilan, {center}.",
        parent = m.parent_name,
        student = m.student_name,
        date = uz_date(m.date),
        time = m.start_time.format("%H:%M"),
        course = m.course_name,
        center = m.center_name,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_contains_key_parts() {
        let t = absence_text(&AbsenceMessage {
            parent_name: "Karimova Dilnoza",
            student_name: "Karimov Aziz",
            course_name: "Frontend",
            date: "2027-01-06".parse().unwrap(),
            start_time: "14:00".parse().unwrap(),
            center_name: "IT Park o'quv markazi",
        });
        assert!(t.contains("Karimov Aziz"));
        assert!(t.contains("6-yanvar"));
        assert!(t.contains("14:00"));
        assert!(t.contains("«Frontend»"));
    }
}
