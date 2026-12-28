//! Fayl yuklash va berish. Hozircha faqat suratlar (kurs va o'qituvchi); ular ochiq, nomi tasodifiy.
//! Yuklash havolani qaytaradi, uni kurs/o'qituvchi formasi `image_url` / `photo_url` ga saqlaydi.

use axum::{
    Json,
    extract::{Multipart, Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    auth::{AuthUser, STAFF},
    domain::picture::{self, PictureError},
    error::{AppError, AppResult},
    modules::audit,
    state::AppState,
    storage::Space,
};

pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    Course,
    Teacher,
}

impl Purpose {
    fn name(self) -> &'static str {
        match self {
            Purpose::Course => "course",
            Purpose::Teacher => "teacher",
        }
    }

    /// Uzun tomon (piksel)
    fn max_side(self) -> u32 {
        match self {
            Purpose::Course => 1600,
            Purpose::Teacher => 640,
        }
    }
}

#[derive(Deserialize)]
pub struct UploadQuery {
    pub purpose: Purpose,
}

#[derive(Debug, Serialize)]
pub struct Uploaded {
    pub url: String,
}

fn storage_error(e: anyhow::Error) -> AppError {
    tracing::error!("fayl saqlash xatosi: {e:#}");
    AppError::Conflict("Fayl omboriga ulanib bo'lmadi, birozdan keyin urinib ko'ring".into())
}

/// `POST /files/images?purpose=course|teacher`, multipart maydoni `file`
pub async fn upload_image(
    user: AuthUser,
    State(st): State<AppState>,
    Query(q): Query<UploadQuery>,
    mut mp: Multipart,
) -> AppResult<Json<Uploaded>> {
    user.require(STAFF)?;
    let broken = |_| AppError::bad("Faylni qabul qilib bo'lmadi");
    let mut bytes = None;
    while let Some(field) = mp.next_field().await.map_err(broken)? {
        if field.name() == Some("file") {
            bytes = Some(field.bytes().await.map_err(broken)?);
        }
    }
    let bytes = bytes.filter(|b| !b.is_empty()).ok_or_else(|| AppError::bad("Fayl tanlanmagan"))?;
    Ok(Json(save_image(&st, &user, q.purpose, bytes.to_vec()).await?))
}

async fn save_image(st: &AppState, user: &AuthUser, purpose: Purpose, bytes: Vec<u8>) -> AppResult<Uploaded> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(AppError::bad("Rasm juda katta (5 MB gacha)"));
    }
    let jpeg = tokio::task::spawn_blocking(move || picture::to_jpeg(&bytes, purpose.max_side()))
        .await
        .map_err(|e| storage_error(e.into()))?
        .map_err(|e| match e {
            PictureError::Format => AppError::bad("Faqat JPG, PNG yoki WEBP rasm yuklang"),
            PictureError::Dimensions => AppError::bad("Rasm o'lchami juda katta (8000 pikselgacha)"),
        })?;
    let name = format!("{}.jpg", Uuid::new_v4());
    let key = format!("img/{name}");
    let size = jpeg.len() as i64;
    st.storage.put(Space::Public, &key, jpeg, "image/jpeg").await.map_err(storage_error)?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO files (tenant_id, uploaded_by, purpose, storage_key, size) VALUES ($1,$2,$3,$4,$5) RETURNING id",
    )
    .bind(user.scope())
    .bind(user.id)
    .bind(purpose.name())
    .bind(&key)
    .bind(size)
    .fetch_one(&st.db)
    .await?;
    audit::log(&st.db, user.id, "upload", "file", id, serde_json::json!({ "purpose": purpose.name(), "size": size })).await;
    Ok(Uploaded { url: format!("/api/public/files/{name}") })
}

fn is_image_name(name: &str) -> bool {
    name.strip_suffix(".jpg").is_some_and(|id| id.len() == 36 && Uuid::parse_str(id).is_ok())
}

/// `GET /public/files/{name}` — auth yo'q. Ochiq bucket domeni sozlangan bo'lsa o'sha yerga yo'naltiradi.
pub async fn public_image(State(st): State<AppState>, Path(name): Path<String>) -> AppResult<Response> {
    if !is_image_name(&name) {
        return Err(AppError::NotFound("Rasm"));
    }
    let key = format!("img/{name}");
    if let Some(base) = st.cfg.storage.s3.as_ref().and_then(|c| c.public_url.as_deref()) {
        return Ok(Redirect::temporary(&format!("{base}/{key}")).into_response());
    }
    let bytes = st.storage.get(Space::Public, &key).await.map_err(storage_error)?.ok_or(AppError::NotFound("Rasm"))?;
    let mut res = (StatusCode::OK, bytes).into_response();
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
    // nom har yuklashda yangi — mazmuni o'zgarmaydi
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{auth::Role, test_support as ts};

    /// Haqiqiy HTTP orqali: multipart, auth va huquq
    #[sqlx::test(migrations = "../../migrations")]
    async fn upload_over_http(db: sqlx::PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm1").await;
        let teacher = ts::person_in(&db, Role::Teacher, "teach1", Some(admin.id)).await;
        let (ok, denied) = (ts::token(&st, &admin).await, ts::token(&st, &teacher).await);
        let app = crate::modules::router().with_state(st.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let post = |tok: String| {
            let mut body = b"--XB\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\n\r\n".to_vec();
            body.extend(picture::sample_png(20, 20));
            body.extend(b"\r\n--XB--\r\n");
            reqwest::Client::new()
                .post(format!("{base}/api/files/images?purpose=course"))
                .bearer_auth(tok)
                .header("content-type", "multipart/form-data; boundary=XB")
                .body(body)
                .send()
        };
        assert_eq!(post(String::new()).await.unwrap().status(), 401);
        assert_eq!(post(denied).await.unwrap().status(), 403);
        let r = post(ok).await.unwrap();
        assert_eq!(r.status(), 200);
        let v: serde_json::Value = r.json().await.unwrap();
        let image = reqwest::get(format!("{base}{}", v["url"].as_str().unwrap())).await.unwrap();
        assert_eq!(image.status(), 200);
        assert_eq!(image.headers()["content-type"], "image/jpeg");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn staff_uploads_and_anyone_reads(db: sqlx::PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm1").await;
        let url = save_image(&st, &admin, Purpose::Teacher, picture::sample_png(900, 900)).await.unwrap().url;
        let name = url.strip_prefix("/api/public/files/").unwrap().to_string();

        let res = public_image(State(st.clone()), Path(name.clone())).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers()[header::CONTENT_TYPE], "image/jpeg");
        let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM files WHERE tenant_id = $1").bind(admin.id).fetch_one(&db).await.unwrap();
        assert_eq!(rows, 1);

        for bad in ["../../etc/passwd", "x.jpg", &format!("{}.jpg", Uuid::new_v4())] {
            let r = public_image(State(st.clone()), Path(bad.to_string())).await;
            assert!(matches!(r, Err(AppError::NotFound(_))), "{bad}");
        }
        let r = save_image(&st, &admin, Purpose::Course, b"salom".to_vec()).await;
        assert!(matches!(r, Err(AppError::BadRequest(_))));
        let r = save_image(&st, &admin, Purpose::Course, vec![0; MAX_IMAGE_BYTES + 1]).await;
        assert!(matches!(r, Err(AppError::BadRequest(_))));
    }
}
