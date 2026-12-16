use axum::{Json, extract::State};
use serde_json::{Value, json};

use crate::{
    auth::{AuthUser, STAFF},
    error::AppResult,
    state::AppState,
};

pub async fn dashboard(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Value>> {
    user.require(STAFF)?;
    let today = st.today();
    let (students, teachers, active_groups, new_leads): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT
           (SELECT count(*) FROM persons WHERE role='student' AND deleted_at IS NULL AND status='active'),
           (SELECT count(*) FROM persons WHERE role='teacher' AND deleted_at IS NULL AND status='active'),
           (SELECT count(*) FROM groups WHERE status='active'),
           (SELECT count(*) FROM leads WHERE status='new')",
    )
    .fetch_one(&st.db)
    .await?;
    let (lessons_today, absent_today): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM lessons WHERE date=$1 AND status<>'cancelled'),
                (SELECT count(*) FROM attendance a JOIN lessons l ON l.id=a.lesson_id WHERE l.date=$1 AND a.status='absent')",
    )
    .bind(today)
    .fetch_one(&st.db)
    .await?;
    // Oxirgi 14 kunlik davomat foizi
    let trend: Vec<(chrono::NaiveDate, i64, i64)> = sqlx::query_as(
        "SELECT l.date,
                count(*) FILTER (WHERE a.status IN ('present','late')),
                count(*)
         FROM attendance a JOIN lessons l ON l.id = a.lesson_id
         WHERE l.date > $1::date - 14 AND l.date <= $1
         GROUP BY l.date ORDER BY l.date",
    )
    .bind(today)
    .fetch_all(&st.db)
    .await?;
    let (notif_sent, notif_failed): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE status='sent'), count(*) FILTER (WHERE status='failed')
         FROM notification_jobs WHERE created_at > now() - interval '7 days'",
    )
    .fetch_one(&st.db)
    .await?;
    Ok(Json(json!({
        "students": students,
        "teachers": teachers,
        "active_groups": active_groups,
        "new_leads": new_leads,
        "lessons_today": lessons_today,
        "absent_today": absent_today,
        "notifications_week": { "sent": notif_sent, "failed": notif_failed },
        "attendance_trend": trend.into_iter().map(|(d, p, t)| json!({
            "date": d, "present": p, "total": t,
            "rate": if t > 0 { (p as f64 / t as f64 * 100.0).round() } else { 0.0 }
        })).collect::<Vec<_>>(),
    })))
}
