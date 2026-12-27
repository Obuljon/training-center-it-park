//! Davomat: xulosa, o'quvchi tarixi va davomat ishlari (ota-onaga xabar).

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::NaiveDate;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::modules::cases;

use super::*;

pub(super) struct GetAttendanceSummary;

impl Tool for GetAttendanceSummary {
    fn name(&self) -> &'static str {
        "get_attendance_summary"
    }
    fn description(&self) -> &'static str {
        "Attendance per student over a date range (default: last 30 days), only lessons that were marked. Per student and group: lessons, present, absent, late, excused, attended_pct (excused lessons are not counted) and absent_streak (latest consecutive absences). Sorted with the highest risk first. Read-only."
    }
    fn parameters(&self) -> Value {
        object(
            json!({
                "group_id": text_field("Optional group id; omit for all groups"),
                "from": text_field("Optional start date YYYY-MM-DD"),
                "to": text_field("Optional end date YYYY-MM-DD"),
            }),
            &[],
        )
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(attendance_summary(&cx.st, &cx.user, args))
    }
}

pub(super) struct GetStudentAttendance;

impl Tool for GetStudentAttendance {
    fn name(&self) -> &'static str {
        "get_student_attendance"
    }
    fn description(&self) -> &'static str {
        "One student's recent lessons with attendance status and whether the parent was notified about an absence (parent_notice: sent, pending, failed, cancelled). Newest first. Read-only."
    }
    fn parameters(&self) -> Value {
        object(
            json!({ "student_id": text_field("Student id"), "last": { "type": "integer", "description": "How many recent lessons, 1-30 (default 15)" } }),
            &["student_id"],
        )
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(student_attendance(&cx.st, &cx.user, args))
    }
}

pub(super) struct ListCases;

impl Tool for ListCases {
    fn name(&self) -> &'static str {
        "list_cases"
    }
    fn description(&self) -> &'static str {
        "Attendance cases (repeated absences). Optional status: pending_approval, awaiting_reply, reply_review, closed, rejected."
    }
    fn parameters(&self) -> Value {
        object(json!({ "status": { "type": "string" } }), &[])
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let query = cases::ListQuery { status: str_arg(args, "status") };
            let (st, user) = owned(cx);
            let mut list = val(cases::list(user, State(st), Query(query)).await)?;
            // Ota-ona telefoni AI provayderga yuborilmaydi
            for case in list.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
                case.remove("parent_phone");
            }
            Ok(list)
        })
    }
}

pub(super) struct SendCaseMessage;

impl Tool for SendCaseMessage {
    fn name(&self) -> &'static str {
        "send_case_message"
    }
    fn description(&self) -> &'static str {
        "Send the parent message of an attendance case that is pending_approval (the user confirms first). Pass text only if the user asked to change the draft."
    }
    fn parameters(&self) -> Value {
        object(json!({ "case_id": text_field("case uuid from list_cases"), "text": { "type": "string" } }), &["case_id"])
    }
    fn kind(&self) -> Kind {
        Kind::Write
    }
    fn preview<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let case = uuid_arg(args, "case_id")?;
            let row: Option<(String, String, String, String)> = sqlx::query_as(
                "SELECT s.full_name, pc.full_name, c.draft_text, c.status FROM agent_cases c
                 JOIN persons s ON s.id = c.student_id JOIN parent_contacts pc ON pc.id = c.parent_contact_id
                 WHERE c.id = $1 AND ($2::uuid IS NULL OR c.tenant_id = $2)",
            )
            .bind(case)
            .bind(cx.user.scope())
            .fetch_optional(&cx.st.db)
            .await
            .map_err(db_err)?;
            let (student, parent, draft, status) = row.ok_or_else(|| format!("case {case} not found"))?;
            if status != "pending_approval" {
                return Err(format!("case is {status}, only pending_approval can be sent"));
            }
            Ok(json!({ "student": student, "parent": parent, "text": str_arg(args, "text").unwrap_or(draft) }))
        })
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let id = uuid_arg(args, "case_id")?;
            let req = cases::SendReq { text: str_arg(args, "text") };
            let (st, user) = owned(cx);
            val(cases::send(user, State(st), Path(id), Json(req)).await)
        })
    }
}

#[derive(sqlx::FromRow)]
pub(in super::super) struct AttRow {
    pub(in super::super) student_id: Uuid,
    pub(in super::super) full_name: String,
    pub(in super::super) group_name: String,
    pub(in super::super) status: String,
}

/// Qatorlar (o'quvchi, guruh, sana bo'yicha tartiblangan) → o'quvchi-guruh bo'yicha xulosa; xavfi yuqorisi birinchi.
/// Ulush sababli (`excused`) darslarsiz hisoblanadi; `absent_streak` — oxirgi ketma-ket qoldirishlar.
pub(in super::super) fn summarize_attendance(rows: Vec<AttRow>) -> Vec<Value> {
    struct Acc {
        id: Uuid,
        name: String,
        group: String,
        n: [i64; 4], // present, absent, late, excused
        streak: i64,
    }
    let mut accs: Vec<Acc> = vec![];
    for r in rows {
        let ix = match accs.iter().position(|a| a.id == r.student_id && a.group == r.group_name) {
            Some(i) => i,
            None => {
                accs.push(Acc { id: r.student_id, name: r.full_name, group: r.group_name, n: [0; 4], streak: 0 });
                accs.len() - 1
            }
        };
        let a = &mut accs[ix];
        match r.status.as_str() {
            "present" => a.n[0] += 1,
            "absent" => a.n[1] += 1,
            "late" => a.n[2] += 1,
            _ => a.n[3] += 1,
        }
        // Sababli dars ketma-ketlikni uzmaydi ham, uzaytirmaydi ham
        match r.status.as_str() {
            "absent" => a.streak += 1,
            "excused" => {}
            _ => a.streak = 0,
        }
    }
    let mut out: Vec<(i64, i64, Value)> = accs
        .into_iter()
        .map(|a| {
            let counted = a.n[0] + a.n[1] + a.n[2];
            let pct = if counted == 0 { 100 } else { (a.n[0] + a.n[2]) * 100 / counted };
            let v = json!({
                "student_id": a.id, "student": a.name, "group": a.group,
                "lessons": a.n.iter().sum::<i64>(), "present": a.n[0], "absent": a.n[1], "late": a.n[2], "excused": a.n[3],
                "attended_pct": pct, "absent_streak": a.streak,
            });
            (a.streak, pct, v)
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    out.into_iter().map(|(_, _, v)| v).collect()
}

async fn attendance_summary(st: &AppState, user: &AuthUser, args: &Value) -> Result<Value, String> {
    let group = match args.get("group_id").filter(|v| !v.is_null()) {
        Some(_) => {
            let g = uuid_arg(args, "group_id")?;
            crate::tenant::ensure_group(st, user, g).await.map_err(app_err)?;
            Some(g)
        }
        None => None,
    };
    let today = st.today();
    let to = date_arg(args, "to")?.unwrap_or(today);
    let from = date_arg(args, "from")?.unwrap_or(to - chrono::Duration::days(30));
    if from > to || (to - from).num_days() > 366 {
        return Err("date range must be 1-366 days".into());
    }
    let rows: Vec<AttRow> = sqlx::query_as(
        "SELECT p.id AS student_id, p.full_name, g.name AS group_name, a.status
         FROM attendance a
         JOIN lessons l ON l.id = a.lesson_id
         JOIN groups g ON g.id = l.group_id
         JOIN persons p ON p.id = a.student_id AND p.deleted_at IS NULL
         JOIN enrollments e ON e.group_id = l.group_id AND e.student_id = a.student_id AND e.status = 'active'
         WHERE l.status <> 'cancelled' AND l.date BETWEEN $1 AND $2
           AND ($3::uuid IS NULL OR g.tenant_id = $3) AND ($4::uuid IS NULL OR l.group_id = $4)
         ORDER BY p.full_name, g.name, l.date
         LIMIT 20000",
    )
    .bind(from)
    .bind(to)
    .bind(user.scope())
    .bind(group)
    .fetch_all(&st.db)
    .await
    .map_err(db_err)?;
    Ok(json!(summarize_attendance(rows)))
}

async fn student_attendance(st: &AppState, user: &AuthUser, args: &Value) -> Result<Value, String> {
    let student = uuid_arg(args, "student_id")?;
    crate::tenant::ensure_person(st, user, student).await.map_err(app_err)?;
    let last = args["last"].as_i64().unwrap_or(15).clamp(1, 30);
    let rows: Vec<(NaiveDate, String, i32, String, Option<String>)> = sqlx::query_as(
        "SELECT l.date, g.name, l.lesson_no, a.status,
                (SELECT string_agg(DISTINCT n.status, ',') FROM notification_jobs n
                  WHERE n.lesson_id = l.id AND n.student_id = a.student_id AND n.kind = 'absence') AS parent_notice
         FROM attendance a
         JOIN lessons l ON l.id = a.lesson_id
         JOIN groups g ON g.id = l.group_id
         WHERE a.student_id = $1 AND l.status <> 'cancelled'
         ORDER BY l.date DESC, l.start_time DESC
         LIMIT $2",
    )
    .bind(student)
    .bind(last)
    .fetch_all(&st.db)
    .await
    .map_err(db_err)?;
    Ok(json!(rows
        .into_iter()
        .map(|(date, group, no, status, notice)| json!({ "date": date, "group": group, "lesson_no": no, "status": status, "parent_notice": notice }))
        .collect::<Vec<_>>()))
}
