//! `#[sqlx::test]` testlari uchun yordamchilar: har test toza (vaqtinchalik) bazada, migratsiyalar bilan ishlaydi.
//! Ishga tushirish: `cargo test -p api` (DATABASE_URL `backend/.env` dan; DB rolida CREATEDB bo'lishi kerak).

use std::net::SocketAddr;

use axum::{
    Json,
    extract::{ConnectInfo, FromRequestParts, State},
    http::{HeaderMap, Request, header::AUTHORIZATION},
};
use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role, hash_password, issue_token},
    error::AppResult,
    modules::auth::{LoginReq, login},
    state::AppState,
};

pub const PASSWORD: &str = "Sinov2026";

/// Odam qo'shadi (parol — `PASSWORD`), `AuthUser` qaytaradi. Tenant yo'q (owner'ga tegishli); admin — o'z tenant'i.
pub async fn person(db: &PgPool, role: Role, login: &str) -> AuthUser {
    person_in(db, role, login, None).await
}

/// Berilgan admin tenant'ida odam qo'shadi (admin uchun `tenant` e'tiborga olinmaydi — u o'z tenant'i)
pub async fn person_in(db: &PgPool, role: Role, login: &str, tenant: Option<Uuid>) -> AuthUser {
    let id = Uuid::new_v4();
    let tenant = if role == Role::Admin { Some(id) } else if role == Role::Owner { None } else { tenant };
    sqlx::query(
        "INSERT INTO persons (id, full_name, role, username, phone, password_hash, tenant_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(format!("Test {login}"))
    .bind(role.as_str())
    .bind(login)
    .bind(format!("+99890{:07}", fastrand(login)))
    .bind(hash_password(PASSWORD).unwrap())
    .bind(tenant)
    .execute(db)
    .await
    .unwrap();
    let sid = session(db, id).await;
    AuthUser { id, role, tenant: if role == Role::Owner { None } else { tenant }, sid }
}

/// Test sessiyasi (tokenning `sid` i)
pub async fn session(db: &PgPool, person: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO auth_sessions (person_id, os, browser, kind, ip, token_version, expires_at)
         VALUES ($1, '?', '?', 'desktop', '127.0.0.1', (SELECT token_version FROM persons WHERE id = $1), now() + interval '1 day')
         RETURNING id",
    )
    .bind(person)
    .fetch_one(db)
    .await
    .unwrap()
}

/// Logindan barqaror 7 xonali son (telefonlar takrorlanmasin)
fn fastrand(s: &str) -> u32 {
    s.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 10_000_000
}

/// Joriy token_version bilan token
pub async fn token(st: &AppState, user: &AuthUser) -> String {
    let ver: i32 = sqlx::query_scalar("SELECT token_version FROM persons WHERE id = $1")
        .bind(user.id)
        .fetch_one(&st.db)
        .await
        .unwrap();
    issue_token(st, user.id, user.role, user.sid, false, ver).unwrap()
}

/// Token bilan himoyalangan endpoint'ga kirishga urinish (AuthUser extractor)
pub async fn authenticate(st: &AppState, token: &str) -> AppResult<AuthUser> {
    let req = Request::builder()
        .uri("/api/groups")
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .body(())
        .unwrap();
    let (mut parts, _) = req.into_parts();
    AuthUser::from_request_parts(&mut parts, st).await
}

/// Haqiqiy login handler orqali kirish (captcha test uchun bazaga yoziladi)
pub async fn try_login(st: &AppState, login_name: &str, password: &str) -> AppResult<Json<serde_json::Value>> {
    let cid: Uuid = sqlx::query_scalar("INSERT INTO captchas (answer) VALUES ('ABCDE') RETURNING id")
        .fetch_one(&st.db)
        .await
        .unwrap();
    login(
        State(st.clone()),
        ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1))),
        HeaderMap::new(),
        Json(LoginReq {
            device_id: None,
            login: login_name.into(),
            password: password.into(),
            captcha_id: Some(cid),
            captcha: Some("ABCDE".into()),
        }),
    )
    .await
}

/// Berilgan admin tenant'idagi kurs
pub async fn course_in(db: &PgPool, tenant: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO courses (slug, name, total_lessons, tenant_id) VALUES ('c-' || gen_random_uuid(), 'Kurs', 12, $1) RETURNING id",
    )
    .bind(tenant)
    .fetch_one(db)
    .await
    .unwrap()
}

pub async fn course(db: &PgPool) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO courses (slug, name, total_lessons) VALUES ('c-' || gen_random_uuid(), 'Kurs', 12) RETURNING id",
    )
    .fetch_one(db)
    .await
    .unwrap()
}

/// Guruh: `status` — draft/active/..., boshlanish sanasi va sig'imi bilan
pub async fn group(
    db: &PgPool,
    course: Uuid,
    teacher: Uuid,
    manager: Uuid,
    status: &str,
    start: NaiveDate,
    capacity: i32,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO groups (course_id, name, teacher_id, manager_id, start_date, week_days, start_time, end_time,
                             total_lessons, capacity, status, tenant_id)
         VALUES ($1, 'G-' || left(gen_random_uuid()::text, 4), $2, $3, $4, '{1,3,5}', '10:00', '12:00', 12, $5, $6,
                 (SELECT tenant_id FROM persons WHERE id = $2))
         RETURNING id",
    )
    .bind(course)
    .bind(teacher)
    .bind(manager)
    .bind(start)
    .bind(capacity)
    .bind(status)
    .fetch_one(db)
    .await
    .unwrap()
}


