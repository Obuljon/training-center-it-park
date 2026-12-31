//! Guruhning dars rejasi: ketma-ket darslar (nomi + kontekst matni).
//!
//! O'qituvchi o'z guruhi uchun rejani qo'lda yozadi yoki PDF / Word (.docx) / matn fayldan matn ajratib oladi.
//! Fayl **saqlanmaydi**: `extract` faqat matn qaytaradi (bazaga yozmaydi), o'qituvchi uni ko'rib chiqib `put` bilan saqlaydi.
//! Ruxsat: guruhning o'z o'qituvchisi va (tenant ichidagi) owner/admin/menejer.

use axum::{
    Json,
    extract::{Multipart, Path, State},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    domain::doc_text::{self, DocError, MAX_FILE_BYTES},
    error::{AppError, AppResult},
    modules::audit,
    state::AppState,
};

const MAX_ITEMS: usize = 200;
const MAX_CONTENT_CHARS: usize = 50_000;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PlanItem {
    pub id: Uuid,
    pub position: i32,
    pub title: String,
    pub content: String,
    pub source: String,
    pub file_name: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct PlanItemInput {
    pub title: String,
    #[serde(default)]
    pub content: String,
    /// manual | pdf | docx | txt (noma'lum qiymat — manual)
    pub source: Option<String>,
    pub file_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PlanInput {
    pub items: Vec<PlanItemInput>,
}

/// Guruh kursida o'rgatiladigan til
pub(crate) async fn study_language(st: &AppState, group_id: Uuid) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar("SELECT c.study_language FROM groups g JOIN courses c ON c.id = g.course_id WHERE g.id = $1")
        .bind(group_id)
        .fetch_one(&st.db)
        .await?)
}

/// Guruhga kirish huquqi: tenant tekshiruvi + o'qituvchi faqat o'z guruhiga
pub(crate) async fn ensure_access(st: &AppState, user: &AuthUser, group_id: Uuid) -> AppResult<()> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    crate::tenant::ensure_group(st, user, group_id).await?;
    if user.role == Role::Teacher {
        let teacher: Uuid = sqlx::query_scalar("SELECT teacher_id FROM groups WHERE id = $1")
            .bind(group_id)
            .fetch_one(&st.db)
            .await?;
        if teacher != user.id {
            return Err(AppError::Forbidden);
        }
    }
    Ok(())
}

pub async fn get(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Vec<PlanItem>>> {
    ensure_access(&st, &user, id).await?;
    Ok(Json(
        sqlx::query_as(
            "SELECT id, position, title, content, source, file_name, updated_at
             FROM lesson_plan_items WHERE group_id = $1 ORDER BY position",
        )
        .bind(id)
        .fetch_all(&st.db)
        .await?,
    ))
}

fn clean_file_name(n: &str) -> String {
    let base = n.rsplit(['/', '\\']).next().unwrap_or(n);
    base.chars().filter(|c| !c.is_control()).take(200).collect::<String>().trim().to_string()
}

/// Rejani butunlay almashtiradi: massivdagi tartib = dars raqami (1, 2, 3 ...)
pub async fn put(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(r): Json<PlanInput>,
) -> AppResult<Json<Vec<PlanItem>>> {
    ensure_access(&st, &user, id).await?;
    if r.items.len() > MAX_ITEMS {
        return Err(AppError::bad("Rejada 200 tadan ortiq dars bo'lmaydi"));
    }
    let mut rows = Vec::with_capacity(r.items.len());
    for it in &r.items {
        let title = it.title.trim();
        if title.is_empty() || title.chars().count() > 120 || title.chars().any(|c| c.is_control()) {
            return Err(AppError::bad("Dars nomini kiriting (120 belgigacha)"));
        }
        if it.content.chars().count() > MAX_CONTENT_CHARS {
            return Err(AppError::bad("Dars matni juda uzun (50 000 belgigacha)"));
        }
        let source = it.source.as_deref().filter(|s| matches!(*s, "pdf" | "docx" | "txt")).unwrap_or("manual");
        let file_name = it.file_name.as_deref().map(clean_file_name).filter(|n| !n.is_empty() && source != "manual");
        rows.push((title.to_string(), it.content.trim().to_string(), source, file_name));
    }
    let mut tx = st.db.begin().await?;
    let old: Vec<(String, String)> =
        sqlx::query_as("SELECT title, content FROM lesson_plan_items WHERE group_id = $1 ORDER BY position")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    let new: Vec<(String, String)> = rows.iter().map(|(title, content, ..)| (title.clone(), content.clone())).collect();
    crate::modules::lesson_chat::follow_plan(&mut tx, id, &crate::modules::lesson_chat::moved(&old, &new)).await?;
    sqlx::query("DELETE FROM lesson_plan_items WHERE group_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for (i, (title, content, source, file_name)) in rows.iter().enumerate() {
        sqlx::query(
            "INSERT INTO lesson_plan_items (group_id, position, title, content, source, file_name, updated_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(i as i32 + 1)
        .bind(title)
        .bind(content)
        .bind(source)
        .bind(file_name)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    }
    // Matni o'zgargan yoki o'chirilgan darslarning audiosi eskirgan: qatori o'chadi (fayl keyin tozalanadi)
    let sig = crate::modules::voices::for_group(&st, id).await?.signature();
    let hashes: Vec<String> =
        rows.iter().map(|(title, content, ..)| crate::domain::audio::content_hash_with(title, content, sig.as_deref())).collect();
    sqlx::query("DELETE FROM lesson_audio WHERE group_id = $1 AND NOT (text_hash = ANY($2))")
        .bind(id)
        .bind(&hashes)
        .execute(&mut *tx)
        .await?;
    audit::log(&mut *tx, user.id, "replace", "lesson_plan", id, json!({ "lessons": rows.len() })).await;
    tx.commit().await?;
    get(user, State(st), Path(id)).await
}

#[derive(Serialize)]
pub struct ExtractedLesson {
    pub title: String,
    pub content: String,
}

#[derive(Serialize)]
pub struct Extracted {
    pub file_name: String,
    pub source: &'static str,
    /// Hujjatning to'liq matni (bitta darsga biriktirish uchun)
    pub text: String,
    /// "1-dars", "Dars 2" ... sarlavhalar bo'yicha bo'lingan darslar (topilmasa — bitta dars)
    pub lessons: Vec<ExtractedLesson>,
}

/// Faylni (multipart, maydon nomi `file`) o'qib, matnini qaytaradi. Hech narsa saqlanmaydi.
pub async fn extract(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    mut mp: Multipart,
) -> AppResult<Json<Extracted>> {
    ensure_access(&st, &user, id).await?;
    let mut upload: Option<(String, Vec<u8>)> = None;
    while let Some(field) = mp.next_field().await.map_err(|_| AppError::bad("Faylni qabul qilib bo'lmadi"))? {
        if field.name() == Some("file") {
            let name = clean_file_name(field.file_name().unwrap_or("fayl"));
            let bytes = field.bytes().await.map_err(|_| AppError::bad("Fayl juda katta (10 MB gacha)"))?;
            upload = Some((name, bytes.to_vec()));
            break;
        }
    }
    let Some((name, bytes)) = upload.filter(|(_, b)| !b.is_empty()) else {
        return Err(AppError::bad("Fayl tanlanmagan"));
    };
    if bytes.len() > MAX_FILE_BYTES {
        return Err(AppError::bad("Fayl juda katta (10 MB gacha)"));
    }
    // PDF/Word tahlili og'ir va bloklovchi — alohida oqimda, vaqt chegarasi bilan
    let job = tokio::task::spawn_blocking(move || doc_text::extract(&bytes));
    let res = tokio::time::timeout(std::time::Duration::from_secs(30), job)
        .await
        .map_err(|_| AppError::bad("Faylni o'qib bo'lmadi (buzilgan yoki parol bilan himoyalangan)"))?
        .map_err(|_| AppError::bad("Faylni o'qib bo'lmadi (buzilgan yoki parol bilan himoyalangan)"))?;
    let (kind, text) = res.map_err(|e| match e {
        DocError::Unsupported => AppError::bad("Bu format qo'llab-quvvatlanmaydi. PDF, Word (.docx) yoki matn (.txt) yuklang"),
        DocError::Unreadable => AppError::bad("Faylni o'qib bo'lmadi (buzilgan yoki parol bilan himoyalangan)"),
        DocError::Empty => AppError::bad("Faylda matn topilmadi (skaner qilingan PDF bo'lishi mumkin) — matnni qo'lda kiriting"),
    })?;
    let lessons = doc_text::split_lessons(&text, &name)
        .into_iter()
        .map(|l| ExtractedLesson { title: l.title, content: l.content })
        .collect();
    Ok(Json(Extracted { file_name: name, source: kind.as_str(), text, lessons }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{self as ts, person_in};
    use chrono::NaiveDate;

    fn item(title: &str, content: &str) -> PlanItemInput {
        PlanItemInput { title: title.into(), content: content.into(), source: None, file_name: None }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn teacher_manages_only_own_groups_plan(db: sqlx::PgPool) {
        let st = AppState::for_test(db.clone());
        let a1 = ts::person(&db, Role::Admin, "adm1").await;
        let a2 = ts::person(&db, Role::Admin, "adm2").await;
        let t1 = person_in(&db, Role::Teacher, "teach1", Some(a1.id)).await;
        let t1b = person_in(&db, Role::Teacher, "teach1b", Some(a1.id)).await;
        let m1 = person_in(&db, Role::Manager, "men1", Some(a1.id)).await;
        let stu = person_in(&db, Role::Student, "stud1", Some(a1.id)).await;
        let c1 = ts::course_in(&db, a1.id).await;
        let g = ts::group(&db, c1, t1.id, m1.id, "draft", NaiveDate::from_ymd_opt(2027, 1, 11).unwrap(), 10).await;
        let s = || State(st.clone());

        let saved = put(t1.clone(), s(), Path(g), Json(PlanInput {
            items: vec![
                item(" HTML asoslari ", "  Teglar  "),
                PlanItemInput {
                    title: "CSS".into(),
                    content: "Selektorlar".into(),
                    source: Some("pdf".into()),
                    file_name: Some("C:\\fakepath\\reja.pdf".into()),
                },
                PlanItemInput { title: "JS".into(), content: String::new(), source: Some("exe".into()), file_name: Some("x".into()) },
            ],
        })).await.unwrap().0;
        assert_eq!(saved.iter().map(|i| (i.position, i.title.as_str())).collect::<Vec<_>>(),
                   vec![(1, "HTML asoslari"), (2, "CSS"), (3, "JS")]);
        assert_eq!(saved[0].content, "Teglar");
        assert_eq!(saved[1].file_name.as_deref(), Some("reja.pdf"), "yo'l olib tashlanadi");
        assert_eq!((saved[2].source.as_str(), saved[2].file_name.as_deref()), ("manual", None));

        // qayta saqlash — to'liq almashtiradi
        let saved = put(t1.clone(), s(), Path(g), Json(PlanInput { items: vec![item("Yagona", "")] })).await.unwrap().0;
        assert_eq!(saved.len(), 1);

        // tekshiruvlar
        assert!(put(t1.clone(), s(), Path(g), Json(PlanInput { items: vec![item("  ", "x")] })).await.is_err());
        assert!(put(t1.clone(), s(), Path(g), Json(PlanInput { items: vec![item("a", &"x".repeat(50_001))] })).await.is_err());
        assert_eq!(get(t1.clone(), s(), Path(g)).await.unwrap().0.len(), 1, "xato rejani buzmaydi");

        // menejer o'z tenant'ida ko'radi/yozadi; begona o'qituvchi, o'quvchi, boshqa admin — yo'q
        assert_eq!(get(m1.clone(), s(), Path(g)).await.unwrap().0.len(), 1);
        assert!(matches!(get(t1b, s(), Path(g)).await, Err(AppError::Forbidden)));
        assert!(matches!(get(stu, s(), Path(g)).await, Err(AppError::Forbidden)));
        assert!(matches!(get(a2.clone(), s(), Path(g)).await, Err(AppError::NotFound(_))));
        assert!(matches!(put(a2, s(), Path(g), Json(PlanInput { items: vec![] })).await, Err(AppError::NotFound(_))));
    }

    /// Haqiqiy HTTP orqali: multipart yuklash, auth va fayl turi tekshiruvlari
    #[sqlx::test(migrations = "../../migrations")]
    async fn upload_over_http(db: sqlx::PgPool) {
        let st = AppState::for_test(db.clone());
        let a1 = ts::person(&db, Role::Admin, "adm1").await;
        let t1 = person_in(&db, Role::Teacher, "teach1", Some(a1.id)).await;
        let t2 = person_in(&db, Role::Teacher, "teach2", Some(a1.id)).await;
        let m1 = person_in(&db, Role::Manager, "men1", Some(a1.id)).await;
        let c1 = ts::course_in(&db, a1.id).await;
        let g = ts::group(&db, c1, t1.id, m1.id, "draft", NaiveDate::from_ymd_opt(2027, 1, 11).unwrap(), 10).await;
        let (tok1, tok2) = (ts::token(&st, &t1).await, ts::token(&st, &t2).await);

        let app = crate::modules::router().with_state(st.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let url = format!("http://{addr}/api/groups/{g}/plan/extract");
        let post = |tok: String, name: &str, body: Vec<u8>| {
            let (url, name) = (url.clone(), name.to_string());
            async move {
                let mut b = format!("--XB\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
                b.extend(body);
                b.extend(b"\r\n--XB--\r\n");
                reqwest::Client::new()
                    .post(url)
                    .bearer_auth(tok)
                    .header("content-type", "multipart/form-data; boundary=XB")
                    .body(b)
                    .send()
                    .await
                    .unwrap()
            }
        };

        let r = post(tok1.clone(), "../../reja.txt", "1-dars: HTML\nTeglar\n2-dars: CSS\nRanglar".into()).await;
        assert_eq!(r.status(), 200);
        let v: serde_json::Value = r.json().await.unwrap();
        assert_eq!(v["file_name"], "reja.txt", "yo'l olib tashlanadi");
        assert_eq!(v["source"], "txt");
        assert_eq!(v["lessons"].as_array().unwrap().len(), 2);
        assert_eq!(v["lessons"][1]["title"], "CSS");
        // hech narsa saqlanmadi
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM lesson_plan_items").fetch_one(&db).await.unwrap();
        assert_eq!(n, 0);

        // begona o'qituvchi, tokensiz, noma'lum format
        assert_eq!(post(tok2, "a.txt", b"x".to_vec()).await.status(), 403);
        assert_eq!(post(String::new(), "a.txt", b"x".to_vec()).await.status(), 401);
        let r = post(tok1.clone(), "a.doc", vec![0xD0, 0xCF, 0x11, 0xE0, 0, 1]).await;
        assert_eq!(r.status(), 400);
        let v: serde_json::Value = r.json().await.unwrap();
        assert!(v["message"].as_str().unwrap().contains("qo'llab-quvvatlanmaydi"), "{v}");
        assert_eq!(post(tok1, "bos.txt", vec![]).await.status(), 400);
    }
}
