//! O'quvchining o'z kabineti: biriktirilgan guruhlar, darslar vaqti, davomati va dars mavzulari (mustaqil o'qish uchun).
//! Faqat o'quvchi, faqat o'z yozuvlari (`user.id`).

use axum::{Json, extract::State};
use chrono::{NaiveDate, NaiveTime};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    error::AppResult,
    state::AppState,
};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct MyLesson {
    #[serde(skip)]
    pub group_id: Uuid,
    pub lesson_no: i32,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    /// scheduled | completed | cancelled
    pub status: String,
    /// present | absent | late | excused (belgilanmagan bo'lsa — yo'q)
    pub attendance: Option<String>,
    pub title: Option<String>,
    pub content: Option<String>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct MyGroup {
    pub id: Uuid,
    pub name: String,
    pub course_name: String,
    pub teacher_name: String,
    /// active | finished
    pub enrollment_status: String,
    #[sqlx(skip)]
    pub missed: usize,
    #[sqlx(skip)]
    pub lessons: Vec<MyLesson>,
}

pub async fn lessons(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<MyGroup>>> {
    user.require(&[Role::Student])?;
    let mut groups: Vec<MyGroup> = sqlx::query_as(
        "SELECT g.id, g.name, c.name AS course_name, t.full_name AS teacher_name, e.status AS enrollment_status
         FROM enrollments e JOIN groups g ON g.id = e.group_id JOIN courses c ON c.id = g.course_id
         JOIN persons t ON t.id = g.teacher_id
         WHERE e.student_id = $1 AND e.status IN ('active','finished') ORDER BY e.status, g.name",
    )
    .bind(user.id)
    .fetch_all(&st.db)
    .await?;
    let ids: Vec<Uuid> = groups.iter().map(|g| g.id).collect();
    let all: Vec<MyLesson> = sqlx::query_as(
        "SELECT l.group_id, l.lesson_no, l.date, l.start_time, l.end_time, l.status, a.status AS attendance,
                i.title, i.content
         FROM lessons l
         LEFT JOIN attendance a ON a.lesson_id = l.id AND a.student_id = $1
         LEFT JOIN lesson_plan_items i ON i.group_id = l.group_id AND i.position = l.lesson_no
         WHERE l.group_id = ANY($2) ORDER BY l.lesson_no",
    )
    .bind(user.id)
    .bind(&ids)
    .fetch_all(&st.db)
    .await?;
    for mut l in all {
        // Til belgilari ({en:...}) faqat ovoz uchun — o'quvchiga toza matn
        l.content = l.content.map(|c| crate::domain::audio::strip_marks(&c));
        if let Some(g) = groups.iter_mut().find(|g| g.id == l.group_id) {
            g.missed += usize::from(l.attendance.as_deref() == Some("absent"));
            g.lessons.push(l);
        }
    }
    Ok(Json(groups))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{modules::students, test_support as ts};
    use sqlx::PgPool;

    #[sqlx::test(migrations = "../../migrations")]
    async fn new_student_gets_login_and_sees_only_own_lessons(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm-my").await;
        let teacher = ts::person_in(&db, Role::Teacher, "tch-my", Some(admin.id)).await;
        let manager = ts::person_in(&db, Role::Manager, "men-my", Some(admin.id)).await;
        let course = ts::course_in(&db, admin.id).await;
        let monday = NaiveDate::from_ymd_opt(2027, 1, 4).unwrap();
        let group = ts::group(&db, course, teacher.id, manager.id, "active", monday, 10).await;

        let make = || {
            let req: students::CreateStudent = serde_json::from_value(serde_json::json!({ "full_name": "Karimov Aziz" })).unwrap();
            students::create(admin.clone(), State(st.clone()), Json(req))
        };
        let a = make().await.unwrap().0;
        let b = make().await.unwrap().0;
        let (ca, cb) = (a.credentials.unwrap(), b.credentials.unwrap());
        assert_eq!((ca.login.as_str(), cb.login.as_str()), ("karimov.aziz", "karimov.aziz2"));
        assert!(a.person.must_change_password);
        assert!(ts::try_login(&st, &ca.login, &ca.password).await.is_ok());

        sqlx::query("INSERT INTO enrollments (group_id, student_id) VALUES ($1, $2)").bind(group).bind(a.person.id).execute(&db).await.unwrap();
        for no in 1..=2 {
            let id: Uuid = sqlx::query_scalar(
                "INSERT INTO lessons (group_id, lesson_no, date, start_time, end_time, teacher_id, status)
                 VALUES ($1, $2, $3, '10:00', '12:00', $4, 'completed') RETURNING id",
            )
            .bind(group).bind(no).bind(monday).bind(teacher.id).fetch_one(&db).await.unwrap();
            let mark = if no == 1 { "absent" } else { "present" };
            sqlx::query("INSERT INTO attendance (lesson_id, student_id, status, marked_by) VALUES ($1,$2,$3,$4)")
                .bind(id).bind(a.person.id).bind(mark).bind(teacher.id).execute(&db).await.unwrap();
        }
        sqlx::query("INSERT INTO lesson_plan_items (group_id, position, title, content) VALUES ($1, 1, 'Kirish', 'Matn')")
            .bind(group).execute(&db).await.unwrap();

        let me = |id| AuthUser { id, role: Role::Student, tenant: Some(admin.id), sid: Uuid::nil() };
        let mine = lessons(me(a.person.id), State(st.clone())).await.unwrap().0;
        assert_eq!((mine.len(), mine[0].missed, mine[0].lessons.len()), (1, 1, 2));
        assert_eq!(mine[0].lessons[0].title.as_deref(), Some("Kirish"));
        assert!(lessons(me(b.person.id), State(st.clone())).await.unwrap().0.is_empty());
        assert!(lessons(teacher.clone(), State(st.clone())).await.is_err());
    }
}
