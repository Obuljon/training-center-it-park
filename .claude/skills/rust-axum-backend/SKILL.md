---
name: rust-axum-backend
description: backend/ (Rust, Axum 0.8, sqlx 0.8, PostgreSQL) uchun kod yozish qoidalari — yangi endpoint, modul, migratsiya, ruxsat tekshiruvi va testlar. backend/crates/api yoki migrations ichidagi har qanday ishda ishlating.
---

# Rust / Axum backend konventsiyalari

## Tuzilma

```
backend/
  migrations/                 # sqlx migratsiyalar (YYYYMMDDHHMMSS_nom.sql), API start'da avtomatik
  crates/api/src/
    main.rs                   # config, pool, migrate, owner bootstrap, router, serve
    config.rs  state.rs  error.rs  jobs.rs
    auth/mod.rs               # Role, AuthUser extractor, JWT, argon2
    domain/                   # sof biznes mantiq (DB'siz) + unit testlar
    modules/<nom>.rs          # handler + DTO + SQL bir faylda
    modules/mod.rs            # BARCHA marshrutlar shu yerda
  crates/notifier/            # Telegram (TDLib) + TTS worker
```

## Yangi endpoint qo'shish

1. `modules/<nom>.rs` da handler: birinchi argument `user: AuthUser`, keyin `State(st): State<AppState>`, `Path`, `Query`, oxirida `Json`.
2. Birinchi qator — ruxsat: `user.require(STAFF)?;` yoki `user.require(&[Role::Owner, ...])?;`.
   O'qituvchi uchun "faqat o'ziniki" tekshiruvini qo'lda yozing (`g.teacher_id != user.id` → `Forbidden`).
3. Natija: `AppResult<Json<T>>`. Xatolar: `AppError::{NotFound("Nima"), bad("..."), Conflict(..), Forbidden}` — xabarlar **o'zbekcha**.
4. `modules/mod.rs` dagi `router()` ga marshrut qo'shing (Axum 0.8 sintaksisi: `/{id}`).
5. Frontend tipini `admin/src/lib/api.ts` ga qo'shing.

## SQL

- `sqlx::query_as::<_, T>(...)` (runtime) — `query!` makroslari ishlatilmaydi (build uchun DB kerak bo'lmasin).
- Struct'lar: `#[derive(Serialize, sqlx::FromRow)]`. COUNT → `i64`, INT → `i32`, BIGINT → `i64`, `SMALLINT[]` → `Vec<i16>`.
- Bir nechta yozuv = **transaction** (`st.db.begin()`), yordamchi funksiyalar `&mut sqlx::PgConnection` oladi.
- Ixtiyoriy filtrlar: `($1::text IS NULL OR col = $1)`.
- Muhim o'zgarishlar: `audit::log(&mut *tx, user.id, "action", "entity", id, json!({...})).await`.
- Sxema o'zgarishi — **faqat yangi migratsiya fayli**, eskisini tahrirlamang.

## Vaqt

- Dars sanasi `DATE`, vaqti `TIME` — markaz mahalliy vaqtida. Bugungi sana: `st.today()` (hech qachon `Utc::now().date_naive()` emas).

## Tekshirish

```bash
cd backend
cargo test -p api                 # unit testlar (domain, auth, slug, telefon)
cargo clippy -p api -- -D warnings
cargo run -p api                  # .env kerak (backend/.env.example)
```

Smoke test: `scripts/smoke.sh` (API ishlab turganda) owner→admin→manager→teacher, kurs, o'quvchi+ota-ona, guruh start, yo'qlama, xabar navbatini tekshiradi.

## Kod tuzilishi (SOLID)

- Modul bitta ish qiladi. Fayl ~500 qatordan (testsiz) oshsa yoki ikki mavzuni ushlasa — papka-modulga bo'ling (namuna: `modules/agent/`).
- Kengaytiriladigan to'plam (vosita, provayder) — `match` zanjiri emas, trait + ro'yxat. Yangi agent vositasi: `modules/agent/tools/` da `Tool` impl + `REGISTRY` ga qator; paneldagi tasdiq matni `admin/src/lib/agent-confirm.ts` da.
- Umumiy infratuzilma handler modulida yashamaydi (AI kalitlar: `llm_keys` — o'qish, `llm_pool` — navbat).
- Refaktoring alohida commit: xatti-harakat o'zgarmaydi, testlar o'zgarishsiz o'tishi kerak.
- Qatlamlar (namuna: `modules/payments/`): `http` (faqat so'rov/javob) → `service` (qoida, ruxsat, tenant) → `repo` (faqat SQL); sof hisob — `domain`. Agent vositalari handler'ni emas, service'ni chaqiradi.
