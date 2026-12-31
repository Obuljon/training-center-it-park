//! Adminni (biznes egasini) o'chirish: owner buyuradi → `GRACE_HOURS` muhlat (panelda ogohlantirish turadi,
//! owner to'xtata oladi) → butun tenant **arxivlanadi**: hisoblar yopiladi, guruhlar va darslar bekor bo'ladi,
//! kurslar landingdan olinadi. Ma'lumot bazadan o'chirilmaydi; oldingi holat `tenant_archives` da saqlanadi.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    error::{AppError, AppResult},
    modules::audit,
    state::AppState,
};

pub const GRACE_HOURS: i32 = 24;

fn owner_only(user: &AuthUser) -> AppResult<()> {
    user.require(&[Role::Owner])
}

/// O'chirishni rejalashtiradi. Allaqachon rejalashtirilgan bo'lsa vaqt o'zgarmaydi.
pub async fn schedule(st: &AppState, user: &AuthUser, admin: Uuid) -> AppResult<DateTime<Utc>> {
    owner_only(user)?;
    let at: Option<DateTime<Utc>> = sqlx::query_scalar(
        "UPDATE persons SET deletion_at = COALESCE(deletion_at, now() + make_interval(hours => $2)),
                            deletion_by = COALESCE(deletion_by, $3)
         WHERE id = $1 AND role = 'admin' AND deleted_at IS NULL RETURNING deletion_at",
    )
    .bind(admin)
    .bind(GRACE_HOURS)
    .bind(user.id)
    .fetch_optional(&st.db)
    .await?;
    let at = at.ok_or(AppError::NotFound("Foydalanuvchi"))?;
    audit::log(&st.db, user.id, "schedule_delete", "person", admin, json!({ "at": at })).await;
    Ok(at)
}

pub async fn cancel(user: AuthUser, State(st): State<AppState>, Path(admin): Path<Uuid>) -> AppResult<Json<Value>> {
    owner_only(&user)?;
    // Muhlati o'tgan (bajarilayotgan) o'chirishni to'xtatib bo'lmaydi
    let r = sqlx::query(
        "UPDATE persons SET deletion_at = NULL, deletion_by = NULL
         WHERE id = $1 AND deleted_at IS NULL AND deletion_at > now()",
    )
    .bind(admin)
    .execute(&st.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound("Rejalashtirilgan o'chirish"));
    }
    audit::log(&st.db, user.id, "cancel_delete", "person", admin, json!({})).await;
    Ok(Json(json!({ "ok": true })))
}

/// Joriy foydalanuvchining markazi o'chirishga qo'yilganmi (panel tepasidagi ogohlantirish)
pub async fn status(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Value>> {
    let row: Option<(DateTime<Utc>, Option<String>)> = sqlx::query_as(
        "SELECT a.deletion_at, o.phone FROM persons a LEFT JOIN persons o ON o.id = a.deletion_by
         WHERE a.id = $1 AND a.deletion_at IS NOT NULL AND a.deleted_at IS NULL",
    )
    .bind(user.scope())
    .fetch_optional(&st.db)
    .await?;
    let (at, phone) = row.map_or((None, None), |(at, p)| (Some(at), p));
    Ok(Json(json!({ "deletion_at": at, "owner_phone": phone })))
}

/// Muhlati tugagan admin'larni arxivlaydi (fon vazifasi)
pub async fn run_due(st: &AppState) -> AppResult<usize> {
    let due: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM persons WHERE deletion_at <= now() AND deleted_at IS NULL AND role = 'admin'")
            .fetch_all(&st.db)
            .await?;
    let mut done = 0;
    for admin in due {
        done += usize::from(archive(st, admin).await?);
    }
    Ok(done)
}

async fn archive(st: &AppState, admin: Uuid) -> AppResult<bool> {
    let mut tx = st.db.begin().await?;
    // Qulf ostida qayta tekshiruv: owner oxirgi lahzada to'xtatgan bo'lishi mumkin
    let by: Option<Option<Uuid>> = sqlx::query_scalar(
        "SELECT deletion_by FROM persons WHERE id = $1 AND deletion_at <= now() AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(admin)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(by) = by else { return Ok(false) };

    let snapshot: Value = sqlx::query_scalar(
        "SELECT jsonb_build_object(
            'persons', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'status', status)), '[]')
                          FROM persons WHERE (tenant_id = $1 OR id = $1) AND deleted_at IS NULL),
            'groups', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'status', status)), '[]')
                         FROM groups WHERE tenant_id = $1 AND status IN ('draft','active')),
            'enrollments', (SELECT COALESCE(jsonb_agg(e.id), '[]') FROM enrollments e JOIN groups g ON g.id = e.group_id
                              WHERE g.tenant_id = $1 AND e.status = 'active'),
            'lessons', (SELECT COALESCE(jsonb_agg(l.id), '[]') FROM lessons l JOIN groups g ON g.id = l.group_id
                          WHERE g.tenant_id = $1 AND l.status = 'scheduled'),
            'courses', (SELECT COALESCE(jsonb_agg(id), '[]') FROM courses WHERE tenant_id = $1 AND is_published))",
    )
    .bind(admin)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO tenant_archives (admin_id, snapshot) VALUES ($1, $2)")
        .bind(admin)
        .bind(&snapshot)
        .execute(&mut *tx)
        .await?;

    for sql in [
        "UPDATE notification_jobs SET status = 'cancelled' WHERE status IN ('pending','processing')
           AND student_id IN (SELECT id FROM persons WHERE tenant_id = $1)",
        "UPDATE agent_cases SET status = 'closed', updated_at = now() WHERE tenant_id = $1 AND status NOT IN ('closed','rejected')",
        "UPDATE lessons SET status = 'cancelled' WHERE status = 'scheduled'
           AND group_id IN (SELECT id FROM groups WHERE tenant_id = $1)",
        "UPDATE enrollments SET status = 'left' WHERE status = 'active'
           AND group_id IN (SELECT id FROM groups WHERE tenant_id = $1)",
        "UPDATE groups SET status = 'cancelled', is_open_for_enrollment = FALSE
          WHERE tenant_id = $1 AND status IN ('draft','active')",
        "UPDATE courses SET is_published = FALSE WHERE tenant_id = $1",
        "UPDATE persons SET deleted_at = now(), status = 'inactive', token_version = token_version + 1, deletion_at = NULL
          WHERE (tenant_id = $1 OR id = $1) AND deleted_at IS NULL",
    ] {
        sqlx::query(sql).bind(admin).execute(&mut *tx).await?;
    }
    if let Some(by) = by {
        audit::log(&mut *tx, by, "delete", "person", admin, json!({ "role": "admin", "archived": true })).await;
    }
    tx.commit().await?;
    tracing::info!(%admin, "admin va uning ma'lumotlari arxivlandi");
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{modules::persons, test_support as ts};
    use axum::extract::Query;
    use chrono::NaiveDate;
    use sqlx::PgPool;

    #[sqlx::test(migrations = "../../migrations")]
    async fn admin_is_archived_only_after_grace_and_can_be_cancelled(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let owner = ts::person(&db, Role::Owner, "own-d").await;
        let admin = ts::person(&db, Role::Admin, "adm-d").await;
        let keep = ts::person(&db, Role::Admin, "adm-keep").await;
        let manager = ts::person_in(&db, Role::Manager, "men-d", Some(admin.id)).await;
        let teacher = ts::person_in(&db, Role::Teacher, "tch-d", Some(admin.id)).await;
        let course = ts::course_in(&db, admin.id).await;
        sqlx::query("UPDATE courses SET is_published = TRUE").execute(&db).await.unwrap();
        ts::group(&db, course, teacher.id, manager.id, "active", NaiveDate::from_ymd_opt(2027, 1, 4).unwrap(), 10).await;
        let alive = || {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM persons WHERE (tenant_id = $1 OR id = $1) AND deleted_at IS NULL")
                .bind(admin.id)
                .fetch_one(&db)
        };
        let remove = || {
            persons::remove(owner.clone(), State(st.clone()), Path(admin.id), Query(persons::RemoveQuery { transfer_groups_to: None }))
        };

        // Faqat owner; admin o'zini ham, boshqasini ham o'chira olmaydi
        assert!(schedule(&st, &keep, admin.id).await.is_err());

        // Owner o'chirishni bosadi: hech narsa o'chmaydi, markazdagilar ogohlantirishni ko'radi
        let _ = remove().await.unwrap();
        assert_eq!(run_due(&st).await.unwrap(), 0);
        assert_eq!(alive().await.unwrap(), 3);
        let s = status(manager.clone(), State(st.clone())).await.unwrap().0;
        assert!(!s["deletion_at"].is_null());
        assert!(status(keep.clone(), State(st.clone())).await.unwrap().0["deletion_at"].is_null());

        // To'xtatish
        assert!(cancel(admin.clone(), State(st.clone()), Path(admin.id)).await.is_err());
        let _ = cancel(owner.clone(), State(st.clone()), Path(admin.id)).await.unwrap();
        assert!(status(manager.clone(), State(st.clone())).await.unwrap().0["deletion_at"].is_null());

        // Qayta bosildi va muhlat o'tdi
        let _ = remove().await.unwrap();
        sqlx::query("UPDATE persons SET deletion_at = now() - interval '1 minute' WHERE id = $1").bind(admin.id).execute(&db).await.unwrap();
        assert!(cancel(owner.clone(), State(st.clone()), Path(admin.id)).await.is_err(), "muhlat o'tgach to'xtatilmaydi");
        assert_eq!(run_due(&st).await.unwrap(), 1);
        assert_eq!(alive().await.unwrap(), 0);
        let left: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM groups WHERE status <> 'cancelled'), (SELECT count(*) FROM courses WHERE is_published)",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(left, (0, 0));
        // Ma'lumot saqlanib qoladi, boshqa admin tegilmaydi
        let total: i64 = sqlx::query_scalar("SELECT count(*) FROM persons").fetch_one(&db).await.unwrap();
        assert_eq!(total, 5);
        let kept: Option<i32> = sqlx::query_scalar("SELECT 1 FROM persons WHERE id = $1 AND deleted_at IS NULL")
            .bind(keep.id)
            .fetch_optional(&db)
            .await
            .unwrap();
        assert!(kept.is_some());
    }
}
