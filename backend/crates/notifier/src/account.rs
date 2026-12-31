//! Telegram akkauntni admin paneldan ulash: `telegram_auth` jadvalidagi so'rovlarni (telefon, kod, 2FA parol,
//! uzish) TDLib'ga o'tkazadi va holatni jadvalga qaytaradi. API bilan boshqa aloqa yo'q (docs/telegram-account.md).
//!
//! Kod va parol faqat shu yerda, o'qilgan zahoti bazadan o'chiriladi; log'ga hech qachon yozilmaydi.

use std::{sync::Arc, time::Duration};

use sqlx::PgPool;
use tdlib_rs::{enums::AuthorizationState, types};

use crate::telegram::{AccountInfo, Telegram};

/// Panel ko'radigan holat: (state, parol eslatmasi, xato kodi)
pub fn map_state(s: Option<&AuthorizationState>) -> (&'static str, Option<String>, Option<&'static str>) {
    match s {
        Some(AuthorizationState::WaitPhoneNumber) => ("wait_phone", None, None),
        Some(AuthorizationState::WaitCode(_)) => ("wait_code", None, None),
        Some(AuthorizationState::WaitPassword(p)) => {
            ("wait_password", Some(p.password_hint.clone()).filter(|h| !h.is_empty()), None)
        }
        Some(AuthorizationState::Ready) => ("ready", None, None),
        // Email, boshqa qurilmada tasdiqlash, ro'yxatdan o'tmagan raqam — panelda bajarib bo'lmaydi
        Some(
            AuthorizationState::WaitEmailAddress(_)
            | AuthorizationState::WaitEmailCode(_)
            | AuthorizationState::WaitOtherDeviceConfirmation(_)
            | AuthorizationState::WaitRegistration(_)
            | AuthorizationState::WaitPremiumPurchase(_),
        ) => ("error", None, Some("unsupported")),
        _ => ("disconnected", None, None),
    }
}

/// TDLib xatosi → (panel kodi, FLOOD_WAIT soniyalari)
pub fn map_error(code: i32, message: &str) -> (&'static str, Option<i64>) {
    let m = message.to_uppercase();
    let wait = || {
        message
            .split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .next_back()
            .and_then(|p| p.parse::<i64>().ok())
    };
    if code == 429 || m.contains("FLOOD") || m.contains("TOO MANY REQUESTS") {
        ("flood", Some(wait().unwrap_or(60)))
    } else if m.contains("PHONE_NUMBER_BANNED") {
        ("phone_banned", None)
    } else if m.contains("PHONE_NUMBER_INVALID") || m.contains("PHONE_NUMBER_EMPTY") {
        ("phone_invalid", None)
    } else if m.contains("PHONE_CODE_EXPIRED") {
        ("code_expired", None)
    } else if m.contains("PHONE_CODE_INVALID") || m.contains("PHONE_CODE_EMPTY") {
        ("code_invalid", None)
    } else if m.contains("PASSWORD_HASH_INVALID") || m.contains("PASSWORD_INVALID") {
        ("password_invalid", None)
    } else {
        ("other", None)
    }
}

type Taken = (String, Option<String>);

/// Bajarilmagan so'rovni oladi va bir zumda tozalaydi (kod/parol bazada qolmasin)
async fn take(db: &PgPool) -> sqlx::Result<Option<Taken>> {
    sqlx::query_as(
        "UPDATE telegram_auth t SET request = NULL, payload = NULL
         FROM (SELECT request, payload FROM telegram_auth WHERE id = 1 AND request IS NOT NULL FOR UPDATE) old
         WHERE t.id = 1 RETURNING old.request, old.payload",
    )
    .fetch_optional(db)
    .await
}

async fn execute(tg: &Telegram, (request, payload): Taken) -> Result<(), (&'static str, Option<i64>)> {
    let tdlib = |e: types::Error| map_error(e.code, &e.message);
    let payload = payload.unwrap_or_default();
    match request.as_str() {
        "send_phone" => tg.send_phone(payload).await.map_err(tdlib),
        "send_code" => tg.send_code(payload).await.map_err(tdlib),
        "send_password" => tg.send_password(payload).await.map_err(tdlib),
        "logout" => tg.reset().await.map_err(|e| {
            tracing::error!(error = %e, "akkauntni uzib bo'lmadi");
            ("other", None)
        }),
        other => {
            tracing::warn!(request = other, "noma'lum so'rov");
            Err(("other", None))
        }
    }
}

/// Ishga tushganda: oldingi ishga tushishdan qolgan so'rov va yuklarni tozalaydi
pub async fn clear_stale(db: &PgPool) -> sqlx::Result<()> {
    sqlx::query("UPDATE telegram_auth SET request = NULL, payload = NULL, error_code = NULL, retry_after = NULL WHERE id = 1")
        .execute(db)
        .await?;
    Ok(())
}

/// Asosiy sikl: har soniyada so'rovni bajaradi va holat + yurak urishini (`heartbeat_at`) yozadi
pub async fn serve(db: PgPool, tg: Arc<Telegram>) {
    let mut account: Option<AccountInfo> = None;
    let mut last_ready = false;
    loop {
        let mut error: Option<(&'static str, Option<i64>)> = None;
        match take(&db).await {
            Ok(Some(req)) => {
                tracing::info!(request = %req.0, "Telegram ulash so'rovi");
                if let Err(e) = execute(&tg, req).await {
                    error = Some(e);
                }
                // TDLib yangi holatga o'tishi uchun qisqa kutamiz — panel darhol yangi bosqichni ko'rsin
                tg.state_changed(Duration::from_secs(5)).await;
            }
            Ok(None) => {}
            Err(e) => tracing::error!(error = ?e, "telegram_auth o'qilmadi"),
        }

        let state = tg.auth_state();
        let (name, hint, state_err) = map_state(state.as_ref());
        let ready = name == "ready";
        if ready && (!last_ready || account.is_none()) {
            account = tg.account().await.map_err(|e| tracing::warn!(error = %e, "akkaunt ma'lumoti olinmadi")).ok();
        }
        if !ready {
            account = None;
        }
        last_ready = ready;

        let (code, retry) = match (error, state_err) {
            (Some((c, r)), _) => (Some(c), r),
            (None, Some(c)) => (Some(c), None),
            _ => (None, None),
        };
        // Xato faqat yangi bo'lsa yoziladi; xatosiz tikda oldingi xato (panel ko'rsin) saqlanadi
        let res = sqlx::query(
            "UPDATE telegram_auth SET state = $1, password_hint = $2, heartbeat_at = now(),
                    account_name = $3, account_username = $4, account_phone_masked = $5,
                    error_code = CASE WHEN $6::text IS NOT NULL THEN $6
                                      WHEN $1 IN ('ready', 'disconnected') THEN NULL
                                      ELSE error_code END,
                    retry_after = CASE WHEN $6::text IS NOT NULL THEN now() + make_interval(secs => $7::float8) ELSE retry_after END,
                    updated_at = CASE WHEN state IS DISTINCT FROM $1 THEN now() ELSE updated_at END
             WHERE id = 1",
        )
        .bind(name)
        .bind(hint)
        .bind(account.as_ref().map(|a| a.name.as_str()))
        .bind(account.as_ref().and_then(|a| a.username.as_deref()))
        .bind(account.as_ref().map(|a| a.phone.as_str()))
        .bind(code)
        .bind(retry.map(|r| r as f64))
        .execute(&db)
        .await;
        if let Err(e) = res {
            tracing::error!(error = ?e, "telegram_auth yozilmadi");
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegram_errors_map_to_panel_codes() {
        assert_eq!(map_error(400, "PHONE_NUMBER_INVALID"), ("phone_invalid", None));
        assert_eq!(map_error(400, "PHONE_NUMBER_BANNED"), ("phone_banned", None));
        assert_eq!(map_error(400, "PHONE_CODE_INVALID"), ("code_invalid", None));
        assert_eq!(map_error(400, "PHONE_CODE_EXPIRED"), ("code_expired", None));
        assert_eq!(map_error(400, "PASSWORD_HASH_INVALID"), ("password_invalid", None));
        assert_eq!(map_error(429, "Too Many Requests: retry after 37"), ("flood", Some(37)));
        assert_eq!(map_error(420, "FLOOD_WAIT_300"), ("flood", Some(300)));
        assert_eq!(map_error(429, "Too Many Requests"), ("flood", Some(60)));
        assert_eq!(map_error(500, "INTERNAL"), ("other", None));
    }

    #[test]
    fn auth_states_map_to_panel_states() {
        assert_eq!(map_state(None).0, "disconnected");
        assert_eq!(map_state(Some(&AuthorizationState::WaitTdlibParameters)).0, "disconnected");
        assert_eq!(map_state(Some(&AuthorizationState::WaitPhoneNumber)).0, "wait_phone");
        assert_eq!(map_state(Some(&AuthorizationState::Ready)).0, "ready");
        assert_eq!(map_state(Some(&AuthorizationState::Closed)).0, "disconnected");
        let pw = AuthorizationState::WaitPassword(types::AuthorizationStateWaitPassword {
            password_hint: "ismim".into(),
            ..Default::default()
        });
        assert_eq!(map_state(Some(&pw)), ("wait_password", Some("ismim".into()), None));
        let reg = AuthorizationState::WaitRegistration(Default::default());
        assert_eq!(map_state(Some(&reg)), ("error", None, Some("unsupported")));
    }
}
