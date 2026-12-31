//! Panelga kirgan qurilmalar: bitta akkaunt bir vaqtda `MAX_ACTIVE` ta qurilmada ochiq turadi (ortig'i kirsa —
//! eng uzoq ishlatilmagani yopiladi). Foydalanuvchi o'z qurilmalarini, rahbar esa boshqaradigan xodimlarinikini
//! ko'radi va chiqarib yubora oladi. Sessiya bekor qilinsa, uning tokeni keyingi so'rovdayoq ishlamaydi.

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, header},
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    error::{AppError, AppResult},
    modules::audit,
    state::AppState,
};

pub const MAX_ACTIVE: i64 = 2;
const HISTORY: i64 = 30;
/// Tugagan sessiya (chiqilgan, chiqarib yuborilgan, muddati o'tgan...) shuncha vaqtdan keyin o'chiriladi
const KEEP_ENDED_HOURS: i32 = 24;

/// Faol sessiya sharti (`s` — auth_sessions, `p` — persons)
const ACTIVE: &str = "s.ended_at IS NULL AND s.expires_at > now() AND s.token_version = p.token_version";

/// User-Agent → (operatsion tizim, brauzer, qurilma turi). To'liq UA saqlanmaydi.
pub fn parse_agent(ua: &str) -> (&'static str, &'static str, &'static str) {
    let u = ua.to_ascii_lowercase();
    let has = |s: &str| u.contains(s);
    // Tartib muhim: Android ham "linux", iPhone ham "mac os x" deb yozadi
    let os = if has("windows") {
        "Windows"
    } else if has("android") {
        "Android"
    } else if has("iphone") || has("ipad") {
        "iOS"
    } else if has("mac os x") || has("macintosh") {
        "macOS"
    } else if has("cros") {
        "ChromeOS"
    } else if has("linux") {
        "Linux"
    } else {
        "?"
    };
    // Edge va Opera o'zini Chrome, Chrome esa Safari deb ham yozadi
    let browser = if has("edg/") || has("edga/") || has("edgios/") {
        "Edge"
    } else if has("opr/") || has("opera") {
        "Opera"
    } else if has("yabrowser") {
        "Yandex"
    } else if has("firefox/") || has("fxios/") {
        "Firefox"
    } else if has("chrome/") || has("crios/") {
        "Chrome"
    } else if has("safari/") {
        "Safari"
    } else {
        "?"
    };
    let kind = if has("ipad") || has("tablet") || (has("android") && !has("mobile")) {
        "tablet"
    } else if has("mobi") || has("iphone") {
        "mobile"
    } else {
        "desktop"
    };
    (os, browser, kind)
}

/// Kirishda sessiya ochadi; shu brauzerning eski sessiyasi va chegaradan ortiqlari yopiladi.
pub async fn open(
    st: &AppState,
    person: Uuid,
    token_version: i32,
    device_id: Option<Uuid>,
    ip: &str,
    headers: &HeaderMap,
) -> AppResult<Uuid> {
    let ua = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("");
    let (os, browser, kind) = parse_agent(ua);
    let mut tx = st.db.begin().await?;
    // Bir vaqtdagi ikki kirish chegaradan oshib ketmasin
    sqlx::query("SELECT 1 FROM persons WHERE id = $1 FOR UPDATE").bind(person).execute(&mut *tx).await?;
    if let Some(d) = device_id {
        sqlx::query("UPDATE auth_sessions SET ended_at = now(), ended_reason = 'logout' WHERE person_id = $1 AND device_id = $2 AND ended_at IS NULL")
            .bind(person)
            .bind(d)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(&format!(
        "UPDATE auth_sessions SET ended_at = now(), ended_reason = 'replaced' WHERE id IN (
             SELECT s.id FROM auth_sessions s JOIN persons p ON p.id = s.person_id
             WHERE s.person_id = $1 AND {ACTIVE}
             ORDER BY s.last_seen_at DESC, s.created_at DESC OFFSET $2)"
    ))
    .bind(person)
    .bind(MAX_ACTIVE - 1)
    .execute(&mut *tx)
    .await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO auth_sessions (person_id, device_id, os, browser, kind, ip, token_version, expires_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7, now() + make_interval(hours => $8)) RETURNING id",
    )
    .bind(person)
    .bind(device_id)
    .bind(os)
    .bind(browser)
    .bind(kind)
    .bind(ip)
    .bind(token_version)
    .bind(st.cfg.jwt_ttl_hours as i32)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// Har so'rovda: sessiya hali ochiqmi. "Oxirgi faollik" daqiqada ko'pi bilan bir marta yangilanadi.
pub async fn alive(db: &PgPool, sid: Uuid, person: Uuid) -> sqlx::Result<bool> {
    let row: Option<bool> = sqlx::query_scalar(
        "SELECT last_seen_at < now() - interval '1 minute' FROM auth_sessions
         WHERE id = $1 AND person_id = $2 AND ended_at IS NULL AND expires_at > now()",
    )
    .bind(sid)
    .bind(person)
    .fetch_optional(db)
    .await?;
    if row == Some(true) {
        sqlx::query("UPDATE auth_sessions SET last_seen_at = now() WHERE id = $1").bind(sid).execute(db).await?;
    }
    Ok(row.is_some())
}

/// Fon vazifasi: tugaganiga `KEEP_ENDED_HOURS` soatdan oshgan sessiyalarni bazadan o'chiradi
pub async fn cleanup(db: &PgPool) -> sqlx::Result<u64> {
    // Parol o'zgarganda `ended_at` yozilmaydi — 24 soat shu belgidan boshlab sanaladi
    sqlx::query(
        "UPDATE auth_sessions s SET ended_at = now(), ended_reason = 'password' FROM persons p
         WHERE p.id = s.person_id AND s.ended_at IS NULL AND s.token_version <> p.token_version",
    )
    .execute(db)
    .await?;
    let r = sqlx::query("DELETE FROM auth_sessions WHERE COALESCE(ended_at, expires_at) < now() - make_interval(hours => $1)")
        .bind(KEEP_ENDED_HOURS)
        .execute(db)
        .await?;
    Ok(r.rows_affected())
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct SessionRow {
    pub id: Uuid,
    pub os: String,
    pub browser: String,
    pub kind: String,
    pub ip: String,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub active: bool,
    /// Faol bo'lmasa: logout | revoked | replaced | password | expired
    pub ended_reason: Option<String>,
    pub current: bool,
}

async fn list_for(st: &AppState, person: Uuid, current: Uuid) -> AppResult<Json<Vec<SessionRow>>> {
    let sql = format!(
        "SELECT s.id, s.os, s.browser, s.kind, s.ip, s.created_at, s.last_seen_at, ({ACTIVE}) AS active,
                CASE WHEN ({ACTIVE}) THEN NULL
                     ELSE COALESCE(s.ended_reason, CASE WHEN s.token_version <> p.token_version THEN 'password' ELSE 'expired' END)
                END AS ended_reason,
                s.id = $2 AS current
         FROM auth_sessions s JOIN persons p ON p.id = s.person_id
         WHERE s.person_id = $1
         ORDER BY ({ACTIVE}) DESC, s.last_seen_at DESC LIMIT $3"
    );
    Ok(Json(sqlx::query_as(&sql).bind(person).bind(current).bind(HISTORY).fetch_all(&st.db).await?))
}

async fn end(st: &AppState, person: Uuid, session: Uuid, reason: &str) -> AppResult<()> {
    let r = sqlx::query("UPDATE auth_sessions SET ended_at = now(), ended_reason = $3 WHERE id = $1 AND person_id = $2 AND ended_at IS NULL")
        .bind(session)
        .bind(person)
        .bind(reason)
        .execute(&st.db)
        .await?;
    if r.rows_affected() == 0 { Err(AppError::NotFound("Sessiya")) } else { Ok(()) }
}

/// Boshqa odamning qurilmalari: faqat uni boshqaradigan rol va o'z tenant'i ichida
async fn ensure_managed(st: &AppState, user: &AuthUser, person: Uuid) -> AppResult<()> {
    let role: Option<Role> = sqlx::query_scalar(
        "SELECT role FROM persons WHERE id = $1 AND deleted_at IS NULL AND ($2::uuid IS NULL OR tenant_id = $2)",
    )
    .bind(person)
    .bind(user.scope())
    .fetch_optional(&st.db)
    .await?;
    let role = role.ok_or(AppError::NotFound("Foydalanuvchi"))?;
    if user.role.can_manage(role) { Ok(()) } else { Err(AppError::Forbidden) }
}

pub async fn mine(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<SessionRow>>> {
    list_for(&st, user.id, user.sid).await
}

pub async fn revoke_mine(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    end(&st, user.id, id, if id == user.sid { "logout" } else { "revoked" }).await?;
    audit::log(&st.db, user.id, "session_revoke", "person", user.id, json!({})).await;
    Ok(Json(json!({ "ok": true })))
}

pub async fn logout(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Value>> {
    end(&st, user.id, user.sid, "logout").await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn of_person(user: AuthUser, State(st): State<AppState>, Path(person): Path<Uuid>) -> AppResult<Json<Vec<SessionRow>>> {
    ensure_managed(&st, &user, person).await?;
    list_for(&st, person, user.sid).await
}

pub async fn revoke_of_person(
    user: AuthUser,
    State(st): State<AppState>,
    Path((person, id)): Path<(Uuid, Uuid)>,
) -> AppResult<Json<Value>> {
    ensure_managed(&st, &user, person).await?;
    end(&st, person, id, "revoked").await?;
    audit::log(&st.db, user.id, "session_revoke", "person", person, json!({})).await;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{auth::issue_token, test_support as ts};
    use axum::{extract::FromRequestParts, http::Request};

    fn ua(s: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::USER_AGENT, s.parse().unwrap());
        h
    }

    const WIN: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36 Edg/130.0";
    const LINUX: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:131.0) Gecko/20100101 Firefox/131.0";
    const PHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile/15E148 Safari/604.1";

    #[test]
    fn agents_are_recognised() {
        assert_eq!(parse_agent(WIN), ("Windows", "Edge", "desktop"));
        assert_eq!(parse_agent(LINUX), ("Linux", "Firefox", "desktop"));
        assert_eq!(parse_agent(PHONE), ("iOS", "Safari", "mobile"));
        assert_eq!(parse_agent("curl/8"), ("?", "?", "desktop"));
    }

    async fn works(st: &AppState, user: &AuthUser, sid: Uuid) -> bool {
        let token = issue_token(st, user.id, user.role, sid, false, 0).unwrap();
        let (mut parts, ()) = Request::builder()
            .uri("/api/auth/me")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(())
            .unwrap()
            .into_parts();
        AuthUser::from_request_parts(&mut parts, st).await.is_ok()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn two_devices_third_replaces_least_recent(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let user = ts::person(&db, Role::Admin, "adm-s").await;
        let first = open(&st, user.id, 0, Some(Uuid::new_v4()), "1.1.1.1", &ua(WIN)).await.unwrap();
        let second = open(&st, user.id, 0, Some(Uuid::new_v4()), "2.2.2.2", &ua(LINUX)).await.unwrap();
        assert!(works(&st, &user, first).await && works(&st, &user, second).await, "ikkalasi birga ishlaydi");

        sqlx::query("UPDATE auth_sessions SET last_seen_at = now() - interval '1 hour' WHERE id = $1").bind(first).execute(&db).await.unwrap();
        let device = Uuid::new_v4();
        let third = open(&st, user.id, 0, Some(device), "3.3.3.3", &ua(PHONE)).await.unwrap();
        assert!(!works(&st, &user, first).await, "eng uzoq ishlatilmagani yopiladi");
        assert!(works(&st, &user, second).await && works(&st, &user, third).await);

        // Shu brauzerdan qayta kirish boshqa qurilmani siqib chiqarmaydi
        let again = open(&st, user.id, 0, Some(device), "3.3.3.3", &ua(PHONE)).await.unwrap();
        assert!(works(&st, &user, second).await && works(&st, &user, again).await);
        assert!(!works(&st, &user, third).await);

        let me = AuthUser { sid: again, ..user.clone() };
        let rows = mine(me.clone(), State(st.clone())).await.unwrap().0;
        assert_eq!(rows.iter().filter(|r| r.active).count(), 2);
        assert!(rows.iter().any(|r| r.current && r.os == "iOS"));
        assert!(rows.iter().any(|r| r.ended_reason.as_deref() == Some("replaced")));

        let _ = revoke_mine(me.clone(), State(st.clone()), Path(second)).await.unwrap();
        assert!(!works(&st, &user, second).await);
        let _ = logout(me, State(st.clone())).await.unwrap();
        assert!(!works(&st, &user, again).await);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn ended_sessions_are_deleted_after_a_day(db: PgPool) {
        let user = ts::person(&db, Role::Admin, "adm-c").await;
        let [fresh, old, expired, reset, active] = [
            ts::session(&db, user.id).await,
            ts::session(&db, user.id).await,
            ts::session(&db, user.id).await,
            ts::session(&db, user.id).await,
            user.sid,
        ];
        let set = |sql: &'static str, id: Uuid| sqlx::query(sql).bind(id).execute(&db);
        set("UPDATE auth_sessions SET ended_at = now() - interval '23 hours', ended_reason = 'logout' WHERE id = $1", fresh).await.unwrap();
        set("UPDATE auth_sessions SET ended_at = now() - interval '25 hours', ended_reason = 'logout' WHERE id = $1", old).await.unwrap();
        set("UPDATE auth_sessions SET expires_at = now() - interval '25 hours' WHERE id = $1", expired).await.unwrap();
        set("UPDATE auth_sessions SET token_version = token_version + 1 WHERE id = $1", reset).await.unwrap();

        assert_eq!(cleanup(&db).await.unwrap(), 2, "faqat bir kundan eski tugaganlar");
        let left: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM auth_sessions").fetch_all(&db).await.unwrap();
        assert!([fresh, reset, active].iter().all(|id| left.contains(id)) && left.len() == 3);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn managers_can_revoke_only_their_people(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm-r").await;
        let other = ts::person(&db, Role::Admin, "adm-o").await;
        let manager = ts::person_in(&db, Role::Manager, "men-r", Some(admin.id)).await;
        let sid = open(&st, manager.id, 0, None, "1.1.1.1", &ua(WIN)).await.unwrap();

        assert!(matches!(of_person(other, State(st.clone()), Path(manager.id)).await, Err(AppError::NotFound(_))));
        assert!(matches!(of_person(manager.clone(), State(st.clone()), Path(admin.id)).await, Err(AppError::Forbidden)));
        assert!(of_person(admin.clone(), State(st.clone()), Path(manager.id)).await.unwrap().0.iter().any(|r| r.id == sid && r.os == "Windows"));
        let _ = revoke_of_person(admin, State(st.clone()), Path((manager.id, sid))).await.unwrap();
        assert!(!works(&st, &manager, sid).await);
    }
}
