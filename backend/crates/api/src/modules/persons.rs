//! Odamlar (xodimlar, o'qituvchilar, o'quvchilar) — umumiy CRUD.
//! O'quvchini ota-ona ma'lumotlari bilan birga yaratish `students.rs` da.
//!
//! Huquqlar ikki xil:
//! - **qo'shish** — `Role::can_create` (kim qanday rolni yarata oladi);
//! - **boshqarish** (ko'rish, tahrirlash, nofaol qilish, parolni tiklash, o'chirish) — `Role::can_manage`,
//!   pastga tranzitiv. Owner'ni hech kim boshqarmaydi; o'z profilini har kim `/auth/credentials` orqali o'zgartiradi.
//!
//! Admin, menejer, o'qituvchi va o'quvchi uchun qoidalar bir xil — farq faqat kim kimni boshqarishida.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;
use validator::Validate;

use crate::{
    auth::{AuthUser, Role, STAFF, hash_password},
    error::{AppError, AppResult},
    i18n::Lang,
    modules::{
        audit,
        auth::{validate_login, validate_password},
    },
    state::AppState,
};

pub const PERSON_COLS: &str = "id, full_name, phone, username, role, status, birth_date, photo_url, bio, \
     show_on_landing, must_change_password, language, created_by, created_at, last_login_at, deletion_at, \
     (two_factor_email IS NOT NULL) AS two_factor";

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Person {
    pub id: Uuid,
    pub full_name: String,
    pub phone: Option<String>,
    pub username: Option<String>,
    pub role: Role,
    pub status: String,
    pub birth_date: Option<NaiveDate>,
    pub photo_url: Option<String>,
    pub bio: Option<String>,
    pub show_on_landing: bool,
    pub must_change_password: bool,
    /// Panel tili
    pub language: Lang,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
    /// Admin o'chirishga qo'yilgan bo'lsa — qachon arxivlanadi
    pub deletion_at: Option<DateTime<Utc>>,
    /// Email kod himoyasi yoqilgan
    pub two_factor: bool,
}

/// Faol (hali tugamagan) guruh holatlari — menejer ketishidan oldin shular boshqaga o'tkaziladi
const OPEN_GROUP: &str = "status IN ('draft','active')";

const UNIQUE_TAKEN: &str = "Bu login yoki telefon boshqa foydalanuvchida bor";

fn map_unique(e: sqlx::Error) -> AppError {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => AppError::Conflict(UNIQUE_TAKEN.into()),
        _ => e.into(),
    }
}

// ───────────────────────────── ro'yxat ─────────────────────────────

#[derive(Deserialize)]
pub struct ListQuery {
    pub role: Option<Role>,
    /// Ism, telefon yoki login bo'yicha qidiruv
    pub q: Option<String>,
    /// active | inactive
    pub status: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
}

/// Faqat o'zi boshqara oladigan rollar ko'rinadi (admin ro'yxati — faqat owner'ga); faqat o'z tenant'i ichida.
pub async fn list(
    user: AuthUser,
    State(st): State<AppState>,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Page<Person>>> {
    user.require(STAFF)?;
    let roles: Vec<&str> = match q.role {
        // Menejer o'qituvchini boshqarmaydi, lekin guruhga biriktirish uchun ro'yxatni ko'ra oladi (o'z tenant'i ichida)
        Some(r) if user.role.can_manage(r) || (user.role == Role::Manager && r == Role::Teacher) => vec![r.as_str()],
        Some(_) => return Err(AppError::Forbidden),
        None => [Role::Admin, Role::Manager, Role::Teacher, Role::Student]
            .into_iter()
            .filter(|r| user.role.can_manage(*r))
            .map(|r| r.as_str())
            .collect(),
    };
    if let Some(s) = &q.status
        && !["active", "inactive"].contains(&s.as_str())
    {
        return Err(AppError::bad("status: active | inactive"));
    }
    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    // Telefonni raqamlari bo'yicha ham topamiz: "90 123" → "90123"
    let digits = search
        .map(|s| s.chars().filter(char::is_ascii_digit).collect::<String>())
        .filter(|d| d.len() >= 3);
    let limit = q.limit.unwrap_or(25).clamp(1, 200);
    let offset = q.offset.unwrap_or(0).max(0);
    const WHERE: &str = "deleted_at IS NULL AND role = ANY($1) AND ($5::uuid IS NULL OR tenant_id = $5)
           AND ($2::text IS NULL OR status = $2)
           AND ($3::text IS NULL OR full_name ILIKE '%' || $3 || '%' OR username ILIKE '%' || $3 || '%'
                OR ($4::text IS NOT NULL AND phone LIKE '%' || $4 || '%'))";
    let total: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM persons WHERE {WHERE}"))
        .bind(&roles)
        .bind(&q.status)
        .bind(search)
        .bind(&digits)
        .bind(user.scope())
        .fetch_one(&st.db)
        .await?;
    let items: Vec<Person> = sqlx::query_as(&format!(
        "SELECT {PERSON_COLS} FROM persons WHERE {WHERE} ORDER BY created_at DESC LIMIT $6 OFFSET $7"
    ))
    .bind(&roles)
    .bind(&q.status)
    .bind(search)
    .bind(&digits)
    .bind(user.scope())
    .bind(limit)
    .bind(offset)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(Page { items, total }))
}

// ───────────────────────────── qo'shish ─────────────────────────────

#[derive(Deserialize, Validate)]
pub struct CreatePerson {
    #[validate(length(min = 2, message = "Ism kamida 2 harf"))]
    pub full_name: String,
    pub phone: Option<String>,
    pub role: Role,
    /// Login (ixtiyoriy o'qituvchi/o'quvchi uchun, admin va menejer uchun majburiy)
    #[serde(default)]
    pub username: Option<String>,
    /// Vaqtinchalik parol — birinchi kirishda almashtirish majburiy
    #[validate(length(min = 6, message = "Parol kamida 6 belgi"))]
    pub password: Option<String>,
    #[serde(default)]
    pub language: Option<Lang>,
    pub birth_date: Option<NaiveDate>,
    pub photo_url: Option<String>,
    pub bio: Option<String>,
    #[serde(default)]
    pub show_on_landing: bool,
}

impl CreatePerson {
    /// O'quvchi va lid'dan yaratiladigan odam uchun qisqa konstruktor
    pub fn basic(full_name: String, phone: Option<String>, role: Role) -> Self {
        Self {
            full_name,
            phone,
            role,
            username: None,
            password: None,
            language: None,
            birth_date: None,
            photo_url: None,
            bio: None,
            show_on_landing: false,
        }
    }
}

/// Xodim (admin/menejer/o'qituvchi) uchun qo'shimcha talablar: telefon va vaqtinchalik parol majburiy,
/// admin va menejerga login ham majburiy.
fn check_staff_fields(req: &CreatePerson) -> AppResult<()> {
    if !matches!(req.role, Role::Admin | Role::Manager | Role::Teacher) {
        return Ok(());
    }
    if !req
        .phone
        .as_deref()
        .is_some_and(|p| p.chars().filter(char::is_ascii_digit).count() >= 9)
    {
        return Err(AppError::bad("Telefon raqamni +998 XX XXX XX XX ko'rinishida kiriting"));
    }
    let login = req.username.as_deref().map(str::trim).filter(|l| !l.is_empty());
    match login {
        Some(l) => validate_login(&l.to_lowercase())?,
        None if matches!(req.role, Role::Admin | Role::Manager) => return Err(AppError::bad("Login kiriting")),
        None => {}
    }
    let Some(p) = req.password.as_deref().filter(|p| !p.is_empty()) else {
        return Err(AppError::bad("Vaqtinchalik parol kiriting"));
    };
    validate_password(p, login.map(str::to_lowercase).as_deref())
}

/// Rol ierarxiyasini tekshirib odam qo'shadi. `students.rs` va `leads.rs` ham shu funksiyadan foydalanadi.
pub async fn insert_person(tx: &mut sqlx::PgConnection, actor: &AuthUser, req: &CreatePerson) -> AppResult<Person> {
    if !actor.role.can_create(req.role) {
        return Err(AppError::Forbidden);
    }
    let password = req.password.as_deref().filter(|p| !p.is_empty());
    let hash = password.map(hash_password).transpose()?;
    let username = req
        .username
        .as_deref()
        .map(|u| u.trim().to_lowercase())
        .filter(|u| !u.is_empty());
    // Tenant: admin — o'zi (har admin alohida biznes); qolganlar — yaratuvchining tenant'i
    let id = Uuid::new_v4();
    let tenant = if req.role == Role::Admin { Some(id) } else { actor.tenant };
    let p: Person = sqlx::query_as(&format!(
        "INSERT INTO persons (full_name, phone, role, password_hash, birth_date, photo_url, bio, show_on_landing,
                              created_by, username, language, must_change_password, id, tenant_id)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14) RETURNING {PERSON_COLS}"
    ))
    .bind(req.full_name.trim())
    .bind(req.phone.as_deref().map(normalize_phone))
    .bind(req.role.as_str())
    .bind(hash)
    .bind(req.birth_date)
    .bind(&req.photo_url)
    .bind(&req.bio)
    .bind(req.show_on_landing)
    .bind(actor.id)
    .bind(username)
    .bind(req.language.unwrap_or_default())
    // Parolni boshqa odam bergan — birinchi kirishda almashtirish shart
    .bind(password.is_some())
    .bind(id)
    .bind(tenant)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_unique)?;
    audit::log(
        &mut *tx,
        actor.id,
        "create",
        "person",
        p.id,
        json!({ "role": p.role, "name": p.full_name, "phone": p.phone, "login": p.username }),
    )
    .await;
    Ok(p)
}

pub async fn create(
    user: AuthUser,
    State(st): State<AppState>,
    Json(req): Json<CreatePerson>,
) -> AppResult<Json<Person>> {
    // Ruxsat — maydonlarni tekshirishdan oldin (ruxsati yo'q odam validatsiya xabarlarini ko'rmasin)
    if !user.role.can_create(req.role) {
        return Err(AppError::Forbidden);
    }
    req.validate()?;
    check_staff_fields(&req)?;
    let mut tx = st.db.begin().await?;
    let p = insert_person(&mut tx, &user, &req).await?;
    tx.commit().await?;
    Ok(Json(p))
}

// ───────────────────────────── ko'rish ─────────────────────────────

/// Faqat o'z tenant'i ichidagi odam topiladi (boshqa admin odami — "topilmadi", mavjudligi ham sezilmaydi)
async fn load(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<Person> {
    sqlx::query_as(&format!(
        "SELECT {PERSON_COLS} FROM persons WHERE id = $1 AND deleted_at IS NULL
         AND ($2::uuid IS NULL OR tenant_id = $2)"
    ))
    .bind(id)
    .bind(user.scope())
    .fetch_optional(&st.db)
    .await?
    .ok_or(AppError::NotFound("Odam"))
}

/// Boshqarish huquqini tekshirib, maqsadli odamni qaytaradi
async fn load_managed(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<Person> {
    let p = load(st, user, id).await?;
    if p.role == Role::Owner {
        return Err(AppError::bad("Owner'ni o'zgartirib bo'lmaydi"));
    }
    if !user.role.can_manage(p.role) {
        return Err(AppError::Forbidden);
    }
    Ok(p)
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PersonStats {
    /// U qo'shgan (o'chirilmagan) odamlar
    pub created_count: i64,
    /// U qo'shgan menejerlar
    pub managers_created: i64,
    /// U mas'ul bo'lgan tugamagan guruhlar
    pub open_groups: i64,
    pub created_by_name: Option<String>,
}

#[derive(Serialize)]
pub struct PersonDetail {
    #[serde(flatten)]
    pub person: Person,
    pub stats: PersonStats,
}

pub async fn get_one(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<PersonDetail>> {
    let person = load(&st, &user, id).await?;
    // Menejer o'qituvchini boshqarmaydi, lekin guruhga biriktirish uchun uni ko'ra oladi (faqat o'qish)
    let may_view = user.role == Role::Manager && person.role == Role::Teacher;
    if user.id != id && !may_view && !user.role.can_manage(person.role) {
        return Err(AppError::Forbidden);
    }
    let stats: PersonStats = sqlx::query_as(&format!(
        "SELECT
           (SELECT count(*) FROM persons c WHERE c.created_by = $1 AND c.deleted_at IS NULL) AS created_count,
           (SELECT count(*) FROM persons c WHERE c.created_by = $1 AND c.deleted_at IS NULL AND c.role = 'manager')
               AS managers_created,
           (SELECT count(*) FROM groups g WHERE g.manager_id = $1 AND g.{OPEN_GROUP}) AS open_groups,
           (SELECT c.full_name FROM persons c WHERE c.id = $2) AS created_by_name"
    ))
    .bind(id)
    .bind(person.created_by)
    .fetch_one(&st.db)
    .await?;
    Ok(Json(PersonDetail { person, stats }))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct AuditRow {
    pub id: i64,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<String>,
    pub payload: Option<Value>,
    pub actor_id: Option<Uuid>,
    pub actor_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Shu odam haqidagi va u bajargan amallar (oxirgi 100 ta)
pub async fn audit_history(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Vec<AuditRow>>> {
    let person = load(&st, &user, id).await?;
    if user.id != id && !user.role.can_manage(person.role) {
        return Err(AppError::Forbidden);
    }
    let rows = sqlx::query_as(
        "SELECT a.id, a.action, a.entity, a.entity_id, a.payload, a.actor_id, p.full_name AS actor_name, a.created_at
         FROM audit_log a LEFT JOIN persons p ON p.id = a.actor_id
         WHERE (a.entity = 'person' AND a.entity_id = $1) OR a.actor_id = $2
         ORDER BY a.created_at DESC LIMIT 100",
    )
    .bind(id.to_string())
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

// ───────────────────────────── yangilash ─────────────────────────────

#[derive(Deserialize)]
pub struct UpdatePerson {
    pub full_name: Option<String>,
    pub phone: Option<String>,
    pub username: Option<String>,
    pub language: Option<Lang>,
    /// active | inactive
    pub status: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub photo_url: Option<String>,
    pub bio: Option<String>,
    pub show_on_landing: Option<bool>,
    /// Nofaol qilinayotgan menejerning tugamagan guruhlari shu odamga o'tkaziladi
    pub transfer_groups_to: Option<Uuid>,
}

/// Menejer ketishidan oldin: tugamagan guruhlari bo'lsa — `to` ga o'tkazadi, `to` bo'lmasa xato.
async fn transfer_open_groups(
    tx: &mut sqlx::PgConnection,
    actor: &AuthUser,
    from: Uuid,
    to: Option<Uuid>,
) -> AppResult<()> {
    // O'qituvchi ketishidan oldin: dars berayotgan guruhlari bo'lsa — avval guruhlarga boshqa o'qituvchi biriktiriladi
    let teaching: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM groups WHERE teacher_id = $1 AND {OPEN_GROUP}"
    ))
    .bind(from)
    .fetch_one(&mut *tx)
    .await?;
    if teaching > 0 {
        return Err(AppError::Conflict(
            "O'qituvchi tugamagan guruhlarda dars beryapti — avval guruhlariga boshqa o'qituvchi biriktiring".into(),
        ));
    }
    let open: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM groups WHERE manager_id = $1 AND {OPEN_GROUP}"
    ))
    .bind(from)
    .fetch_one(&mut *tx)
    .await?;
    if open == 0 {
        return Ok(());
    }
    let Some(to) = to.filter(|t| *t != from) else {
        return Err(AppError::Conflict(
            "Menejerning faol guruhlari bor — avval ularni boshqa menejerga o'tkazing".into(),
        ));
    };
    let ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM persons WHERE id = $1 AND deleted_at IS NULL AND status = 'active'
                        AND role IN ('owner','admin','manager') AND ($2::uuid IS NULL OR tenant_id = $2))",
    )
    .bind(to)
    .bind(actor.scope())
    .fetch_one(&mut *tx)
    .await?;
    if !ok {
        return Err(AppError::bad("Guruhlarni o'tkazish uchun boshqa faol menejerni tanlang"));
    }
    sqlx::query(&format!(
        "UPDATE groups SET manager_id = $2 WHERE manager_id = $1 AND {OPEN_GROUP}"
    ))
    .bind(from)
    .bind(to)
    .execute(&mut *tx)
    .await?;
    audit::log(
        &mut *tx,
        actor.id,
        "transfer_groups",
        "person",
        from,
        json!({ "to": to, "groups": open }),
    )
    .await;
    Ok(())
}

/// Audit uchun: o'zgargan maydonlar `{maydon: [eski, yangi]}` (parol hech qachon kirmaydi)
pub fn diff(old: &Person, new: &Person) -> Map<String, Value> {
    let mut m = Map::new();
    let mut put = |k: &str, a: Value, b: Value| {
        if a != b {
            m.insert(k.into(), json!([a, b]));
        }
    };
    put("full_name", json!(old.full_name), json!(new.full_name));
    put("phone", json!(old.phone), json!(new.phone));
    put("username", json!(old.username), json!(new.username));
    put("status", json!(old.status), json!(new.status));
    put("language", json!(old.language), json!(new.language));
    put("birth_date", json!(old.birth_date), json!(new.birth_date));
    put("photo_url", json!(old.photo_url), json!(new.photo_url));
    put("bio", json!(old.bio), json!(new.bio));
    put("show_on_landing", json!(old.show_on_landing), json!(new.show_on_landing));
    m
}

pub async fn update(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePerson>,
) -> AppResult<Json<Person>> {
    let old = load_managed(&st, &user, id).await?;
    if let Some(s) = &req.status
        && !["active", "inactive"].contains(&s.as_str())
    {
        return Err(AppError::bad("status: active | inactive"));
    }
    let full_name = req.full_name.as_deref().map(str::trim);
    if full_name.is_some_and(|n| n.chars().count() < 2) {
        return Err(AppError::bad("Ism kamida 2 harf"));
    }
    let phone = match req.phone.as_deref().map(str::trim) {
        Some(p) if p.chars().filter(char::is_ascii_digit).count() < 9 => {
            return Err(AppError::bad("Telefon raqamni +998 XX XXX XX XX ko'rinishida kiriting"));
        }
        p => p.map(normalize_phone),
    };
    let username = req.username.as_deref().map(|u| u.trim().to_lowercase());
    if let Some(u) = username.as_deref() {
        validate_login(u)?;
    }
    let deactivate = old.status == "active" && req.status.as_deref() == Some("inactive");

    let mut tx = st.db.begin().await?;
    if deactivate {
        transfer_open_groups(&mut tx, &user, id, req.transfer_groups_to).await?;
    }
    let new: Person = sqlx::query_as(&format!(
        "UPDATE persons SET
            full_name = COALESCE($2, full_name),
            phone = COALESCE($3, phone),
            username = COALESCE($4, username),
            language = COALESCE($5, language),
            status = COALESCE($6, status),
            birth_date = COALESCE($7, birth_date),
            photo_url = COALESCE($8, photo_url),
            bio = COALESCE($9, bio),
            show_on_landing = COALESCE($10, show_on_landing),
            -- nofaol qilinsa — barcha tokenlari darhol bekor
            token_version = token_version + CASE WHEN $11 THEN 1 ELSE 0 END
         WHERE id = $1 RETURNING {PERSON_COLS}"
    ))
    .bind(id)
    .bind(full_name)
    .bind(phone)
    .bind(username)
    .bind(req.language)
    .bind(&req.status)
    .bind(req.birth_date)
    .bind(req.photo_url)
    .bind(req.bio)
    .bind(req.show_on_landing)
    .bind(deactivate)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_unique)?;
    let changes = diff(&old, &new);
    if !changes.is_empty() {
        audit::log(&mut *tx, user.id, "update", "person", id, json!({ "changes": changes })).await;
    }
    tx.commit().await?;
    Ok(Json(new))
}

/// Ismdan login asosi: "Karimov Aziz O'g'li" → "karimov.aziz" (lotin/kirill, apostroflar tushib qoladi)
fn login_base(full_name: &str) -> String {
    const CYR: &str = "абвгдеёжзийклмнопрстуфхцчшщъыьэюяўқғҳ";
    const LAT: [&str; 37] = [
        "a", "b", "v", "g", "d", "e", "yo", "j", "z", "i", "y", "k", "l", "m", "n", "o", "p", "r", "s", "t", "u", "f",
        "x", "ts", "ch", "sh", "sh", "", "i", "", "e", "yu", "ya", "o", "q", "g", "h",
    ];
    let words: Vec<String> = full_name
        .split_whitespace()
        .map(|w| {
            w.to_lowercase()
                .chars()
                .map(|c| match CYR.chars().position(|x| x == c) {
                    Some(i) => LAT[i].to_string(),
                    None if c.is_ascii_alphanumeric() => c.to_string(),
                    None => String::new(),
                })
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .take(2)
        .collect();
    let base: String = words.join(".").chars().take(40).collect();
    if base.len() < 3 || base.chars().all(|c| c.is_ascii_digit() || c == '.') { "oquvchi".into() } else { base }
}

/// Band bo'lmagan login: asos, keyin asos2, asos3 ...; juda ko'p bo'lsa tasodifiy qo'shimcha
pub async fn generate_login(db: &mut sqlx::PgConnection, full_name: &str) -> AppResult<String> {
    let base = login_base(full_name);
    for n in 1..=50 {
        let login = if n == 1 { base.clone() } else { format!("{base}{n}") };
        let taken: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM persons WHERE lower(username) = $1 AND deleted_at IS NULL)",
        )
        .bind(&login)
        .fetch_one(&mut *db)
        .await?;
        if !taken {
            return Ok(login);
        }
    }
    Ok(format!("{base}.{}", &Uuid::new_v4().simple().to_string()[..6]))
}

// ───────────────────────────── parolni tiklash ─────────────────────────────

/// 10 belgili vaqtinchalik parol: chalkash belgilarsiz (0/O, 1/l/I), kamida bitta harf va raqam
pub fn temporary_password() -> String {
    use argon2::password_hash::rand_core::{OsRng, RngCore};
    const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ";
    const DIGITS: &[u8] = b"23456789";
    let pick = |set: &[u8]| set[(OsRng.next_u32() as usize) % set.len()] as char;
    let mut s: Vec<char> = (0..8)
        .map(|i| if i % 3 == 2 { pick(DIGITS) } else { pick(LETTERS) })
        .collect();
    s.push(pick(DIGITS));
    s.push(pick(LETTERS));
    s.into_iter().collect()
}

pub async fn reset_password(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let target = load_managed(&st, &user, id).await?;
    let password = temporary_password();
    let hash = hash_password(&password)?;
    // Logini yo'q o'quvchiga login ham shu yerda yaratiladi
    let mut login = target.username.clone();
    if login.is_none() && target.role == Role::Student {
        let mut conn = st.db.acquire().await?;
        let new = generate_login(&mut conn, &target.full_name).await?;
        sqlx::query("UPDATE persons SET username = $2 WHERE id = $1").bind(id).bind(&new).execute(&mut *conn).await?;
        login = Some(new);
    }
    sqlx::query(
        "UPDATE persons SET password_hash = $2, must_change_password = TRUE, token_version = token_version + 1
         WHERE id = $1",
    )
    .bind(id)
    .bind(hash)
    .execute(&st.db)
    .await?;
    // Parolning o'zi audit'ga yozilmaydi
    audit::log(&st.db, user.id, "reset_password", "person", id, json!({ "role": target.role })).await;
    Ok(Json(json!({ "temporary_password": password, "login": login })))
}

// ───────────────────────────── o'chirish ─────────────────────────────

#[derive(Deserialize)]
pub struct RemoveQuery {
    pub transfer_groups_to: Option<Uuid>,
}

/// Soft delete — tarix (yo'qlama, kurslar, audit, u qo'shgan odamlar) saqlanib qoladi.
/// O'chirilgan odam kira olmaydi va mavjud tokenlari darhol bekor bo'ladi.
pub async fn remove(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Query(q): Query<RemoveQuery>,
) -> AppResult<Json<Value>> {
    if user.id == id {
        return Err(AppError::bad("O'zingizni o'chira olmaysiz"));
    }
    let target = load(&st, &user, id).await?;
    if target.role == Role::Owner {
        return Err(AppError::bad("Owner'ni o'chirib bo'lmaydi"));
    }
    if !user.role.can_manage(target.role) {
        return Err(AppError::Forbidden);
    }
    // Admin darhol o'chmaydi: 24 soat muhlat, keyin butun markazi arxivlanadi (`modules/deletion.rs`)
    if target.role == Role::Admin {
        let at = crate::modules::deletion::schedule(&st, &user, id).await?;
        return Ok(Json(json!({ "ok": true, "scheduled_at": at })));
    }
    let mut tx = st.db.begin().await?;
    transfer_open_groups(&mut tx, &user, id, q.transfer_groups_to).await?;
    sqlx::query(
        "UPDATE persons SET deleted_at = now(), status = 'inactive', token_version = token_version + 1
         WHERE id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    audit::log(
        &mut *tx,
        user.id,
        "delete",
        "person",
        id,
        json!({ "role": target.role, "name": target.full_name, "phone": target.phone, "login": target.username }),
    )
    .await;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

/// "+998 90 123-45-67" → "+998901234567"
pub fn normalize_phone(p: &str) -> String {
    let digits: String = p.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 9 {
        format!("+998{digits}")
    } else {
        format!("+{digits}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logins_from_names() {
        assert_eq!(login_base("Karimov Aziz O'g'li"), "karimov.aziz");
        assert_eq!(login_base("Ғофурова  Шаҳло"), "gofurova.shahlo");
        assert_eq!(login_base("Li"), "oquvchi");
        for n in ["Karimov Aziz", "Ғофурова Шаҳло", "Li", "123 456"] {
            assert!(crate::modules::auth::validate_login(&login_base(n)).is_ok(), "{n}");
        }
    }

    #[test]
    fn phones() {
        assert_eq!(normalize_phone("+998 90 123-45-67"), "+998901234567");
        assert_eq!(normalize_phone("90 123 45 67"), "+998901234567");
    }

    #[test]
    fn temporary_passwords_are_valid() {
        for _ in 0..200 {
            let p = temporary_password();
            assert_eq!(p.len(), 10);
            assert!(validate_password(&p, None).is_ok(), "{p}");
            assert!(!p.contains(['0', 'O', '1', 'l', 'I']));
        }
    }

    #[test]
    fn staff_fields_required() {
        let mut r = CreatePerson::basic("Ali Valiyev".into(), Some("+998901234567".into()), Role::Admin);
        assert!(check_staff_fields(&r).is_err(), "login va parolsiz admin");
        r.username = Some("ali".into());
        r.password = Some("Vaqtin4lik".into());
        assert!(check_staff_fields(&r).is_ok());
        r.phone = Some("123".into());
        assert!(check_staff_fields(&r).is_err(), "noto'g'ri telefon");
        // O'quvchiga bu talablar qo'llanmaydi
        assert!(check_staff_fields(&CreatePerson::basic("O'quvchi".into(), None, Role::Student)).is_ok());
    }
}

/// Haqiqiy bazada: ruxsatlar, owner himoyasi, tokenlarni bekor qilish, menejer guruhlarini o'tkazish
#[cfg(test)]
mod db_tests {
    use axum::extract::{Json, Path, Query, State};
    use chrono::NaiveDate;
    use sqlx::PgPool;

    use super::*;
    use crate::{error::AppError, test_support as ts};

    fn upd() -> UpdatePerson {
        UpdatePerson {
            full_name: None,
            phone: None,
            username: None,
            language: None,
            status: None,
            birth_date: None,
            photo_url: None,
            bio: None,
            show_on_landing: None,
            transfer_groups_to: None,
        }
    }

    fn is_forbidden<T>(r: AppResult<T>) -> bool {
        matches!(r, Err(AppError::Forbidden))
    }

    /// Boshqa admin'ning odami "topilmadi" (mavjudligi sezilmaydi) yoki ruxsat yo'q
    fn is_hidden<T>(r: AppResult<T>) -> bool {
        matches!(r, Err(AppError::Forbidden) | Err(AppError::NotFound(_)))
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn admin_cannot_manage_admin_but_manages_lower(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let a1 = ts::person(&db, Role::Admin, "admin1").await;
        let a2 = ts::person(&db, Role::Admin, "admin2").await;
        let m = ts::person_in(&db, Role::Manager, "men1", Some(a1.id)).await;
        let t = ts::person_in(&db, Role::Teacher, "teach1", Some(a1.id)).await;

        // admin → admin: hech narsa mumkin emas (yaratish ham — maydonlar noto'g'ri bo'lsa ham avval 403)
        let new_admin = CreatePerson::basic("X".into(), None, Role::Admin);
        assert!(is_forbidden(create(a1.clone(), State(st.clone()), Json(new_admin)).await));
        let r = update(a1.clone(), State(st.clone()), Path(a2.id), Json(upd())).await;
        assert!(is_hidden(r));
        assert!(is_hidden(reset_password(a1.clone(), State(st.clone()), Path(a2.id)).await));
        let q = Query(RemoveQuery { transfer_groups_to: None });
        assert!(is_hidden(remove(a1.clone(), State(st.clone()), Path(a2.id), q).await));
        assert!(is_hidden(get_one(a1.clone(), State(st.clone()), Path(a2.id)).await));
        // admin ro'yxatini faqat owner ko'radi
        let lq = |role| Query(ListQuery { role: Some(role), q: None, status: None, limit: None, offset: None });
        assert!(is_forbidden(list(a1.clone(), State(st.clone()), lq(Role::Admin)).await));

        // admin → menejer va o'qituvchi (tranzitiv): mumkin
        let mut u = upd();
        u.full_name = Some("Yangi Ism".into());
        let p = update(a1.clone(), State(st.clone()), Path(m.id), Json(u)).await.unwrap();
        assert_eq!(p.full_name, "Yangi Ism");
        assert!(reset_password(a1.clone(), State(st.clone()), Path(t.id)).await.is_ok());

        // menejer → admin / menejer / o'qituvchi: yo'q; menejer → o'quvchi: ha
        let m2 = ts::person_in(&db, Role::Manager, "men2", Some(a1.id)).await;
        let s = ts::person_in(&db, Role::Student, "stud1", Some(a1.id)).await;
        assert!(is_forbidden(update(m.clone(), State(st.clone()), Path(a1.id), Json(upd())).await));
        assert!(is_forbidden(update(m.clone(), State(st.clone()), Path(m2.id), Json(upd())).await));
        assert!(is_forbidden(update(m.clone(), State(st.clone()), Path(t.id), Json(upd())).await));
        assert!(update(m.clone(), State(st.clone()), Path(s.id), Json(upd())).await.is_ok());
        // menejer o'qituvchilar ro'yxatini ko'ra oladi (guruhga biriktirish uchun), lekin boshqa rollarni emas
        let lq = |role| Query(ListQuery { role: Some(role), q: None, status: None, limit: None, offset: None });
        let Json(ts_) = list(m.clone(), State(st.clone()), lq(Role::Teacher)).await.unwrap();
        assert_eq!(ts_.items.len(), 1);
        assert!(is_forbidden(list(m.clone(), State(st.clone()), lq(Role::Manager)).await));
        // o'qituvchi hech kimni boshqarmaydi
        assert!(is_forbidden(update(t.clone(), State(st.clone()), Path(s.id), Json(upd())).await));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn admin_only_sees_and_manages_own_people(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let owner = ts::person(&db, Role::Owner, "boss").await;
        let a1 = ts::person(&db, Role::Admin, "admin1").await;
        let a2 = ts::person(&db, Role::Admin, "admin2").await;
        let m1 = ts::person_in(&db, Role::Manager, "men1", Some(a1.id)).await;
        let m2 = ts::person_in(&db, Role::Manager, "men2", Some(a2.id)).await;
        let t2 = ts::person_in(&db, Role::Teacher, "teach2", Some(a2.id)).await;
        let lq = |role| Query(ListQuery { role: Some(role), q: None, status: None, limit: None, offset: None });

        // a1 faqat o'z menejerini ko'radi
        let Json(page) = list(a1.clone(), State(st.clone()), lq(Role::Manager)).await.unwrap();
        assert_eq!(page.items.iter().map(|p| p.id).collect::<Vec<_>>(), vec![m1.id]);
        // boshqa admin'ning menejeri/o'qituvchisini ko'rolmaydi, boshqara olmaydi
        assert!(is_hidden(get_one(a1.clone(), State(st.clone()), Path(m2.id)).await));
        assert!(is_hidden(update(a1.clone(), State(st.clone()), Path(m2.id), Json(upd())).await));
        assert!(is_hidden(reset_password(a1.clone(), State(st.clone()), Path(t2.id)).await));
        let q = Query(RemoveQuery { transfer_groups_to: None });
        assert!(is_hidden(remove(a1.clone(), State(st.clone()), Path(t2.id), q).await));
        // owner hammasini ko'radi
        let Json(all) = list(owner.clone(), State(st.clone()), lq(Role::Manager)).await.unwrap();
        assert_eq!(all.total, 2);

        // admin yaratgan menejer va o'qituvchi — admin tenant'ida; menejer yaratgan o'quvchi ham
        let mut mp = CreatePerson::basic("Yangi Menejer".into(), Some("+998901230001".into()), Role::Manager);
        mp.username = Some("yangi.menejer".into());
        mp.password = Some("Kuchli2026x".into());
        let Json(newm) = create(a1.clone(), State(st.clone()), Json(mp)).await.unwrap();
        let tenant: Option<Uuid> = sqlx::query_scalar("SELECT tenant_id FROM persons WHERE id = $1")
            .bind(newm.id)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(tenant, Some(a1.id));
        // owner'ning yaratgan admin'i o'z tenant'i
        let mut ap = CreatePerson::basic("Yangi Admin".into(), Some("+998901230002".into()), Role::Admin);
        ap.username = Some("yangi.admin".into());
        ap.password = Some("Kuchli2026x".into());
        let Json(newa) = create(owner.clone(), State(st.clone()), Json(ap)).await.unwrap();
        let tenant: Option<Uuid> = sqlx::query_scalar("SELECT tenant_id FROM persons WHERE id = $1")
            .bind(newa.id)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(tenant, Some(newa.id));
        // owner menejer/o'qituvchi yarata olmaydi (ular faqat admin tomonidan)
        let r = create(owner.clone(), State(st.clone()), Json(CreatePerson::basic("M".into(), None, Role::Manager))).await;
        assert!(is_forbidden(r));
        // menejer o'qituvchi yarata olmaydi
        let r = create(m1.clone(), State(st.clone()), Json(CreatePerson::basic("T".into(), None, Role::Teacher))).await;
        assert!(is_forbidden(r));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn owner_is_untouchable_and_nobody_deletes_self(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let owner = ts::person(&db, Role::Owner, "boss").await;
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let q = || Query(RemoveQuery { transfer_groups_to: None });

        // Admin owner'ni umuman ko'rmaydi (tenant'i boshqa) — o'zgartira ham, o'chira ham olmaydi
        let r = update(admin.clone(), State(st.clone()), Path(owner.id), Json(upd())).await;
        assert!(r.is_err(), "admin owner'ni o'zgartira olmaydi");
        let r = remove(admin.clone(), State(st.clone()), Path(owner.id), q()).await;
        assert!(r.is_err());
        assert!(reset_password(admin.clone(), State(st.clone()), Path(owner.id)).await.is_err());
        // owner ham o'zini (shu endpoint orqali) o'zgartira/o'chira olmaydi
        assert!(update(owner.clone(), State(st.clone()), Path(owner.id), Json(upd())).await.is_err());
        let r = remove(owner.clone(), State(st.clone()), Path(owner.id), q()).await;
        assert!(matches!(r, Err(AppError::BadRequest(_))));
        let r = remove(admin.clone(), State(st.clone()), Path(admin.id), q()).await;
        assert!(matches!(r, Err(AppError::BadRequest(_))), "o'zini o'chira olmaydi");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn deleted_or_inactive_admin_cannot_log_in_and_token_is_revoked(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let owner = ts::person(&db, Role::Owner, "boss").await;
        let admin = ts::person(&db, Role::Admin, "adm").await;
        assert!(ts::try_login(&st, "adm", ts::PASSWORD).await.is_ok());
        let tok = ts::token(&st, &admin).await;
        assert!(ts::authenticate(&st, &tok).await.is_ok());

        // Nofaol → eski token ishlamaydi, kira olmaydi
        let mut u = upd();
        u.status = Some("inactive".into());
        let _ = update(owner.clone(), State(st.clone()), Path(admin.id), Json(u)).await.unwrap();
        assert!(matches!(ts::authenticate(&st, &tok).await, Err(AppError::Unauthorized)));
        assert!(ts::try_login(&st, "adm", ts::PASSWORD).await.is_err());

        // Qayta faollashtirildi → yangi login ishlaydi, lekin eski token baribir bekor
        let mut u = upd();
        u.status = Some("active".into());
        let _ = update(owner.clone(), State(st.clone()), Path(admin.id), Json(u)).await.unwrap();
        assert!(ts::try_login(&st, "adm", ts::PASSWORD).await.is_ok());
        assert!(ts::authenticate(&st, &tok).await.is_err());

        // O'chirildi → kira olmaydi, yangi token ham ishlamaydi
        let tok2 = ts::token(&st, &admin).await;
        let q = Query(RemoveQuery { transfer_groups_to: None });
        let _ = remove(owner.clone(), State(st.clone()), Path(admin.id), q).await.unwrap();
        assert!(ts::authenticate(&st, &tok2).await.is_ok(), "24 soat ichida admin ishlay oladi");
        sqlx::query("UPDATE persons SET deletion_at = now() - interval '1 second' WHERE id = $1").bind(admin.id).execute(&db).await.unwrap();
        assert_eq!(crate::modules::deletion::run_due(&st).await.unwrap(), 1);
        assert!(ts::authenticate(&st, &tok2).await.is_err());
        assert!(ts::try_login(&st, "adm", ts::PASSWORD).await.is_err());

        // O'chirilganning logini va telefoni qayta ishlatilishi mumkin (partial unique index)
        let again = ts::person(&db, Role::Admin, "adm").await;
        assert_ne!(again.id, admin.id);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn reset_password_revokes_tokens_and_forces_change(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let owner = ts::person(&db, Role::Owner, "boss").await;
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let tok = ts::token(&st, &admin).await;
        let Json(v) = reset_password(owner.clone(), State(st.clone()), Path(admin.id)).await.unwrap();
        let temp = v["temporary_password"].as_str().unwrap().to_string();
        assert!(ts::authenticate(&st, &tok).await.is_err(), "eski token bekor");
        assert!(ts::try_login(&st, "adm", ts::PASSWORD).await.is_err(), "eski parol ishlamaydi");
        let Json(v) = ts::try_login(&st, "adm", &temp).await.unwrap();
        assert_eq!(v["user"]["must_change_password"], true);
        // Audit'da parolning o'zi yo'q
        let leaked: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM audit_log WHERE payload::text LIKE '%' || $1 || '%')")
            .bind(&temp)
            .fetch_one(&db)
            .await
            .unwrap();
        assert!(!leaked);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn teacher_with_open_groups_cannot_leave_until_replaced(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let m = ts::person_in(&db, Role::Manager, "men_a", Some(admin.id)).await;
        let t1 = ts::person_in(&db, Role::Teacher, "teach_a", Some(admin.id)).await;
        let t2 = ts::person_in(&db, Role::Teacher, "teach_b", Some(admin.id)).await;
        let d = NaiveDate::from_ymd_opt(2027, 1, 11).unwrap();
        let g = ts::group(&db, ts::course_in(&db, admin.id).await, t1.id, m.id, "draft", d, 10).await;
        let done = ts::group(&db, ts::course_in(&db, admin.id).await, t1.id, m.id, "finished", d, 10).await;

        let mut u = upd();
        u.status = Some("inactive".into());
        assert!(matches!(update(admin.clone(), State(st.clone()), Path(t1.id), Json(u)).await, Err(AppError::Conflict(_))));
        let q = || Query(RemoveQuery { transfer_groups_to: None });
        assert!(matches!(remove(admin.clone(), State(st.clone()), Path(t1.id), q()).await, Err(AppError::Conflict(_))));

        // Guruhga boshqa o'qituvchi biriktirilgach (tugagan guruh to'siq emas) — o'chiriladi
        sqlx::query("UPDATE groups SET teacher_id = $2 WHERE id = $1").bind(g).bind(t2.id).execute(&db).await.unwrap();
        let _ = remove(admin.clone(), State(st.clone()), Path(t1.id), q()).await.unwrap();
        let kept: Uuid = sqlx::query_scalar("SELECT teacher_id FROM groups WHERE id = $1").bind(done).fetch_one(&db).await.unwrap();
        assert_eq!(kept, t1.id);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn manager_with_open_groups_must_transfer_first(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let m1 = ts::person_in(&db, Role::Manager, "men_a", Some(admin.id)).await;
        let m2 = ts::person_in(&db, Role::Manager, "men_b", Some(admin.id)).await;
        let t = ts::person_in(&db, Role::Teacher, "teach_a", Some(admin.id)).await;
        let c = ts::course(&db).await;
        let d = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let g_open = ts::group(&db, c, t.id, m1.id, "active", d, 10).await;
        let g_done = ts::group(&db, c, t.id, m1.id, "finished", d, 10).await;

        // O'tkazmasdan — na nofaol, na o'chirish
        let mut u = upd();
        u.status = Some("inactive".into());
        let r = update(admin.clone(), State(st.clone()), Path(m1.id), Json(u)).await;
        assert!(matches!(r, Err(AppError::Conflict(_))));
        let q = Query(RemoveQuery { transfer_groups_to: None });
        assert!(matches!(remove(admin.clone(), State(st.clone()), Path(m1.id), q).await, Err(AppError::Conflict(_))));
        // O'ziga yoki o'qituvchiga o'tkazib bo'lmaydi
        let q = Query(RemoveQuery { transfer_groups_to: Some(t.id) });
        assert!(remove(admin.clone(), State(st.clone()), Path(m1.id), q).await.is_err());

        // m2 ga o'tkazib o'chirish
        let q = Query(RemoveQuery { transfer_groups_to: Some(m2.id) });
        let _ = remove(admin.clone(), State(st.clone()), Path(m1.id), q).await.unwrap();
        let mgr = |g| {
            let db = db.clone();
            async move {
                sqlx::query_scalar::<_, Uuid>("SELECT manager_id FROM groups WHERE id = $1")
                    .bind(g)
                    .fetch_one(&db)
                    .await
                    .unwrap()
            }
        };
        assert_eq!(mgr(g_open).await, m2.id, "faol guruh o'tkazildi");
        assert_eq!(mgr(g_done).await, m1.id, "tugagan guruh tarix sifatida qoladi");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn audit_keeps_old_and_new_values(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let owner = ts::person(&db, Role::Owner, "boss").await;
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let mut u = upd();
        u.full_name = Some("Ali Valiyev".into());
        let _ = update(owner.clone(), State(st.clone()), Path(admin.id), Json(u)).await.unwrap();
        let Json(rows) = audit_history(owner.clone(), State(st.clone()), Path(admin.id)).await.unwrap();
        let ch = &rows[0].payload.as_ref().unwrap()["changes"]["full_name"];
        assert_eq!(ch, &serde_json::json!(["Test adm", "Ali Valiyev"]));
        assert_eq!(rows[0].actor_id, Some(owner.id));
    }
}
