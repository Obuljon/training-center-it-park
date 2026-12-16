//! Guruhga start berilganda dars kunlarini hisoblash.
//!
//! Qoida: `start_date` dan boshlab kalendarni kunma-kun aylanamiz; hafta kuni `week_days`
//! ichida bo'lsa va bayram bo'lmasa — dars. `total_lessons` ga yetganda to'xtaymiz.
//! Shu sababli bayram tufayli tushib qolgan dars avtomatik oxiriga suriladi.

use std::collections::HashSet;

use chrono::{Datelike, Duration, NaiveDate};

/// Cheksiz aylanib qolmaslik uchun (masalan, week_days bo'sh bo'lsa) — 3 yil
const MAX_SPAN_DAYS: i64 = 366 * 3;

#[derive(Debug, PartialEq, Eq)]
pub enum ScheduleError {
    NoWeekDays,
    InvalidWeekDay(i16),
    TooLong,
}

impl std::fmt::Display for ScheduleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoWeekDays => write!(f, "Hafta kunlari tanlanmagan"),
            Self::InvalidWeekDay(d) => write!(f, "Noto'g'ri hafta kuni: {d} (1..7 bo'lishi kerak)"),
            Self::TooLong => write!(f, "Darslar 3 yildan oshib ketdi — sozlamalarni tekshiring"),
        }
    }
}

/// `week_days`: 1 = Dushanba ... 7 = Yakshanba (ISO)
pub fn generate_lesson_dates(
    start: NaiveDate,
    week_days: &[i16],
    total_lessons: usize,
    holidays: &HashSet<NaiveDate>,
) -> Result<Vec<NaiveDate>, ScheduleError> {
    if week_days.is_empty() {
        return Err(ScheduleError::NoWeekDays);
    }
    if let Some(bad) = week_days.iter().find(|d| !(1..=7).contains(*d)) {
        return Err(ScheduleError::InvalidWeekDay(*bad));
    }
    let days: HashSet<u32> = week_days.iter().map(|d| *d as u32).collect();

    let mut out = Vec::with_capacity(total_lessons);
    let mut date = start;
    let limit = start + Duration::days(MAX_SPAN_DAYS);
    while out.len() < total_lessons {
        if date > limit {
            return Err(ScheduleError::TooLong);
        }
        if days.contains(&date.weekday().number_from_monday()) && !holidays.contains(&date) {
            out.push(date);
        }
        date += Duration::days(1);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn mon_wed_fri() {
        // 2027-01-04 — Dushanba
        let dates = generate_lesson_dates(d("2027-01-04"), &[1, 3, 5], 6, &HashSet::new()).unwrap();
        assert_eq!(
            dates,
            vec![
                d("2027-01-04"),
                d("2027-01-06"),
                d("2027-01-08"),
                d("2027-01-11"),
                d("2027-01-13"),
                d("2027-01-15")
            ]
        );
    }

    #[test]
    fn start_in_middle_of_week() {
        // Payshanba kuni start, darslar Du/Chor/Ju
        let dates = generate_lesson_dates(d("2027-01-07"), &[1, 3, 5], 3, &HashSet::new()).unwrap();
        assert_eq!(
            dates,
            vec![d("2027-01-08"), d("2027-01-11"), d("2027-01-13")]
        );
    }

    #[test]
    fn holiday_is_skipped_and_lesson_moves_to_end() {
        let holidays: HashSet<_> = [d("2027-01-06")].into();
        let dates = generate_lesson_dates(d("2027-01-04"), &[1, 3, 5], 3, &holidays).unwrap();
        assert_eq!(
            dates,
            vec![d("2027-01-04"), d("2027-01-08"), d("2027-01-11")]
        );
    }

    #[test]
    fn validation() {
        assert_eq!(
            generate_lesson_dates(d("2027-01-04"), &[], 3, &HashSet::new()),
            Err(ScheduleError::NoWeekDays)
        );
        assert_eq!(
            generate_lesson_dates(d("2027-01-04"), &[0], 3, &HashSet::new()),
            Err(ScheduleError::InvalidWeekDay(0))
        );
    }
}
