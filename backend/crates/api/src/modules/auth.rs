//! Kirish, joriy foydalanuvchi va login/parolni yangilash.
//!
//! Tizimga **login (username) yoki telefon** bilan kiriladi.
//! Default owner (`OWNER_LOGIN` / `OWNER_PASSWORD`) `must_change_password = true` bilan yaratiladi:
//! u kirganda token `pwc` belgisi bilan beriladi va `POST /auth/credentials` orqali
//! login va parolni yangilamaguncha boshqa hech bir endpoint ishlamaydi.

use std::net::SocketAddr;

use axum::{
    Json,
    extract::{ConnectInfo, State},
    http::HeaderMap,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    auth::{AuthUser, Role, hash_password, issue_token, verify_password},
    error::{AppError, AppResult},
    modules::{
        audit, captcha, sessions,
        persons::{PERSON_COLS, Person, normalize_phone},
    },
    state::AppState,
};

#[derive(Deserialize)]
pub struct LoginReq {
    /// Login (username) yoki telefon raqam
    #[serde(alias = "phone")]
    pub login: String,
    pub password: String,
    pub captcha_id: Option<uuid::Uuid>,
    pub captcha: Option<String>,
    /// Brauzerning barqaror id'si (qayta kirishda o'z sessiyasining o'rnini oladi)
    pub device_id: Option<uuid::Uuid>,
}

const BAD_CREDENTIALS: &str = "Login yoki parol noto'g'ri";

/// Telefonga o'xshasa normallashtiradi, aks holda login sifatida (kichik harf) qaytaradi
fn login_key(raw: &str) -> (String, Option<String>) {
    let raw = raw.trim();
    let digits = raw.chars().filter(|c| c.is_ascii_digit()).count();
    let looks_like_phone = raw.starts_with('+')
        || (digits >= 9 && digits == raw.chars().filter(|c| !c.is_whitespace() && *c != '-').count());
    let phone = looks_like_phone.then(|| normalize_phone(raw));
    (raw.to_lowercase(), phone)
}

pub async fn login(
    State(st): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<LoginReq>,
) -> AppResult<Json<Value>> {
    let (username, phone) = login_key(&req.login);
    // IP + login bo'yicha: 5 daqiqada 10 urinish (captcha'dan ham oldin). Login kalitda xeshlangan.
    let ip = crate::modules::chat::client_ip(st.cfg.trust_proxy, &headers, peer);
    let key = format!("{ip}:{}", crate::limits::fingerprint(phone.as_deref().unwrap_or(&username)));
    if !st.limits.check(crate::limits::Policy::Login, &[&key]).await {
        return Err(AppError::TooManyRequests(
            "Juda ko'p kirish urinishi. 5 daqiqadan so'ng qayta urinib ko'ring",
        ));
    }
    // Captcha parol tekshiruvidan OLDIN: har bir parol urinishi yangi captcha talab qiladi
    captcha::verify(&st, req.captcha_id, req.captcha.as_deref()).await?;
    let row: Option<(uuid::Uuid, Role, Option<String>, String, bool, i32)> = sqlx::query_as(
        "SELECT id, role, password_hash, status, must_change_password, token_version FROM persons
         WHERE deleted_at IS NULL AND (lower(username) = $1 OR ($2::text IS NOT NULL AND phone = $2))
         LIMIT 1",
    )
    .bind(&username)
    .bind(phone)
    .fetch_optional(&st.db)
    .await?;

    let Some((id, role, Some(hash), status, must_change, ver)) = row else {
        return Err(AppError::bad(BAD_CREDENTIALS));
    };
    if status != "active" || !verify_password(&req.password, &hash) {
        return Err(AppError::bad(BAD_CREDENTIALS));
    }
    sqlx::query("UPDATE persons SET last_login_at = now() WHERE id = $1")
        .bind(id)
        .execute(&st.db)
        .await?;
    let sid = sessions::open(&st, id, ver, req.device_id, &ip, &headers).await?;
    let token = issue_token(&st, id, role, sid, must_change, ver)?;
    let person: Person = sqlx::query_as(&format!("SELECT {PERSON_COLS} FROM persons WHERE id = $1"))
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    Ok(Json(json!({ "token": token, "user": person })))
}

pub async fn me(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Person>> {
    let p: Person = sqlx::query_as(&format!(
        "SELECT {PERSON_COLS} FROM persons WHERE id = $1 AND deleted_at IS NULL"
    ))
    .bind(user.id)
    .fetch_optional(&st.db)
    .await?
    .ok_or(AppError::Unauthorized)?;
    Ok(Json(p))
}

#[derive(Deserialize)]
pub struct LanguageReq {
    pub language: crate::i18n::Lang,
}

/// Panel tilini saqlash (keyingi kirishda shu til tiklanadi)
pub async fn set_language(
    user: AuthUser,
    State(st): State<AppState>,
    Json(req): Json<LanguageReq>,
) -> AppResult<Json<Value>> {
    sqlx::query("UPDATE persons SET language = $2 WHERE id = $1")
        .bind(user.id)
        .bind(req.language)
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "ok": true, "language": req.language })))
}

#[derive(Deserialize)]
pub struct CredentialsReq {
    pub captcha_id: Option<uuid::Uuid>,
    pub captcha: Option<String>,
    pub current_password: String,
    /// Yangi login. Majburiy yangilashda talab qilinadi, boshqa paytda ixtiyoriy.
    pub new_login: Option<String>,
    /// Yangi parol. Bo'sh bo'lsa parol o'zgarmaydi (majburiy yangilashdan tashqari).
    pub new_password: Option<String>,
    pub full_name: Option<String>,
    pub phone: Option<String>,
}

pub fn validate_login(login: &str) -> Result<(), AppError> {
    let ok = (3..=64).contains(&login.len())
        && login
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-' | '@'));
    if !ok {
        return Err(AppError::bad(
            "Faqat kichik lotin harf, raqam va _ . - @ belgilari (3–64)",
        ));
    }
    if login.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::bad(
            "Login faqat raqamlardan iborat bo'lmasin (telefon bilan adashadi)",
        ));
    }
    Ok(())
}

pub fn validate_password(pass: &str, login: Option<&str>) -> Result<(), AppError> {
    if pass.chars().count() < 8 {
        return Err(AppError::bad("Parol kamida 8 belgidan iborat bo'lsin"));
    }
    if !pass.chars().any(|c| c.is_ascii_digit()) || !pass.chars().any(|c| c.is_alphabetic()) {
        return Err(AppError::bad("Parolda kamida bitta harf va bitta raqam bo'lsin"));
    }
    if login.is_some_and(|l| pass.to_lowercase().contains(l)) {
        return Err(AppError::bad("Parol loginni o'z ichiga olmasin"));
    }
    Ok(())
}

/// O'z login/parolini yangilash. Default owner birinchi kirishda shu yerga yo'naltiriladi.
pub async fn update_credentials(
    user: AuthUser,
    State(st): State<AppState>,
    Json(req): Json<CredentialsReq>,
) -> AppResult<Json<Value>> {
    captcha::verify(&st, req.captcha_id, req.captcha.as_deref()).await?;
    let (hash, must_change, current_login): (Option<String>, bool, Option<String>) = sqlx::query_as(
        "SELECT password_hash, must_change_password, username FROM persons WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(user.id)
    .fetch_optional(&st.db)
    .await?
    .ok_or(AppError::Unauthorized)?;

    if !hash
        .as_deref()
        .is_some_and(|h| verify_password(&req.current_password, h))
    {
        return Err(AppError::bad("Joriy parol noto'g'ri"));
    }

    let new_login = req
        .new_login
        .as_deref()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty());
    let new_password = req.new_password.as_deref().filter(|p| !p.is_empty());

    if must_change {
        // Default owner: login ham hammaga ma'lum — u ham almashtirilishi shart.
        // Boshqa xodimlar (vaqtinchalik parol berilgan) — faqat parol.
        let default_login = current_login.as_deref() == Some(st.cfg.owner_login.as_str());
        if default_login {
            let Some(l) = new_login.as_deref() else {
                return Err(AppError::bad("Yangi login kiriting"));
            };
            if l == st.cfg.owner_login {
                return Err(AppError::bad(format!(
                    "Default login (\"{}\") dan boshqa login tanlang",
                    st.cfg.owner_login
                )));
            }
        }
        if new_password.is_none() {
            return Err(AppError::bad("Yangi parol kiriting"));
        }
    }
    if let Some(l) = new_login.as_deref() {
        validate_login(l)?;
    }
    if let Some(p) = new_password {
        if p == req.current_password {
            return Err(AppError::bad("Yangi parol eskisidan farq qilishi kerak"));
        }
        validate_password(p, new_login.as_deref().or(current_login.as_deref()))?;
    }

    let new_hash = new_password.map(hash_password).transpose()?;
    let res = sqlx::query(
        "UPDATE persons SET
            username = COALESCE($2, username),
            password_hash = COALESCE($3, password_hash),
            full_name = COALESCE($4, full_name),
            phone = COALESCE($5, phone),
            must_change_password = FALSE
         WHERE id = $1",
    )
    .bind(user.id)
    .bind(&new_login)
    .bind(new_hash)
    .bind(req.full_name.as_deref().map(str::trim).filter(|s| s.len() >= 2))
    .bind(
        req.phone
            .as_deref()
            .filter(|p| p.chars().filter(char::is_ascii_digit).count() >= 9)
            .map(normalize_phone),
    )
    .execute(&st.db)
    .await;
    if let Err(sqlx::Error::Database(e)) = &res
        && e.is_unique_violation()
    {
        return Err(AppError::Conflict(
            "Bu login yoki telefon boshqa foydalanuvchida bor".into(),
        ));
    }
    res?;

    audit::log(
        &st.db,
        user.id,
        "update_credentials",
        "person",
        user.id,
        json!({ "login_changed": new_login.is_some(), "password_changed": new_password.is_some(), "forced": must_change }),
    )
    .await;

    // Yangi token — `pwc` belgisisiz
    let ver: i32 = sqlx::query_scalar("SELECT token_version FROM persons WHERE id = $1")
        .bind(user.id)
        .fetch_one(&st.db)
        .await?;
    // Parol o'zgargan bo'lsa boshqa qurilmalar chiqib ketadi, joriysi qoladi
    sqlx::query("UPDATE auth_sessions SET token_version = $2 WHERE id = $1").bind(user.sid).bind(ver).execute(&st.db).await?;
    let token = issue_token(&st, user.id, user.role, user.sid, false, ver)?;
    let person: Person = sqlx::query_as(&format!("SELECT {PERSON_COLS} FROM persons WHERE id = $1"))
        .bind(user.id)
        .fetch_one(&st.db)
        .await?;
    Ok(Json(json!({ "token": token, "user": person })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_keys() {
        assert_eq!(login_key("Owner"), ("owner".into(), None));
        assert_eq!(login_key("+998 90 111 22 33").1.as_deref(), Some("+998901112233"));
        assert_eq!(login_key("901112233").1.as_deref(), Some("+998901112233"));
        assert_eq!(login_key("obiljon_r").1, None);
    }

    #[test]
    fn logins() {
        assert!(validate_login("obiljon").is_ok());
        assert!(validate_login("it.park_01").is_ok());
        assert!(validate_login("obiljon_rakhimov_1_owner_2_admin_3@gmail.com").is_ok());
        assert!(validate_login(&"a".repeat(65)).is_err());
        assert!(validate_login("a b@c.com").is_err());
        assert!(validate_login("ab").is_err());
        assert!(validate_login("Obiljon").is_err());
        assert!(validate_login("123456").is_err());
    }

    #[test]
    fn passwords() {
        assert!(validate_password("Kuchli2026", Some("obiljon")).is_ok());
        assert!(validate_password("qisqa1", None).is_err());
        assert!(validate_password("faqatharflar", None).is_err());
        assert!(validate_password("obiljon2026", Some("obiljon")).is_err());
    }
}
