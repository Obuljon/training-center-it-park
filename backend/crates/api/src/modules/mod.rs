use axum::{
    Router,
    routing::{delete, get, patch, post, put},
};

use crate::state::AppState;

pub mod agent;
pub mod cases;
pub mod deletion;
pub mod sessions;
pub mod api_keys;
pub mod audit;
pub mod auth;
pub mod dashboard;
pub mod captcha;
pub mod chat;
pub mod courses;
pub mod faq;
pub mod files;
pub mod groups;
pub mod leads;
pub mod lesson_assist;
pub mod lesson_audio;
pub mod lesson_chat;
pub mod lesson_plan;
pub mod lessons;
pub mod llm_keys;
pub mod llm_pool;
pub mod my;
pub mod notifications;
pub mod payments;
pub mod persons;
pub mod public;
pub mod rooms;
pub mod students;
pub mod telegram;
pub mod two_factor;
pub mod visits;
pub mod voices;

pub fn router() -> Router<AppState> {
    let api = Router::new()
        // auth
        .route("/captcha", get(captcha::create))
        .route("/auth/login", post(auth::login))
        .route("/auth/me", get(auth::me))
        .route("/auth/credentials", post(auth::update_credentials))
        .route("/auth/language", post(auth::set_language))
        // emailga kelgan kod (ikki bosqichli kirish)
        .route("/auth/2fa", get(two_factor::status))
        .route("/auth/2fa/login", post(two_factor::verify_login))
        .route("/auth/2fa/resend", post(two_factor::resend))
        .route("/auth/2fa/current", post(two_factor::send_current))
        .route("/auth/2fa/email", post(two_factor::bind))
        .route("/auth/2fa/confirm", post(two_factor::confirm))
        .route("/auth/2fa/disable", post(two_factor::disable))
        .route("/persons/{id}/two-factor", delete(two_factor::reset))
        // xodimlar va umumiy odamlar
        .route("/persons", get(persons::list).post(persons::create))
        .route(
            "/persons/{id}",
            get(persons::get_one).patch(persons::update).delete(persons::remove),
        )
        .route("/persons/{id}/audit", get(persons::audit_history))
        .route("/persons/{id}/reset-password", post(persons::reset_password))
        // admin agent chati (WebSocket): bilet olish → /agent/ws?ticket=
        .route("/agents", get(agent::agents).post(agent::create_agent))
        .route("/agents/{id}", patch(agent::update_agent).delete(agent::remove_agent))
        .route("/agent/ticket", post(agent::ticket))
        .route("/agent/ws", get(agent::ws))
        .route("/agent/conversations", get(agent::conversations))
        .route("/agent/conversations/{id}", get(agent::conversation).delete(agent::remove_conversation))
        .route("/agent/notifications", get(agent::notifications))
        .route("/agent/notifications/read", post(agent::mark_read))
        // davomat nazoratchisi: case'lar (menejer tasdig'i bilan)
        .route("/agent/cases", get(cases::list))
        .route("/agent/cases/run", post(cases::run))
        .route("/agent/cases/{id}", patch(cases::edit))
        .route("/agent/cases/{id}/send", post(cases::send))
        .route("/agent/cases/{id}/reject", post(cases::reject))
        .route("/agent/cases/{id}/close", post(cases::close))
        .route("/agent/cases/{id}/reply", post(cases::reply))
        .route("/agent/cases/{id}/answer", post(cases::answer))
        // o'quvchilar + ota-ona nazorati
        .route("/students", get(students::list).post(students::create))
        .route("/students/{id}", get(students::get_one))
        .route("/students/{id}/parents", put(students::replace_parents))
        .route("/students/{id}/attendance", get(students::attendance_history))
        .route("/students/{id}/billing", get(payments::billing))
        .route("/students/{id}/payments", post(payments::pay))
        .route("/payments/{id}/void", post(payments::void))
        .route("/payments/debtors", get(payments::debtors))
        .route("/payments/remind", post(payments::remind))
        // kurslar
        .route("/courses", get(courses::list).post(courses::create))
        .route(
            "/courses/{id}",
            get(courses::get_one).put(courses::update).delete(courses::remove),
        )
        // xonalar va bayramlar
        .route("/rooms", get(rooms::list).post(rooms::create))
        .route("/rooms/{id}", delete(rooms::remove))
        .route("/holidays", get(rooms::list_holidays).post(rooms::create_holiday))
        .route("/holidays/{date}", delete(rooms::remove_holiday))
        // guruhlar
        .route("/groups", get(groups::list).post(groups::create))
        .route("/groups/{id}", get(groups::get_one).patch(groups::update))
        .route("/groups/{id}/students", get(groups::students).post(groups::enroll))
        .route("/groups/{id}/students/{student_id}", delete(groups::unenroll))
        .route("/groups/{id}/students/{student_id}/fee", put(payments::set_fee))
        .route("/groups/{id}/start", post(groups::start))
        .route("/groups/{id}/lessons", get(groups::lessons))
        // dars rejasi (o'qituvchi: o'z guruhi). Fayl — 10 MB gacha, multipart
        .route("/groups/{id}/plan", get(lesson_plan::get).put(lesson_plan::put))
        .route(
            "/groups/{id}/plan/extract",
            post(lesson_plan::extract).layer(axum::extract::DefaultBodyLimit::max(11 * 1024 * 1024)),
        )
        // dars audiosi: yaratish (staff/o'qituvchi) va tinglash (o'quvchi ham)
        // AI yordamchi: talaffuz uchun til belgilarini qo'yadi
        .route("/groups/{id}/plan/assist", post(lesson_assist::assist))
        .route("/groups/{id}/plan/{position}/chat", get(lesson_chat::history).post(lesson_chat::send))
        .route("/groups/{id}/plan/audio", get(lesson_audio::overview).post(lesson_audio::generate_all))
        .route("/groups/{id}/plan/{position}/audio", post(lesson_audio::generate))
        .route("/lesson-audio/{id}", get(lesson_audio::detail))
        .route("/lesson-audio/{id}/file", get(lesson_audio::file))
        // Telegram yuboruvchi akkaunt (owner/admin): ulash bosqichlari va uzish
        .route("/telegram/account", get(telegram::get))
        .route("/telegram/phone", post(telegram::phone))
        .route("/telegram/code", post(telegram::code))
        .route("/telegram/password", post(telegram::password))
        .route("/telegram/logout", post(telegram::logout))
        // dars audiosi ovozlari (owner/admin): tanlash va tinglab ko'rish
        .route("/tts/voices", get(voices::get).put(voices::put))
        .route("/tts/voices/sample", post(voices::sample))
        // darslar va yo'qlama
        .route("/lessons/today", get(lessons::today))
        .route("/lessons/{id}", patch(lessons::update))
        .route(
            "/lessons/{id}/attendance",
            get(lessons::get_attendance).put(lessons::mark_attendance),
        )
        // lidlar
        .route("/leads", get(leads::list))
        .route("/leads/{id}", patch(leads::update))
        .route("/leads/{id}/convert", post(leads::convert))
        // xabarnomalar
        .route("/notifications", get(notifications::list))
        .route("/notifications/status", get(notifications::status))
        .route("/notifications/{id}/retry", post(notifications::retry))
        // API kalitlar (owner/admin)
        .route("/api-keys", get(api_keys::list).post(api_keys::create))
        .route("/api-keys/{id}", patch(api_keys::update).delete(api_keys::remove))
        .route("/api-keys/{id}/move", post(api_keys::reorder))
        .route("/api-keys/{id}/chat", post(api_keys::chat_test))
        // statistika
        .route("/dashboard", get(dashboard::get))
        // chatbot (panel)
        .route("/chat/overview", get(chat::overview))
        .route("/chat/interests", get(chat::interests))
        .route("/chat/sessions", get(chat::sessions))
        .route("/chat/sessions/{id}", get(chat::session_messages))
        .route("/faq", get(faq::list).post(faq::create))
        .route("/faq/{id}", put(faq::update).delete(faq::remove))
        // surat yuklash (STAFF) va berish (ochiq, tasodifiy nom)
        .route(
            "/files/images",
            post(files::upload_image).layer(axum::extract::DefaultBodyLimit::max(files::MAX_IMAGE_BYTES + 64 * 1024)),
        )
        .route("/public/files/{name}", get(files::public_image))
        // ommaviy (landing) — auth talab qilinmaydi
        // adminni o'chirish (24 soat muhlat)
        .route("/persons/{id}/deletion", delete(deletion::cancel))
        .route("/auth/deletion", get(deletion::status))
        // o'quvchi kabineti
        .route("/my/lessons", get(my::lessons))
        .route("/my/groups/{id}/lessons/{position}/audio", post(lesson_audio::request_by_student))
        // kirgan qurilmalar
        .route("/auth/logout", post(sessions::logout))
        .route("/auth/sessions", get(sessions::mine))
        .route("/auth/sessions/{id}", delete(sessions::revoke_mine))
        .route("/persons/{id}/sessions", get(sessions::of_person))
        .route("/persons/{id}/sessions/{session}", delete(sessions::revoke_of_person))
        .route("/public/courses", get(public::courses))
        .route("/public/courses/{slug}", get(public::course_detail))
        .route("/public/teachers", get(public::teachers))
        .route("/public/leads", post(public::create_lead))
        .route("/public/info", get(public::info))
        .route("/public/stats", get(public::stats))
        .route("/public/groups", get(public::upcoming_groups))
        .route("/public/faq", get(faq::public_list))
        .route("/public/chat", post(chat::chat))
        .route("/public/visit", post(visits::visit));

    Router::new().nest("/api", api).route("/health", get(|| async { "ok" }))
}
