//! Telegram yuboruvchi akkauntni paneldan ulash: telefon → kod → (2FA parol) → tayyor; uzish.
//!
//! TDLib faqat `notifier` jarayonida yashaydi. API so'rovni yagona `telegram_auth` qatoriga yozadi,
//! notifier uni bajarib holatni o'sha qatorga qaytaradi (docs/telegram-account.md). Kod va parol
//! `payload` da faqat notifier o'qiguncha turadi; javobda, logda va audit'da hech qachon ko'rinmaydi.

use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    auth::{AuthUser, Role},
    error::{AppError, AppResult},
    limits::Policy,
    modules::audit,
    state::AppState,
};

/// Notifier shundan uzoq javob bermasa — ishlamayapti deb hisoblanadi
const ONLINE_SECS: i32 = 15;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Account {
    pub name: String,
    pub username: Option<String>,
    pub phone: String,
}

#[derive(Serialize, Debug)]
pub struct Status {
    /// Notifier ishlayaptimi (TELEGRAM_ENABLED=true va jarayon tirik)
    pub online: bool,
    /// disconnected | wait_phone | wait_code | wait_password | ready | error
    pub state: String,
    /// So'rov yuborilgan, notifier hali bajarmagan
    pub pending: bool,
    pub account: Option<Account>,
    pub password_hint: Option<String>,
    /// phone_invalid | phone_banned | code_invalid | code_expired | password_invalid | flood | unsupported | other
    pub error: Option<String>,
    /// `flood` bo'lganda necha soniyadan keyin urinish mumkin
    pub retry_after_secs: Option<i64>,
}

fn manage(user: &AuthUser) -> AppResult<()> {
    user.require(&[Role::Owner, Role::Admin])
}

type Row = (
    String,
    bool,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    bool,
);

async fn status(st: &AppState) -> AppResult<Status> {
    let r: Row = sqlx::query_as(
        "SELECT state, request IS NOT NULL, account_name, account_username, account_phone_masked,
                password_hint, error_code,
                CASE WHEN retry_after > now() THEN CEIL(EXTRACT(EPOCH FROM retry_after - now()))::bigint END,
                COALESCE(heartbeat_at > now() - make_interval(secs => $1), false)
         FROM telegram_auth WHERE id = 1",
    )
    .bind(f64::from(ONLINE_SECS))
    .fetch_one(&st.db)
    .await?;
    let (state, pending, name, username, phone, hint, error, retry, online) = r;
    let account = match (state.as_str(), name, phone) {
        ("ready", Some(name), Some(phone)) => Some(Account { name, username, phone }),
        _ => None,
    };
    Ok(Status {
        online,
        state: if online { state } else { "disconnected".into() },
        pending: online && pending,
        account: if online { account } else { None },
        password_hint: hint,
        error,
        retry_after_secs: retry,
    })
}

pub async fn get(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Status>> {
    manage(&user)?;
    Ok(Json(status(&st).await?))
}

/// So'rovni navbatga qo'yadi: notifier tirik, holat mos va oldingi so'rov bajarilgan bo'lishi shart
async fn submit(st: &AppState, user: &AuthUser, request: &str, payload: Option<&str>, allowed: &[&str]) -> AppResult<Json<Status>> {
    manage(user)?;
    if !st.limits.check(Policy::Telegram, &[&format!("u:{}", user.id)]).await {
        return Err(AppError::TooManyRequests("Juda ko'p urinish — 10 daqiqadan keyin qayta urinib ko'ring"));
    }
    let cur = status(st).await?;
    if !cur.online {
        return Err(AppError::Conflict("Xabar yuboruvchi xizmat (notifier) ishlamayapti — TELEGRAM_ENABLED=true qilib ishga tushiring".into()));
    }
    if cur.pending {
        return Err(AppError::Conflict("Oldingi so'rov hali bajarilmoqda — bir oz kuting".into()));
    }
    if !allowed.contains(&cur.state.as_str()) {
        return Err(AppError::Conflict("Bu bosqich hozir mumkin emas — sahifani yangilang".into()));
    }
    // Shartlar bilan atomar: ikki so'rov bir vaqtda kelsa, faqat biri o'tadi
    let done = sqlx::query(
        "UPDATE telegram_auth SET request = $1, payload = $2, error_code = NULL, retry_after = NULL,
                updated_by = $3, updated_at = now()
         WHERE id = 1 AND request IS NULL AND state = ANY($4)",
    )
    .bind(request)
    .bind(payload)
    .bind(user.id)
    .bind(allowed)
    .execute(&st.db)
    .await?
    .rows_affected();
    if done == 0 {
        return Err(AppError::Conflict("Oldingi so'rov hali bajarilmoqda — bir oz kuting".into()));
    }
    // Faqat bosqich nomi: telefon, kod va parol audit'ga YOZILMAYDI
    audit::log(&st.db, user.id, request, "telegram_auth", 1, json!({})).await;
    Ok(Json(status(st).await?))
}

#[derive(Deserialize)]
pub struct PhoneReq {
    pub phone: String,
}

/// `+998 90 123-45-67` → `+998901234567`; noto'g'ri bo'lsa `None`
fn normalize_phone(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| !matches!(c, ' ' | '-' | '(' | ')')).collect();
    let body = digits.strip_prefix('+')?;
    let ok = (9..=15).contains(&body.len()) && body.bytes().all(|b| b.is_ascii_digit()) && !body.starts_with('0');
    ok.then_some(digits)
}

pub async fn phone(user: AuthUser, State(st): State<AppState>, Json(req): Json<PhoneReq>) -> AppResult<Json<Status>> {
    let p = normalize_phone(req.phone.trim())
        .ok_or_else(|| AppError::bad("Telefon raqam noto'g'ri — +998901234567 ko'rinishida kiriting"))?;
    submit(&st, &user, "send_phone", Some(&p), &["wait_phone"]).await
}

#[derive(Deserialize)]
pub struct CodeReq {
    pub code: String,
}

pub async fn code(user: AuthUser, State(st): State<AppState>, Json(req): Json<CodeReq>) -> AppResult<Json<Status>> {
    let c = req.code.trim();
    if !(4..=8).contains(&c.len()) || !c.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::bad("Kod faqat raqamlardan iborat (4–8 ta) bo'lishi kerak"));
    }
    submit(&st, &user, "send_code", Some(c), &["wait_code"]).await
}

#[derive(Deserialize)]
pub struct PasswordReq {
    pub password: String,
}

pub async fn password(user: AuthUser, State(st): State<AppState>, Json(req): Json<PasswordReq>) -> AppResult<Json<Status>> {
    if req.password.is_empty() || req.password.len() > 256 {
        return Err(AppError::bad("Ikki bosqichli parolni kiriting"));
    }
    submit(&st, &user, "send_password", Some(&req.password), &["wait_password"]).await
}

/// Uzish: ulangan akkauntni chiqaradi; ulanish bosqichida esa jarayonni bekor qilib boshidan boshlaydi
pub async fn logout(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Status>> {
    submit(&st, &user, "logout", None, &["wait_phone", "wait_code", "wait_password", "ready", "error"]).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support as ts;

    #[test]
    fn phone_is_normalized_and_validated() {
        assert_eq!(normalize_phone("+998 90 123-45-67").as_deref(), Some("+998901234567"));
        assert_eq!(normalize_phone("+1 (415) 555-0100").as_deref(), Some("+14155550100"));
        for bad in ["998901234567", "+0123456789", "+99890", "+99890123456789012", "+998abc123456", "", "+"] {
            assert_eq!(normalize_phone(bad), None, "{bad}");
        }
    }

    async fn set(db: &sqlx::PgPool, state: &str, online: bool) {
        sqlx::query("UPDATE telegram_auth SET state = $1, heartbeat_at = CASE WHEN $2 THEN now() END")
            .bind(state)
            .bind(online)
            .execute(db)
            .await
            .unwrap();
    }

    async fn stored(db: &sqlx::PgPool) -> (Option<String>, Option<String>) {
        sqlx::query_as("SELECT request, payload FROM telegram_auth").fetch_one(db).await.unwrap()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn only_owner_and_admin_and_only_when_notifier_is_alive(db: sqlx::PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm1").await;
        let teacher = ts::person_in(&db, Role::Teacher, "teach1", Some(admin.id)).await;
        let manager = ts::person_in(&db, Role::Manager, "men1", Some(admin.id)).await;
        let phone = || Json(PhoneReq { phone: "+998 90 123 45 67".into() });

        for u in [&teacher, &manager] {
            assert!(matches!(get(u.clone(), State(st.clone())).await, Err(AppError::Forbidden)));
            assert!(matches!(self::phone(u.clone(), State(st.clone()), phone()).await, Err(AppError::Forbidden)));
            assert!(matches!(logout(u.clone(), State(st.clone())).await, Err(AppError::Forbidden)));
        }

        // notifier yo'q: so'rov qabul qilinmaydi, kod/parol bazada qolib ketmaydi
        set(&db, "wait_phone", false).await;
        let s = get(admin.clone(), State(st.clone())).await.unwrap().0;
        assert_eq!((s.online, s.state.as_str()), (false, "disconnected"));
        assert!(matches!(self::phone(admin.clone(), State(st.clone()), phone()).await, Err(AppError::Conflict(_))));
        assert_eq!(stored(&db).await, (None, None));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn steps_follow_the_state_and_never_leak_secrets(db: sqlx::PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm1").await;
        let code = |c: &str| Json(CodeReq { code: c.into() });

        // noto'g'ri bosqich
        set(&db, "wait_phone", true).await;
        assert!(matches!(self::code(admin.clone(), State(st.clone()), code("12345")).await, Err(AppError::Conflict(_))));
        // noto'g'ri qiymatlar
        assert!(matches!(
            self::phone(admin.clone(), State(st.clone()), Json(PhoneReq { phone: "salom".into() })).await,
            Err(AppError::BadRequest(_))
        ));
        assert!(matches!(self::code(admin.clone(), State(st.clone()), code("12a45")).await, Err(AppError::BadRequest(_))));

        // telefon: so'rov va yuk yoziladi, holat javobida sir yo'q
        let s = self::phone(admin.clone(), State(st.clone()), Json(PhoneReq { phone: "+998 90 123 45 67".into() })).await.unwrap().0;
        assert!(s.pending);
        assert!(!serde_json::to_string(&s).unwrap().contains("998901234567"));
        assert_eq!(stored(&db).await, (Some("send_phone".into()), Some("+998901234567".into())));
        // bajarilmagan so'rov turganda yangisi kelmaydi
        assert!(matches!(
            self::phone(admin.clone(), State(st.clone()), Json(PhoneReq { phone: "+998901111111".into() })).await,
            Err(AppError::Conflict(_))
        ));

        // notifier bajardi: so'rov va yuk tozalanadi, kod bosqichi
        sqlx::query("UPDATE telegram_auth SET request = NULL, payload = NULL, state = 'wait_code', error_code = 'code_invalid'")
            .execute(&db)
            .await
            .unwrap();
        let s = get(admin.clone(), State(st.clone())).await.unwrap().0;
        assert_eq!((s.state.as_str(), s.pending, s.error.as_deref()), ("wait_code", false, Some("code_invalid")));
        let s = self::code(admin.clone(), State(st.clone()), code("12345")).await.unwrap().0;
        assert_eq!(s.error, None, "yangi urinish eski xatoni tozalaydi");
        assert_eq!(stored(&db).await, (Some("send_code".into()), Some("12345".into())));

        // audit'da faqat bosqich nomi
        let logged: Vec<(String, serde_json::Value)> =
            sqlx::query_as("SELECT action, payload FROM audit_log WHERE entity = 'telegram_auth' ORDER BY created_at").fetch_all(&db).await.unwrap();
        assert_eq!(logged.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["send_phone", "send_code"]);
        assert!(logged.iter().all(|l| !l.1.to_string().contains("12345") && !l.1.to_string().contains("998")));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn ready_shows_account_and_logout_works_in_any_connected_state(db: sqlx::PgPool) {
        let st = AppState::for_test(db.clone());
        let owner = ts::person(&db, Role::Owner, "own1").await;
        set(&db, "ready", true).await;
        sqlx::query("UPDATE telegram_auth SET account_name = 'IT Park', account_username = 'itpark', account_phone_masked = '+••••••••4567'")
            .execute(&db)
            .await
            .unwrap();
        let s = get(owner.clone(), State(st.clone())).await.unwrap().0;
        assert_eq!(s.account, Some(Account { name: "IT Park".into(), username: Some("itpark".into()), phone: "+••••••••4567".into() }));

        let s = logout(owner.clone(), State(st.clone())).await.unwrap().0;
        assert!(s.pending);
        assert_eq!(stored(&db).await, (Some("logout".into()), None));

        // notifier o'chib qolsa — akkaunt ma'lumoti ko'rsatilmaydi
        set(&db, "ready", false).await;
        let s = get(owner, State(st)).await.unwrap().0;
        assert!(s.account.is_none() && !s.online);
    }
}
