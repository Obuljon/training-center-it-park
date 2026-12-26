//! Admin bo'yicha ajratish (tenant) tekshiruvlari.
//!
//! Har bir admin — alohida biznes egasi: u va uning menejerlari yaratgan odamlar, kurslar, guruhlar, xonalar
//! boshqa admin'ga ko'rinmaydi. Owner (`AuthUser::tenant == None`) hammasini ko'radi.
//! Boshqa tenant'ning yozuvi "topilmadi" (404) deb javob beradi — mavjudligi ham sezilmaydi.

use uuid::Uuid;

use crate::{auth::AuthUser, error::AppError, error::AppResult, state::AppState};

async fn exists(st: &AppState, sql: &'static str, user: &AuthUser, id: Uuid, what: &'static str) -> AppResult<()> {
    let ok: bool = sqlx::query_scalar(sql)
        .bind(id)
        .bind(user.scope())
        .fetch_one(&st.db)
        .await?;
    if ok { Ok(()) } else { Err(AppError::NotFound(what)) }
}

pub async fn ensure_course(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<()> {
    exists(
        st,
        "SELECT EXISTS (SELECT 1 FROM courses WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2))",
        user,
        id,
        "Kurs",
    )
    .await
}

pub async fn ensure_room(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<()> {
    exists(
        st,
        "SELECT EXISTS (SELECT 1 FROM rooms WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2))",
        user,
        id,
        "Xona",
    )
    .await
}

pub async fn ensure_group(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<()> {
    exists(
        st,
        "SELECT EXISTS (SELECT 1 FROM groups WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2))",
        user,
        id,
        "Guruh",
    )
    .await
}

pub async fn ensure_lesson(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<()> {
    exists(
        st,
        "SELECT EXISTS (SELECT 1 FROM lessons l JOIN groups g ON g.id = l.group_id
                        WHERE l.id = $1 AND ($2::uuid IS NULL OR g.tenant_id = $2))",
        user,
        id,
        "Dars",
    )
    .await
}

pub async fn ensure_person(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<()> {
    exists(
        st,
        "SELECT EXISTS (SELECT 1 FROM persons WHERE id = $1 AND deleted_at IS NULL
                        AND ($2::uuid IS NULL OR tenant_id = $2))",
        user,
        id,
        "Odam",
    )
    .await
}

#[cfg(test)]
mod tests {
    use axum::{
        Json,
        extract::{Path, State},
    };
    use chrono::{NaiveDate, NaiveTime};
    use sqlx::PgPool;

    use crate::{
        auth::Role,
        error::AppError,
        modules::{
            courses,
            groups::{self, CreateGroup, EnrollReq},
        },
        state::AppState,
        test_support as ts,
    };

    fn hidden<T>(r: Result<T, AppError>) -> bool {
        matches!(r, Err(AppError::NotFound(_)) | Err(AppError::Forbidden) | Err(AppError::BadRequest(_)))
    }

    fn new_group(course: uuid::Uuid, teacher: uuid::Uuid) -> CreateGroup {
        CreateGroup {
            course_id: course,
            name: "Yangi guruh".into(),
            teacher_id: teacher,
            manager_id: None,
            room_id: None,
            district: None,
            start_date: NaiveDate::from_ymd_opt(2027, 1, 11).unwrap(),
            week_days: vec![1, 3, 5],
            start_time: NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
            end_time: NaiveTime::from_hms_opt(12, 0, 0).unwrap(),
            total_lessons: None,
            capacity: None,
        }
    }

    /// Menejer kurs yaratadi, o'z adminining o'qituvchisini biriktiradi (guruhda bitta o'qituvchi),
    /// ko'p o'quvchi qo'shadi; boshqa admin odamlari va kurslari esa ko'rinmaydi.
    #[sqlx::test(migrations = "../../migrations")]
    async fn manager_sets_up_course_teacher_and_students_inside_own_tenant(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let a1 = ts::person(&db, Role::Admin, "admin1").await;
        let a2 = ts::person(&db, Role::Admin, "admin2").await;
        let m1 = ts::person_in(&db, Role::Manager, "men1", Some(a1.id)).await;
        let t1 = ts::person_in(&db, Role::Teacher, "teach1", Some(a1.id)).await;
        let t2 = ts::person_in(&db, Role::Teacher, "teach2", Some(a2.id)).await;
        let s1 = ts::person_in(&db, Role::Student, "stud1", Some(a1.id)).await;
        let s2 = ts::person_in(&db, Role::Student, "stud2", Some(a1.id)).await;
        let s_other = ts::person_in(&db, Role::Student, "stud_o", Some(a2.id)).await;
        let c1 = ts::course_in(&db, a1.id).await;
        let c2 = ts::course_in(&db, a2.id).await;

        // Menejer faqat o'z tenant'ining kurslarini ko'radi
        let Json(list) = courses::list(m1.clone(), State(st.clone())).await.unwrap();
        assert_eq!(list.iter().map(|c| c.id).collect::<Vec<_>>(), vec![c1]);
        assert!(hidden(courses::get_one(m1.clone(), State(st.clone()), Path(c2)).await));

        // Boshqa admin'ning o'qituvchisi yoki kursi bilan guruh ochib bo'lmaydi
        assert!(hidden(groups::create(m1.clone(), State(st.clone()), Json(new_group(c1, t2.id))).await));
        assert!(hidden(groups::create(m1.clone(), State(st.clone()), Json(new_group(c2, t1.id))).await));

        // Shu tenant ichida — bo'ladi; guruh tenant'i admin tenant'i, mas'ul — menejerning o'zi
        let Json(g) = groups::create(m1.clone(), State(st.clone()), Json(new_group(c1, t1.id))).await.unwrap();
        assert_eq!(g.teacher_id, t1.id);
        assert_eq!(g.manager_id, m1.id);
        let tenant: Option<uuid::Uuid> = sqlx::query_scalar("SELECT tenant_id FROM groups WHERE id = $1")
            .bind(g.id)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(tenant, Some(a1.id));

        // Bitta guruhga ko'plab o'quvchi; boshqa admin o'quvchisi — yo'q
        let ok = groups::enroll(
            m1.clone(),
            State(st.clone()),
            Path(g.id),
            Json(EnrollReq { student_ids: vec![s1.id, s2.id] }),
        )
        .await;
        assert!(ok.is_ok());
        let r = groups::enroll(
            m1.clone(),
            State(st.clone()),
            Path(g.id),
            Json(EnrollReq { student_ids: vec![s_other.id] }),
        )
        .await;
        assert!(hidden(r));
        let Json(rows) = groups::students(m1.clone(), State(st.clone()), Path(g.id)).await.unwrap();
        assert_eq!(rows.len(), 2);

        // Boshqa admin guruhni ko'rmaydi, undagi o'quvchilarni ham; owner — ko'radi
        let owner = ts::person(&db, Role::Owner, "boss").await;
        assert!(hidden(groups::get_one(a2.clone(), State(st.clone()), Path(g.id)).await));
        assert!(hidden(groups::students(a2.clone(), State(st.clone()), Path(g.id)).await));
        assert!(groups::get_one(owner, State(st.clone()), Path(g.id)).await.is_ok());
    }
}
