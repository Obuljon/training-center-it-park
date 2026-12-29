//! Emailga kelgan kod bilan ikki bosqichli kirish (`docs/email-kod-reja.md`).
//!
//! - Xodimlar (`STAFF`) uchun majburiy (SMTP sozlangan bo'lsa), o'qituvchi va o'quvchi o'zi yoqadi.
//! - Kod 6 xonali, 5 daqiqa, bir martalik, 5 ta urinish; bazada faqat xeshi.
//! - Zaxira kodlar emailga kira olmaganda ishlaydi.

use std::net::SocketAddr;

use axum::{
    Json,
    extract::{ConnectInfo, Path, State},
    http::HeaderMap,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role, STAFF, issue_token},
    domain::email_code as code,
    error::{AppError, AppResult},
    i18n::Lang,
    limits::Policy,
    modules::{
        audit,
        persons::{PERSON_COLS, Person},
        sessions,
    },
    state::AppState,
};

const TTL_SECS: i64 = 300;
const RESEND_SECS: i64 = 60;
const MAX_ATTEMPTS: i32 = 5;
const BACKUP_CODES: usize = 10;

const WRONG_CODE: &str = "Kod noto'g'ri";
const EXPIRED: &str = "Kod muddati tugagan. Qaytadan urinib ko'ring";
const SEND_FAILED: &str = "Xat yuborib bo'lmadi. Birozdan so'ng qayta urinib ko'ring";
const SEND_LIMIT: &str = "Juda ko'p kod so'raldi. Bir soatdan so'ng urinib ko'ring";
const NOT_CONFIGURED: &str = "Xat yuborish sozlanmagan";

fn letter(lang: Lang, center: &str, code: &str) -> (String, String) {
    let min = TTL_SECS / 60;
    match lang {
        Lang::Uz => (
            format!("{center}: tasdiqlash kodi"),
            format!("Tasdiqlash kodi: {code}\n\nKod {min} daqiqa amal qiladi. Uni hech kimga bermang.\nSiz so'ramagan bo'lsangiz, parolingizni almashtiring."),
        ),
        Lang::Ru => (
            format!("{center}: код подтверждения"),
            format!("Код подтверждения: {code}\n\nКод действует {min} минут. Никому его не сообщайте.\nЕсли вы его не запрашивали, смените пароль."),
        ),
        Lang::En => (
            format!("{center}: verification code"),
            format!("Verification code: {code}\n\nThe code is valid for {min} minutes. Do not share it.\nIf you did not request it, change your password."),
        ),
    }
}

/// Yuborish limitini tekshirib, kod xatini jo'natadi. `Ok(false)` — SMTP yubora olmadi.
async fn deliver(st: &AppState, person: Uuid, email: &str, value: &str) -> AppResult<bool> {
    let Some(mailer) = &st.mail else { return Ok(false) };
    if !st.limits.check(Policy::Email, &[&person.to_string()]).await {
        return Err(AppError::TooManyRequests(SEND_LIMIT));
    }
    let lang = crate::i18n::current();
    let (subject, body) = letter(lang, st.cfg.center_name(lang), value);
    Ok(mailer.send(email, &subject, body).await)
}

/// Yangi kod yozadi. `current`/`bind` uchun oldingisi o'chadi; `login` — har kirishga alohida.
async fn store(st: &AppState, person: Uuid, purpose: &str, email: &str, value: &str, version: i32) -> AppResult<Uuid> {
    sqlx::query("DELETE FROM email_codes WHERE person_id = $1 AND (expires_at < now() OR (purpose = $2 AND purpose <> 'login'))")
        .bind(person)
        .bind(purpose)
        .execute(&st.db)
        .await?;
    Ok(sqlx::query_scalar(
        "INSERT INTO email_codes (person_id, purpose, email, code_hash, token_version, expires_at)
         VALUES ($1, $2, $3, $4, $5, now() + make_interval(secs => $6)) RETURNING id",
    )
    .bind(person)
    .bind(purpose)
    .bind(email)
    .bind(code::hash(&st.cfg.secrets_key, person, value))
    .bind(version)
    .bind(TTL_SECS as f64)
    .fetch_one(&st.db)
    .await?)
}

#[derive(sqlx::FromRow)]
struct CodeRow {
    id: Uuid,
    person_id: Uuid,
    email: String,
    code_hash: Vec<u8>,
    attempts: i32,
    token_version: i32,
}

/// Ishlatilmagan zaxira kod bo'lsa — ishlatilgan deb belgilaydi
async fn use_backup(st: &AppState, person: Uuid, value: &str) -> AppResult<bool> {
    let r = sqlx::query("UPDATE backup_codes SET used_at = now() WHERE person_id = $1 AND code_hash = $2 AND used_at IS NULL")
        .bind(person)
        .bind(code::hash(&st.cfg.secrets_key, person, value))
        .execute(&st.db)
        .await?;
    Ok(r.rows_affected() == 1)
}

/// Urinishni hisoblab, kodni tekshiradi; to'g'ri bo'lsa kod o'chadi.
async fn consume(st: &AppState, id: Uuid, purpose: &str, value: &str, backup: bool) -> AppResult<CodeRow> {
    // Avval urinishni band qilamiz: parallel so'rovlar chegaradan oshib keta olmaydi
    let row: Option<CodeRow> = sqlx::query_as(
        "UPDATE email_codes SET attempts = attempts + 1
         WHERE id = $1 AND purpose = $2 AND expires_at > now() AND attempts < $3
         RETURNING id, person_id, email, code_hash, attempts, token_version",
    )
    .bind(id)
    .bind(purpose)
    .bind(MAX_ATTEMPTS)
    .fetch_optional(&st.db)
    .await?;
    let row = row.ok_or_else(|| AppError::bad(EXPIRED))?;
    let ok = row.code_hash == code::hash(&st.cfg.secrets_key, row.person_id, value) || (backup && use_backup(st, row.person_id, value).await?);
    if ok || row.attempts >= MAX_ATTEMPTS {
        let deleted = sqlx::query("DELETE FROM email_codes WHERE id = $1").bind(row.id).execute(&st.db).await?;
        if ok && deleted.rows_affected() == 0 {
            return Err(AppError::bad(EXPIRED));
        }
    }
    if ok { Ok(row) } else { Err(AppError::bad(WRONG_CODE)) }
}

// ───────────────────────────── kirish ─────────────────────────────

/// Parol to'g'ri, himoya yoqilgan: token o'rniga kod so'rovi qaytadi.
/// Xat ketmasa ham so'rov ochiladi — zaxira kod bilan kirish mumkin.
pub async fn challenge(st: &AppState, person: Uuid, email: &str, version: i32) -> AppResult<Value> {
    let value = code::new_code();
    let id = store(st, person, "login", email, &value, version).await?;
    let sent = deliver(st, person, email, &value).await.unwrap_or(false);
    Ok(json!({ "two_factor": {
        "challenge": id, "email": code::mask(email), "sent": sent,
        "expires_in": TTL_SECS, "resend_in": RESEND_SECS,
    } }))
}

#[derive(Deserialize)]
pub struct VerifyReq {
    pub challenge: Uuid,
    pub code: String,
    pub device_id: Option<Uuid>,
}

/// POST /auth/2fa/login — kod (yoki zaxira kod) bilan kirishni yakunlash
pub async fn verify_login(
    State(st): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<VerifyReq>,
) -> AppResult<Json<Value>> {
    let ip = crate::modules::chat::client_ip(st.cfg.trust_proxy, &headers, peer);
    if !st.limits.check(Policy::Login, &[&format!("{ip}:2fa:{}", req.challenge)]).await {
        return Err(AppError::TooManyRequests("Juda ko'p kirish urinishi. 5 daqiqadan so'ng qayta urinib ko'ring"));
    }
    let row = consume(&st, req.challenge, "login", &req.code, true).await?;
    let person: Option<(Role, String, i32, bool)> =
        sqlx::query_as("SELECT role, status, token_version, must_change_password FROM persons WHERE id = $1 AND deleted_at IS NULL")
            .bind(row.person_id)
            .fetch_optional(&st.db)
            .await?;
    let Some((role, status, version, must_change)) = person else { return Err(AppError::bad(EXPIRED)) };
    if status != "active" || version != row.token_version {
        return Err(AppError::bad(EXPIRED));
    }
    Ok(Json(open_session(&st, row.person_id, role, version, must_change, req.device_id, &ip, &headers).await?))
}

/// Sessiya ochib, token va foydalanuvchini qaytaradi (parol bilan kirish ham shuni ishlatadi)
#[allow(clippy::too_many_arguments)]
pub async fn open_session(
    st: &AppState,
    id: Uuid,
    role: Role,
    version: i32,
    must_change: bool,
    device_id: Option<Uuid>,
    ip: &str,
    headers: &HeaderMap,
) -> AppResult<Value> {
    sqlx::query("UPDATE persons SET last_login_at = now() WHERE id = $1").bind(id).execute(&st.db).await?;
    let sid = sessions::open(st, id, version, device_id, ip, headers).await?;
    let token = issue_token(st, id, role, sid, must_change, version)?;
    let person: Person = sqlx::query_as(&format!("SELECT {PERSON_COLS} FROM persons WHERE id = $1")).bind(id).fetch_one(&st.db).await?;
    Ok(json!({ "token": token, "user": person }))
}

#[derive(Deserialize)]
pub struct ResendReq {
    pub challenge: Uuid,
}

/// POST /auth/2fa/resend — yangi kod (60 soniyadan keyin). Urinishlar soni saqlanadi.
pub async fn resend(State(st): State<AppState>, Json(req): Json<ResendReq>) -> AppResult<Json<Value>> {
    let value = code::new_code();
    let row: Option<(Uuid, String)> = sqlx::query_as("SELECT person_id, email FROM email_codes WHERE id = $1 AND purpose = 'login' AND expires_at > now()")
        .bind(req.challenge)
        .fetch_optional(&st.db)
        .await?;
    let (person, email) = row.ok_or_else(|| AppError::bad(EXPIRED))?;
    let updated = sqlx::query(
        "UPDATE email_codes SET code_hash = $2, sent_at = now(), expires_at = now() + make_interval(secs => $3)
         WHERE id = $1 AND sent_at <= now() - make_interval(secs => $4)",
    )
    .bind(req.challenge)
    .bind(code::hash(&st.cfg.secrets_key, person, &value))
    .bind(TTL_SECS as f64)
    .bind(RESEND_SECS as f64)
    .execute(&st.db)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::TooManyRequests("Qayta yuborish uchun bir daqiqa kuting"));
    }
    if !deliver(&st, person, &email, &value).await? {
        return Err(AppError::bad(SEND_FAILED));
    }
    Ok(Json(json!({ "ok": true, "resend_in": RESEND_SECS })))
}

// ───────────────────────────── sozlash (kirgan foydalanuvchi) ─────────────────────────────

#[derive(Serialize)]
pub struct Status {
    pub enabled: bool,
    /// Yashirilgan manzil
    pub email: Option<String>,
    /// Bu rol uchun majburiy
    pub required: bool,
    /// SMTP sozlangan
    pub available: bool,
    pub backup_left: i64,
}

fn required(st: &AppState, role: Role) -> bool {
    st.mail.is_some() && STAFF.contains(&role)
}

async fn account(st: &AppState, id: Uuid) -> AppResult<(Option<String>, i32)> {
    Ok(sqlx::query_as("SELECT two_factor_email, token_version FROM persons WHERE id = $1").bind(id).fetch_one(&st.db).await?)
}

pub async fn status(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Status>> {
    let (email, _) = account(&st, user.id).await?;
    let backup_left = sqlx::query_scalar("SELECT count(*) FROM backup_codes WHERE person_id = $1 AND used_at IS NULL")
        .bind(user.id)
        .fetch_one(&st.db)
        .await?;
    Ok(Json(Status {
        enabled: email.is_some(),
        email: email.as_deref().map(code::mask),
        required: required(&st, user.role),
        available: st.mail.is_some(),
        backup_left,
    }))
}

/// Yoqilgan himoyani o'zgartirish: eski emailga kelgan kod yoki zaxira kod
async fn check_current(st: &AppState, id: Uuid, value: Option<&str>) -> AppResult<()> {
    // Zaxira kodni tanlab topib bo'lmasin
    if !st.limits.check(Policy::Login, &[&format!("2fa:{id}")]).await {
        return Err(AppError::TooManyRequests("Juda ko'p urinish. 5 daqiqadan so'ng qayta urinib ko'ring"));
    }
    let value = value.map(str::trim).filter(|v| !v.is_empty()).ok_or_else(|| AppError::bad("Joriy emailga kelgan kodni kiriting"))?;
    let pending: Option<Uuid> = sqlx::query_scalar("SELECT id FROM email_codes WHERE person_id = $1 AND purpose = 'current' AND expires_at > now()")
        .bind(id)
        .fetch_optional(&st.db)
        .await?;
    match pending {
        Some(c) => consume(st, c, "current", value, true).await.map(|_| ()),
        None if use_backup(st, id, value).await? => Ok(()),
        None => Err(AppError::bad(WRONG_CODE)),
    }
}

/// POST /auth/2fa/current — yoqilgan emailga kod yuborish (almashtirish/o'chirish oldidan)
pub async fn send_current(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Value>> {
    let (email, version) = account(&st, user.id).await?;
    let email = email.ok_or_else(|| AppError::bad("Email himoyasi yoqilmagan"))?;
    let value = code::new_code();
    store(&st, user.id, "current", &email, &value, version).await?;
    if !deliver(&st, user.id, &email, &value).await? {
        return Err(AppError::bad(SEND_FAILED));
    }
    Ok(Json(json!({ "ok": true, "email": code::mask(&email) })))
}

#[derive(Deserialize)]
pub struct BindReq {
    pub email: String,
    pub current_code: Option<String>,
}

/// POST /auth/2fa/email — yangi manzilga tasdiqlash kodi
pub async fn bind(user: AuthUser, State(st): State<AppState>, Json(req): Json<BindReq>) -> AppResult<Json<Value>> {
    if st.mail.is_none() {
        return Err(AppError::bad(NOT_CONFIGURED));
    }
    let email = code::clean_email(&req.email).ok_or_else(|| AppError::bad("Email manzili noto'g'ri"))?;
    let (current, version) = account(&st, user.id).await?;
    if current.is_some() {
        check_current(&st, user.id, req.current_code.as_deref()).await?;
    }
    let value = code::new_code();
    let id = store(&st, user.id, "bind", &email, &value, version).await?;
    if !deliver(&st, user.id, &email, &value).await? {
        return Err(AppError::bad(SEND_FAILED));
    }
    Ok(Json(json!({ "challenge": id, "expires_in": TTL_SECS })))
}

#[derive(Deserialize)]
pub struct ConfirmReq {
    pub challenge: Uuid,
    pub code: String,
}

/// POST /auth/2fa/confirm — manzil tasdiqlandi, himoya yoqiladi; zaxira kodlar faqat shu javobda
pub async fn confirm(user: AuthUser, State(st): State<AppState>, Json(req): Json<ConfirmReq>) -> AppResult<Json<Value>> {
    let owned: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM email_codes WHERE id = $1 AND person_id = $2)")
        .bind(req.challenge)
        .bind(user.id)
        .fetch_one(&st.db)
        .await?;
    if !owned {
        return Err(AppError::bad(EXPIRED));
    }
    let row = consume(&st, req.challenge, "bind", &req.code, false).await?;
    let codes: Vec<String> = (0..BACKUP_CODES).map(|_| code::new_backup_code()).collect();
    let mut tx = st.db.begin().await?;
    sqlx::query("UPDATE persons SET two_factor_email = $2 WHERE id = $1").bind(user.id).bind(&row.email).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM backup_codes WHERE person_id = $1").bind(user.id).execute(&mut *tx).await?;
    for c in &codes {
        sqlx::query("INSERT INTO backup_codes (person_id, code_hash) VALUES ($1, $2)")
            .bind(user.id)
            .bind(code::hash(&st.cfg.secrets_key, user.id, c))
            .execute(&mut *tx)
            .await?;
    }
    audit::log(&mut *tx, user.id, "two_factor_on", "person", user.id, json!({})).await;
    tx.commit().await?;
    Ok(Json(json!({ "backup_codes": codes })))
}

#[derive(Deserialize)]
pub struct DisableReq {
    pub current_code: Option<String>,
}

/// POST /auth/2fa/disable — faqat ixtiyoriy rollar uchun
pub async fn disable(user: AuthUser, State(st): State<AppState>, Json(req): Json<DisableReq>) -> AppResult<Json<Value>> {
    if required(&st, user.role) {
        return Err(AppError::bad("Xodimlar uchun email himoyasi majburiy"));
    }
    check_current(&st, user.id, req.current_code.as_deref()).await?;
    remove(&st.db, user.id).await?;
    audit::log(&st.db, user.id, "two_factor_off", "person", user.id, json!({})).await;
    Ok(Json(json!({ "ok": true })))
}

/// Himoyani to'liq o'chirish (o'zi, rahbar yoki server buyrug'i)
pub async fn remove(db: &sqlx::PgPool, person: Uuid) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE persons SET two_factor_email = NULL WHERE id = $1").bind(person).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM backup_codes WHERE person_id = $1").bind(person).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM email_codes WHERE person_id = $1").bind(person).execute(&mut *tx).await?;
    tx.commit().await
}

/// DELETE /persons/{id}/two-factor — rahbar boshqaradigan xodimining himoyasini o'chiradi (email yo'qolganda)
pub async fn reset(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let role: Option<Role> = sqlx::query_scalar("SELECT role FROM persons WHERE id = $1 AND deleted_at IS NULL AND ($2::uuid IS NULL OR tenant_id = $2)")
        .bind(id)
        .bind(user.scope())
        .fetch_optional(&st.db)
        .await?;
    let role = role.ok_or(AppError::NotFound("Foydalanuvchi"))?;
    if !user.role.can_manage(role) {
        return Err(AppError::Forbidden);
    }
    remove(&st.db, id).await?;
    // Email boshqaga o'tib qolgan bo'lishi mumkin — ochiq sessiyalar ham yopiladi
    sqlx::query("UPDATE persons SET token_version = token_version + 1 WHERE id = $1").bind(id).execute(&st.db).await?;
    audit::log(&st.db, user.id, "two_factor_reset", "person", id, json!({ "role": role })).await;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
#[path = "two_factor_tests.rs"]
mod tests;
