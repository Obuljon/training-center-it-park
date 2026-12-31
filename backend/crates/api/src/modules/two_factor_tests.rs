use std::{net::SocketAddr, sync::{Arc, Mutex}};

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{auth::Role, mail::Mailer, state::AppState, test_support as ts};

type Sent = Arc<Mutex<Vec<(String, String)>>>;

struct App {
    base: String,
    db: PgPool,
    sent: Sent,
}

async fn app(db: PgPool) -> (App, AppState) {
    let sent: Sent = Arc::default();
    let mut st = AppState::for_test(db.clone());
    st.mail = Some(Mailer::Memory(sent.clone()));
    let router = crate::modules::router().with_state(st.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/api", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap() });
    (App { base, db, sent }, st)
}

impl App {
    async fn call(&self, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
        let r = reqwest::Client::new()
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
    }

    async fn login(&self, login: &str) -> Value {
        let id: uuid::Uuid = sqlx::query_scalar("INSERT INTO captchas (answer) VALUES ('abcde') RETURNING id").fetch_one(&self.db).await.unwrap();
        let (status, v) = self.call("POST", "/auth/login", "", json!({ "login": login, "password": ts::PASSWORD, "captcha_id": id, "captcha": "abcde" })).await;
        assert_eq!(status, 200, "{v}");
        v
    }

    /// Oxirgi xatdagi 6 xonali kod
    fn code(&self) -> String {
        let body = self.sent.lock().unwrap().last().unwrap().1.clone();
        body.split(|c: char| !c.is_ascii_digit()).find(|s| s.len() == 6).unwrap().to_string()
    }

    /// Emailni ulaydi va zaxira kodlarni qaytaradi
    async fn enable(&self, token: &str, email: &str) -> Vec<String> {
        let (s, v) = self.call("POST", "/auth/2fa/email", token, json!({ "email": email })).await;
        assert_eq!(s, 200, "{v}");
        let (s, v) = self.call("POST", "/auth/2fa/confirm", token, json!({ "challenge": v["challenge"], "code": self.code() })).await;
        assert_eq!(s, 200, "{v}");
        serde_json::from_value(v["backup_codes"].clone()).unwrap()
    }

    async fn verify(&self, challenge: &Value, code: &str) -> (u16, Value) {
        self.call("POST", "/auth/2fa/login", "", json!({ "challenge": challenge, "code": code })).await
    }
}

fn wrong(code: &str) -> &'static str {
    if code == "000000" { "111111" } else { "000000" }
}

#[sqlx::test(migrations = "../../migrations")]
async fn staff_must_bind_email_then_logs_in_with_code(db: PgPool) {
    ts::person(&db, Role::Admin, "adm1").await;
    let (app, _) = app(db).await;

    // email yo'q xodim: token bor, lekin boshqa bo'limlar yopiq
    let v = app.login("adm1").await;
    let token = v["token"].as_str().unwrap().to_string();
    let (s, v) = app.call("GET", "/courses", &token, Value::Null).await;
    assert_eq!((s, v["error"].as_str()), (403, Some("email_required")));
    let (s, v) = app.call("GET", "/auth/2fa", &token, Value::Null).await;
    assert_eq!((s, v["required"].as_bool(), v["enabled"].as_bool()), (200, Some(true), Some(false)));

    let backup = app.enable(&token, "Admin.One@gmail.com").await;
    assert_eq!(backup.len(), 10);
    assert_eq!(app.call("GET", "/courses", &token, Value::Null).await.0, 200);

    // endi parol token bermaydi
    let v = app.login("adm1").await;
    assert!(v["token"].is_null());
    assert_eq!(v["two_factor"]["email"], "ad***@gmail.com");
    let ch = v["two_factor"]["challenge"].clone();
    let code = app.code();
    assert_eq!(app.verify(&ch, wrong(&code)).await.0, 400);
    let (s, v) = app.verify(&ch, &code).await;
    assert_eq!(s, 200, "{v}");
    assert!(v["token"].is_string() && v["user"]["two_factor"] == true);
    // kod bir martalik
    assert_eq!(app.verify(&ch, &code).await.0, 400);

    // zaxira kod ham bir martalik
    let ch = app.login("adm1").await["two_factor"]["challenge"].clone();
    assert_eq!(app.verify(&ch, &backup[0].to_uppercase()).await.0, 200);
    let ch = app.login("adm1").await["two_factor"]["challenge"].clone();
    assert_eq!(app.verify(&ch, &backup[0]).await.0, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn attempts_expiry_and_resend_limits(db: PgPool) {
    let admin = ts::person(&db, Role::Admin, "adm1").await;
    let (app, st) = app(db.clone()).await;
    let token = ts::token(&st, &admin).await;
    app.enable(&token, "a@gmail.com").await;

    // 5 xatodan keyin to'g'ri kod ham o'tmaydi
    let ch = app.login("adm1").await["two_factor"]["challenge"].clone();
    let code = app.code();
    for _ in 0..5 {
        assert_eq!(app.verify(&ch, wrong(&code)).await.0, 400);
    }
    assert_eq!(app.verify(&ch, &code).await.0, 400);

    // muddati o'tgan kod
    let ch = app.login("adm1").await["two_factor"]["challenge"].clone();
    let code = app.code();
    sqlx::query("UPDATE email_codes SET expires_at = now() - interval '1 second'").execute(&db).await.unwrap();
    assert_eq!(app.verify(&ch, &code).await.0, 400);

    // qayta yuborish faqat 60 soniyadan keyin
    let ch = app.login("adm1").await["two_factor"]["challenge"].clone();
    let resend = json!({ "challenge": ch });
    assert_eq!(app.call("POST", "/auth/2fa/resend", "", resend.clone()).await.0, 429);
    sqlx::query("UPDATE email_codes SET sent_at = now() - interval '2 minutes'").execute(&db).await.unwrap();
    assert_eq!(app.call("POST", "/auth/2fa/resend", "", resend).await.0, 200);
    assert_eq!(app.verify(&ch, &app.code()).await.0, 200);

    // parol tiklansa eski kod ishlamaydi
    let ch = app.login("adm1").await["two_factor"]["challenge"].clone();
    sqlx::query("UPDATE persons SET token_version = token_version + 1").execute(&db).await.unwrap();
    assert_eq!(app.verify(&ch, &app.code()).await.0, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn change_disable_and_manager_reset(db: PgPool) {
    let admin = ts::person(&db, Role::Admin, "adm1").await;
    let teacher = ts::person_in(&db, Role::Teacher, "teach1", Some(admin.id)).await;
    let other = ts::person(&db, Role::Admin, "adm2").await;
    let (app, st) = app(db.clone()).await;
    let (a, t, o) = (ts::token(&st, &admin).await, ts::token(&st, &teacher).await, ts::token(&st, &other).await);
    let backup = app.enable(&a, "a@gmail.com").await;
    app.enable(&o, "o@gmail.com").await;

    // o'qituvchi uchun ixtiyoriy: yoqmasa ham ishlaydi
    assert!(app.login("teach1").await["token"].is_string());
    app.enable(&t, "t@gmail.com").await;

    // almashtirish: eski emailga kelgan kodsiz bo'lmaydi
    let body = json!({ "email": "new@gmail.com" });
    assert_eq!(app.call("POST", "/auth/2fa/email", &a, body).await.0, 400);
    assert_eq!(app.call("POST", "/auth/2fa/current", &a, json!({})).await.0, 200);
    assert_eq!(app.sent.lock().unwrap().last().unwrap().0, "a@gmail.com");
    let body = json!({ "email": "new@gmail.com", "current_code": app.code() });
    assert_eq!(app.call("POST", "/auth/2fa/email", &a, body).await.0, 200);
    // xodim o'chira olmaydi
    let off = json!({ "current_code": backup[1] });
    assert_eq!(app.call("POST", "/auth/2fa/disable", &a, off).await.0, 400);

    // begona admin tiklay olmaydi, o'z admini tiklaydi va eski token bekor bo'ladi
    let path = format!("/persons/{}/two-factor", teacher.id);
    assert_eq!(app.call("DELETE", &path, &o, Value::Null).await.0, 404);
    assert_eq!(app.call("DELETE", &path, &t, Value::Null).await.0, 403);
    assert_eq!(app.call("DELETE", &path, &a, Value::Null).await.0, 200);
    assert_eq!(app.call("GET", "/auth/me", &t, Value::Null).await.0, 401);
    assert!(app.login("teach1").await["token"].is_string());
}
