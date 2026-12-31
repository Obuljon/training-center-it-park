//! Sof hisob-kitob: to'lovlarni davrlarga taqsimlash. Baza va HTTP'siz.

use chrono::{Duration, NaiveDate};
use serde::Serialize;
use uuid::Uuid;

use super::GRACE_DAYS;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct PeriodRow {
    pub enrollment_id: Uuid,
    pub group_id: Uuid,
    pub group_name: String,
    pub period_no: i32,
    pub period_start: NaiveDate,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Period {
    #[serde(flatten)]
    pub row: PeriodRow,
    pub paid: i64,
    pub due: i64,
    /// Muddati o'tgan (davr boshidan GRACE_DAYS o'tgan) va to'lanmagan
    pub overdue: bool,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Balance {
    pub charged: i64,
    pub paid: i64,
    /// Hozirgacha hisoblangan, lekin to'lanmagan jami summa
    pub debt: i64,
    /// Shundan muddati o'tganlari
    pub overdue: i64,
    /// Hisoblangandan ortiq to'langan summa (keyingi davrlarga o'tadi)
    pub advance: i64,
    /// Eng eski muddati o'tgan davr boshlanganiga necha kun bo'lgan
    pub days_overdue: i64,
}

/// To'lovlarni eng eski davrdan boshlab taqsimlaydi. `rows` davr boshlanishi bo'yicha tartiblangan bo'lishi shart.
pub fn allocate(rows: Vec<PeriodRow>, paid_total: i64, today: NaiveDate) -> (Vec<Period>, Balance) {
    let mut left = paid_total.max(0);
    let mut periods = Vec::with_capacity(rows.len());
    let (mut charged, mut debt, mut overdue, mut oldest) = (0i64, 0i64, 0i64, None::<NaiveDate>);
    for row in rows {
        let paid = left.min(row.amount);
        left -= paid;
        let due = row.amount - paid;
        let is_overdue = due > 0 && row.period_start + Duration::days(GRACE_DAYS) <= today;
        charged += row.amount;
        debt += due;
        if is_overdue {
            overdue += due;
            oldest = Some(oldest.map_or(row.period_start, |o: NaiveDate| o.min(row.period_start)));
        }
        periods.push(Period {
            row,
            paid,
            due,
            overdue: is_overdue,
        });
    }
    let days_overdue = oldest.map_or(0, |d| (today - d).num_days().max(0));
    (
        periods,
        Balance {
            charged,
            paid: paid_total.max(0),
            debt,
            overdue,
            advance: left,
            days_overdue,
        },
    )
}
