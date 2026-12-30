//! Barcha `/api` so'rovlari uchun tezlik chegarasi (daqiqalik):
//! - kirgan sessiya: `RATE_LIMIT_PER_MIN` (default 100);
//! - kirmagan so'rov (yoki soxta token): IP bo'yicha `ANON_LIMIT`;
//! - bitta IP'dan jami: `IP_LIMIT` (bir nechta sessiya ochib aylanib o'tmaslik uchun);
//! - qimmat amallar (AI prompt, audio, fayl): foydalanuvchi bo'yicha `HEAVY_LIMIT`.

use std::net::SocketAddr;

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, HeaderValue, Method, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use jsonwebtoken::{DecodingKey, Validation, decode};

use crate::{auth::Claims, error::AppError, limits::Policy, modules::chat::client_ip, state::AppState};

const TOO_MANY: &str = "Juda ko'p so'rov. Bir daqiqadan so'ng urinib ko'ring";

/// Faqat imzo va muddat tekshiriladi (bazasiz): sessiya tirikligini `AuthUser` tekshiradi
fn claims(st: &AppState, headers: &HeaderMap) -> Option<Claims> {
    let token = headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")?;
    let key = DecodingKey::from_secret(st.cfg.jwt_secret.as_bytes());
    decode::<Claims>(token, &key, &Validation::default()).ok().map(|d| d.claims)
}

/// AI, ovoz yoki og'ir fayl ishlovini boshlaydigan so'rovlar. Yangi shunday endpoint qo'shilsa — shu yerga.
fn is_heavy(method: &Method, path: &str) -> bool {
    if method != Method::POST {
        return false;
    }
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    matches!(
        parts.as_slice(),
        ["api", "groups", _, "plan", "assist" | "audio" | "extract"]
            | ["api", "groups", _, "plan", _, "chat" | "audio"]
            | ["api", "my", "groups", _, "lessons", _, "audio"]
            | ["api", "tts", "voices", "sample"]
            | ["api", "api-keys", _, "chat"]
            | ["api", "agent", "cases", "run"]
            | ["api", "agent", "cases", _, "reply"]
            | ["api", "files", "images"]
    )
}

fn rejected() -> Response {
    let mut res = AppError::TooManyRequests(TOO_MANY).into_response();
    res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
    res
}

pub async fn rate_limit(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let path = req.uri().path();
    // Suratlar (statik fayllar) va sog'liq tekshiruvi hisoblanmaydi
    if !path.starts_with("/api/") || path.starts_with("/api/public/files/") {
        return next.run(req).await;
    }
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0)
        .unwrap_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)));
    let ip = client_ip(st.cfg.trust_proxy, req.headers(), peer);
    if !st.limits.check(Policy::Ip, &[&ip]).await {
        return rejected();
    }
    let ok = match claims(&st, req.headers()) {
        Some(c) => {
            st.limits.check(Policy::Session, &[&c.sid.to_string()]).await
                && (!is_heavy(req.method(), path) || st.limits.check(Policy::Heavy, &[&c.sub.to_string()]).await)
        }
        None => st.limits.check(Policy::Anon, &[&ip]).await,
    };
    if ok { next.run(req).await } else { rejected() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{auth::{Role, issue_token}, test_support as ts};
    use axum::{body::Body, http::StatusCode};
    use sqlx::PgPool;
    use tower::ServiceExt;

    #[test]
    fn heavy_routes() {
        let post = Method::POST;
        for p in [
            "/api/groups/x/plan/audio",
            "/api/groups/x/plan/2/audio",
            "/api/groups/x/plan/2/chat",
            "/api/groups/x/plan/assist",
            "/api/my/groups/x/lessons/1/audio",
            "/api/tts/voices/sample",
        ] {
            assert!(is_heavy(&post, p), "{p}");
        }
        assert!(!is_heavy(&Method::GET, "/api/groups/x/plan/audio"), "holatni so'rash arzon");
        assert!(!is_heavy(&post, "/api/groups/x/students"));
    }

    async fn call(st: &AppState, method: Method, path: &str, token: Option<&str>) -> Response {
        let app = crate::modules::router()
            .with_state(st.clone())
            .layer(axum::middleware::from_fn_with_state(st.clone(), rate_limit));
        let mut req = Request::builder().method(method).uri(path);
        if let Some(t) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn session_and_anonymous_limits(db: PgPool) {
        let st = crate::state::AppState::for_test(db.clone());
        let u = ts::person(&db, Role::Admin, "limit_admin").await;
        let token = issue_token(&st, u.id, u.role, u.sid, false, 0).unwrap();
        for _ in 0..crate::limits::SESSION_LIMIT {
            assert_eq!(call(&st, Method::GET, "/api/auth/me", Some(&token)).await.status(), StatusCode::OK);
        }
        let res = call(&st, Method::GET, "/api/auth/me", Some(&token)).await;
        assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(res.headers()[header::RETRY_AFTER], "60");
        // Boshqa sessiya — o'z hisobi
        let sid = ts::session(&db, u.id).await;
        let other = issue_token(&st, u.id, u.role, sid, false, 0).unwrap();
        assert_eq!(call(&st, Method::GET, "/api/auth/me", Some(&other)).await.status(), StatusCode::OK);
        // Soxta token yangi hisob ochmaydi: IP bo'yicha sanaladi
        for i in 0..crate::limits::ANON_LIMIT {
            let fake = format!("soxta{i}");
            assert_eq!(call(&st, Method::GET, "/api/auth/me", Some(&fake)).await.status(), StatusCode::UNAUTHORIZED);
        }
        let res = call(&st, Method::GET, "/api/auth/me", Some("yana")).await;
        assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn heavy_limit_is_per_user(db: PgPool) {
        let st = crate::state::AppState::for_test(db.clone());
        let u = ts::person(&db, Role::Admin, "heavy_admin").await;
        let token = issue_token(&st, u.id, u.role, u.sid, false, 0).unwrap();
        let path = "/api/tts/voices/sample";
        for _ in 0..crate::limits::HEAVY_LIMIT {
            assert_ne!(call(&st, Method::POST, path, Some(&token)).await.status(), StatusCode::TOO_MANY_REQUESTS);
        }
        // Yangi sessiya ochish qimmat amallar limitini yangilamaydi
        let sid = ts::session(&db, u.id).await;
        let other = issue_token(&st, u.id, u.role, sid, false, 0).unwrap();
        assert_eq!(call(&st, Method::POST, path, Some(&other)).await.status(), StatusCode::TOO_MANY_REQUESTS);
    }
}
