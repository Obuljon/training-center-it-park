use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::NaiveDate;
use uuid::Uuid;

use super::*;
use crate::{auth::AuthUser, error::AppError, state::AppState};
use crate::{auth::Role, test_support as ts};
use sqlx::PgPool;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn analysis_is_validated_against_whitelists() {
    let today = d(2026, 12, 27);
    let a = parse_analysis(
        "Mana natija: {\"reason\":\"Bola kasal\",\"reason_kind\":\"illness\",\"return_date\":\"2026-12-30\",\"severity\":\"low\",\"reply\":\"Tezroq tuzaling\"} tamom",
        today,
    )
    .unwrap();
    assert_eq!(a.reason_kind, "illness");
    assert_eq!(a.severity, "low");
    assert_eq!(a.return_date, Some(d(2026, 12, 30)));
    assert_eq!(a.reply.as_deref(), Some("Tezroq tuzaling"));

    // Noma'lum qiymatlar, o'tgan/uzoq sana — xavfsiz qiymatga tushadi
    let b = parse_analysis("{\"reason_kind\":\"hack\",\"severity\":\"critical\",\"return_date\":\"2030-01-01\"}", today).unwrap();
    assert_eq!((b.reason_kind, b.severity, b.return_date), ("unknown", "medium", None));
    let c = parse_analysis("{\"return_date\":\"2020-01-01\"}", today).unwrap();
    assert_eq!(c.return_date, None);
    assert!(parse_analysis("JSON yo'q", today).is_none());
}

struct World {
    st: AppState,
    admin: AuthUser,
    manager: AuthUser,
    student: Uuid,
    group: Uuid,
}

/// `statuses` — o'quvchining oxirgi darslari (eskidan yangiga) davomati
async fn world(db: &PgPool, tag: &str, statuses: &[&str]) -> World {
    let st = AppState::for_test(db.clone());
    let admin = ts::person(db, Role::Admin, &format!("adm-{tag}")).await;
    let manager = ts::person_in(db, Role::Manager, &format!("men-{tag}"), Some(admin.id)).await;
    let teacher = ts::person_in(db, Role::Teacher, &format!("tch-{tag}"), Some(admin.id)).await;
    let student = ts::person_in(db, Role::Student, &format!("stu-{tag}"), Some(admin.id)).await;
    sqlx::query("INSERT INTO parent_contacts (student_id, full_name, phone, language) VALUES ($1, 'Karim aka', '+998901234567', 'uz')")
        .bind(student.id)
        .execute(db)
        .await
        .unwrap();
    let course = ts::course_in(db, admin.id).await;
    let today = st.today();
    let group = ts::group(db, course, teacher.id, manager.id, "active", today - chrono::Duration::days(30), 10).await;
    sqlx::query("INSERT INTO enrollments (group_id, student_id) VALUES ($1, $2)").bind(group).bind(student.id).execute(db).await.unwrap();
    for (i, status) in statuses.iter().enumerate() {
        let date = today - chrono::Duration::days((statuses.len() - i) as i64 + 1);
        let lesson: Uuid = sqlx::query_scalar(
            "INSERT INTO lessons (group_id, lesson_no, date, start_time, end_time, teacher_id, status)
             VALUES ($1, $2, $3, '10:00', '12:00', $4, 'completed') RETURNING id",
        )
        .bind(group)
        .bind(i as i32 + 1)
        .bind(date)
        .bind(teacher.id)
        .fetch_one(db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO attendance (lesson_id, student_id, status, marked_by) VALUES ($1,$2,$3,$4)")
            .bind(lesson)
            .bind(student.id)
            .bind(*status)
            .bind(teacher.id)
            .execute(db)
            .await
            .unwrap();
    }
    World { st, admin, manager, student: student.id, group }
}

#[sqlx::test(migrations = "../../migrations")]
async fn scan_opens_case_only_for_unexcused_streak(db: PgPool) {
    // present, absent, absent → ketma-ket 2
    let w = world(&db, "w", &["present", "absent", "absent"]).await;
    assert_eq!(scan(&w.st, None).await.unwrap(), 1);
    assert_eq!(scan(&w.st, None).await.unwrap(), 0, "takror ochilmaydi");
    let rows = list(w.manager.clone(), State(w.st.clone()), Query(ListQuery { status: None })).await.unwrap().0;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, "pending_approval");
    assert_eq!(rows[0].absent_count, 2);
    assert!(rows[0].draft_text.contains("Karim aka"), "shablon ota-ona ismi bilan");
    assert!(!rows[0].ai_written, "LLM kaliti yo'q — shablon");
    let _ = w.group;
}

#[sqlx::test(migrations = "../../migrations")]
async fn no_case_for_single_or_excused_or_broken_streak(db: PgPool) {
    for (i, seq) in [&["present", "absent"][..], &["absent", "excused", "absent"], &["absent", "absent", "present"]].iter().enumerate() {
        let w = world(&db, &format!("streak-variant-{i}-{}", seq.join("_")), seq).await;
        assert_eq!(scan(&w.st, None).await.unwrap(), 0, "{i}: {seq:?}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn full_flow_approval_reply_answer(db: PgPool) {
    let w = world(&db, "w", &["absent", "absent", "absent"]).await;
    scan(&w.st, None).await.unwrap();
    let id = list(w.manager.clone(), State(w.st.clone()), Query(ListQuery { status: None })).await.unwrap().0[0].id;

    // Tasdiqlanmaguncha ota-onaga hech narsa ketmaydi
    let jobs = || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM notification_jobs WHERE kind = 'agent_case'").fetch_one(&db);
    assert_eq!(jobs().await.unwrap(), 0);
    // Javob hali yuborilmagan case'ga ota-ona javobi qabul qilinmaydi
    assert!(reply(w.manager.clone(), State(w.st.clone()), Path(id), Json(TextReq { text: "kasal".into() })).await.is_err());

    // Tahrirlash va yuborish
    let _ = edit(w.manager.clone(), State(w.st.clone()), Path(id), Json(TextReq { text: "Tahrirlangan matn".into() })).await.unwrap();
    let _ = send(w.manager.clone(), State(w.st.clone()), Path(id), Json(SendReq { text: None })).await.unwrap();
    assert_eq!(jobs().await.unwrap(), 1);
    let text: String = sqlx::query_scalar("SELECT text FROM notification_jobs WHERE kind = 'agent_case'").fetch_one(&db).await.unwrap();
    assert_eq!(text, "Tahrirlangan matn");
    // Ikkinchi bosish xabarni takrorlamaydi
    assert!(send(w.manager.clone(), State(w.st.clone()), Path(id), Json(SendReq { text: None })).await.is_err());
    assert_eq!(jobs().await.unwrap(), 1);

    // Ota-ona javobi → tahlil (LLM yo'q: standart) → javobni ko'rib chiqish
    let _ = reply(w.manager.clone(), State(w.st.clone()), Path(id), Json(TextReq { text: "Kasal bo'lib qoldi, dushanba qaytadi".into() })).await.unwrap();
    let row = list(w.manager.clone(), State(w.st.clone()), Query(ListQuery { status: Some("reply_review".into()) })).await.unwrap().0;
    assert_eq!(row.len(), 1);
    assert_eq!(row[0].severity.as_deref(), Some("medium"));
    assert!(row[0].suggested_reply.as_deref().unwrap_or("").contains("Karim aka"));

    // Menejer javobni tasdiqlaydi → yuboriladi va case yopiladi
    let _ = answer(w.manager.clone(), State(w.st.clone()), Path(id), Json(TextReq { text: "Tuzalib keling".into() })).await.unwrap();
    assert_eq!(jobs().await.unwrap(), 2);
    let status: String = sqlx::query_scalar("SELECT status FROM agent_cases WHERE id = $1").bind(id).fetch_one(&db).await.unwrap();
    assert_eq!(status, "closed");
    // Yopilgach bir hafta ichida qayta ochilmaydi
    assert_eq!(scan(&w.st, None).await.unwrap(), 0);
    let _ = (w.student, w.admin);
}

/// Notifier yozgan javob (bir daqiqa jimlikdan keyin) o'zi tahlil qilinadi
#[sqlx::test(migrations = "../../migrations")]
async fn telegram_reply_is_analysed_after_quiet_period(db: PgPool) {
    let w = world(&db, "tg", &["absent", "absent"]).await;
    scan(&w.st, None).await.unwrap();
    let id = list(w.admin.clone(), State(w.st.clone()), Query(ListQuery { status: None })).await.unwrap().0[0].id;
    let _ = send(w.manager.clone(), State(w.st.clone()), Path(id), Json(SendReq { text: None })).await.unwrap();
    sqlx::query("UPDATE agent_cases SET parent_reply = 'Kasal edi', replied_at = now() WHERE id = $1").bind(id).execute(&db).await.unwrap();
    let status = || sqlx::query_scalar::<_, String>("SELECT status FROM agent_cases").fetch_one(&db);

    analyse_pending(&w.st).await.unwrap();
    assert_eq!(status().await.unwrap(), "awaiting_reply", "ota-ona hali yozayotgan bo'lishi mumkin");

    sqlx::query("UPDATE agent_cases SET replied_at = now() - interval '2 minutes'").execute(&db).await.unwrap();
    analyse_pending(&w.st).await.unwrap();
    assert_eq!(status().await.unwrap(), "reply_review");
    let row = list(w.admin.clone(), State(w.st.clone()), Query(ListQuery { status: None })).await.unwrap().0;
    assert_eq!(row[0].delivery.as_deref(), Some("pending"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn reject_and_tenant_isolation(db: PgPool) {
    let w = world(&db, "w", &["absent", "absent"]).await;
    scan(&w.st, None).await.unwrap();
    let id = list(w.admin.clone(), State(w.st.clone()), Query(ListQuery { status: None })).await.unwrap().0[0].id;

    // Boshqa admin ko'rmaydi va tegolmaydi
    let other = ts::person(&db, Role::Admin, "adm-other").await;
    assert!(list(other.clone(), State(w.st.clone()), Query(ListQuery { status: None })).await.unwrap().0.is_empty());
    assert!(matches!(
        send(other, State(w.st.clone()), Path(id), Json(SendReq { text: None })).await,
        Err(AppError::NotFound(_))
    ));

    // O'qituvchi/o'quvchi ruxsatsiz
    let teacher = ts::person_in(&db, Role::Teacher, "t-x", Some(w.admin.id)).await;
    assert!(matches!(list(teacher, State(w.st.clone()), Query(ListQuery { status: None })).await, Err(AppError::Forbidden)));

    let _ = reject(w.manager.clone(), State(w.st.clone()), Path(id), Json(CloseReq { note: Some("Bilaman, kasal".into()) })).await.unwrap();
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM notification_jobs").fetch_one(&db).await.unwrap(), 0);
    assert!(send(w.manager.clone(), State(w.st.clone()), Path(id), Json(SendReq { text: None })).await.is_err());
}

/// Navbatga qo'yish xato bersa, ish holati ham o'zgarmaydi: aks holda xabar ketmay "yuborildi" bo'lib qoladi
#[sqlx::test(migrations = "../../migrations")]
async fn failed_queue_keeps_the_case_status(db: PgPool) {
    let w = world(&db, "w", &["absent", "absent"]).await;
    scan(&w.st, None).await.unwrap();
    let id = list(w.manager.clone(), State(w.st.clone()), Query(ListQuery { status: None })).await.unwrap().0[0].id;
    let break_queue = "CREATE FUNCTION fail_job() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'navbat ishlamayapti'; END $$;
                       CREATE TRIGGER fail_job BEFORE INSERT ON notification_jobs FOR EACH ROW EXECUTE FUNCTION fail_job();";
    let repair_queue = "DROP TRIGGER fail_job ON notification_jobs; DROP FUNCTION fail_job();";
    let status = || sqlx::query_scalar::<_, String>("SELECT status FROM agent_cases").fetch_one(&db);
    let send_it = || send(w.manager.clone(), State(w.st.clone()), Path(id), Json(SendReq { text: None }));

    sqlx::raw_sql(break_queue).execute(&db).await.unwrap();
    assert!(send_it().await.is_err());
    assert_eq!(status().await.unwrap(), "pending_approval", "qayta yuborish mumkin bo'lishi kerak");
    sqlx::raw_sql(repair_queue).execute(&db).await.unwrap();
    let _ = send_it().await.unwrap();

    let _ = reply(w.manager.clone(), State(w.st.clone()), Path(id), Json(TextReq { text: "Kasal".into() })).await.unwrap();
    sqlx::raw_sql(break_queue).execute(&db).await.unwrap();
    assert!(answer(w.manager.clone(), State(w.st.clone()), Path(id), Json(TextReq { text: "Tuzaling".into() })).await.is_err());
    assert_eq!(status().await.unwrap(), "reply_review");
}
