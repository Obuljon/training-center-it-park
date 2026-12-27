//! To'lovlar: qarzdorlar, hisob-kitob, to'lov kiritish va qarz eslatmasi.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::NaiveDate;
use serde_json::{Value, json};

use crate::modules::payments;

use super::*;

pub(super) struct ListDebtors;

impl Tool for ListDebtors {
    fn name(&self) -> &'static str {
        "list_debtors"
    }
    fn description(&self) -> &'static str {
        "Students with overdue payments and the overdue amounts."
    }
    fn parameters(&self) -> Value {
        object(json!({}), &[])
    }
    fn run<'a>(&'a self, cx: &'a Cx, _: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let (st, user) = owned(cx);
            val(payments::debtors(user, State(st)).await)
        })
    }
}

pub(super) struct GetStudentBilling;

impl Tool for GetStudentBilling {
    fn name(&self) -> &'static str {
        "get_student_billing"
    }
    fn description(&self) -> &'static str {
        "A student's billing: fees, periods, payments and balance."
    }
    fn parameters(&self) -> Value {
        object(json!({ "student_id": text_field("student uuid") }), &["student_id"])
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let id = uuid_arg(args, "student_id")?;
            let (st, user) = owned(cx);
            val(payments::billing(user, State(st), Path(id)).await)
        })
    }
}

pub(super) struct RecordPayment;

impl Tool for RecordPayment {
    fn name(&self) -> &'static str {
        "record_payment"
    }
    fn description(&self) -> &'static str {
        "Record a payment received from a student (the admin confirms first). Amount in UZS, method cash|card|transfer, optional paid_at (YYYY-MM-DD, not in the future) and note."
    }
    fn parameters(&self) -> Value {
        object(
            json!({
                "student_id": text_field("student uuid"),
                "amount": { "type": "integer", "description": "UZS, positive" },
                "method": { "type": "string", "enum": ["cash", "card", "transfer"] },
                "paid_at": { "type": "string" },
                "note": { "type": "string" },
            }),
            &["student_id", "amount", "method"],
        )
    }
    fn kind(&self) -> Kind {
        Kind::Write
    }
    fn preview<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let student = uuid_arg(args, "student_id")?;
            if !args["amount"].as_i64().is_some_and(|a| a > 0) {
                return Err("amount must be a positive integer".into());
            }
            if !["cash", "card", "transfer"].contains(&args["method"].as_str().unwrap_or("")) {
                return Err("method must be cash, card or transfer".into());
            }
            Ok(json!({ "student": admissions::student_label(cx, student).await? }))
        })
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let student = uuid_arg(args, "student_id")?;
            let paid_at = match str_arg(args, "paid_at") {
                Some(d) => Some(d.parse::<NaiveDate>().map_err(|_| "paid_at must be YYYY-MM-DD".to_string())?),
                None => None,
            };
            let req = payments::PayReq {
                amount: args["amount"].as_i64().ok_or("amount must be an integer")?,
                method: args["method"].as_str().unwrap_or("").to_string(),
                paid_at,
                note: str_arg(args, "note"),
            };
            let (st, user) = owned(cx);
            val(payments::pay(user, State(st), Path(student), Json(req)).await)
        })
    }
}

pub(super) struct SendDebtReminders;

impl SendDebtReminders {
    /// `confirm = false` — faqat hisoblab beradi (hech narsa yuborilmaydi)
    async fn remind(cx: &Cx, args: &Value, confirm: bool) -> Result<payments::RemindResult, String> {
        let student_ids = match args.get("student_ids").and_then(Value::as_array).filter(|a| !a.is_empty()) {
            Some(_) => Some(uuids_arg(args, "student_ids", 100)?),
            None => None,
        };
        let (st, user) = owned(cx);
        let req = payments::RemindReq { student_ids, confirm };
        payments::remind(user, State(st), Json(req)).await.map(|Json(r)| r).map_err(app_err)
    }
}

impl Tool for SendDebtReminders {
    fn name(&self) -> &'static str {
        "send_debt_reminders"
    }
    fn description(&self) -> &'static str {
        "Send overdue-payment reminders to parents via Telegram (the user confirms first). Without student_ids: all overdue students."
    }
    fn parameters(&self) -> Value {
        object(json!({ "student_ids": { "type": "array", "items": { "type": "string" } } }), &[])
    }
    fn kind(&self) -> Kind {
        Kind::Write
    }
    fn preview<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let p = Self::remind(cx, args, false).await?;
            if p.messages == 0 {
                return Err(format!(
                    "nothing to send: {} without parent contact, {} reminded recently",
                    p.skipped_no_parent, p.skipped_recent
                ));
            }
            let sample = p.sample.first().map(|s| s.text.clone());
            Ok(json!({ "students": p.students, "messages": p.messages, "sample": sample }))
        })
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move { Self::remind(cx, args, true).await.and_then(to_value) })
    }
}
