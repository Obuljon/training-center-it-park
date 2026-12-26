//! `GET /api/dashboard` — rolga mos bosh sahifa: owner/admin — butun markaz, menejer — o'z guruhlari,
//! o'qituvchi — o'z darslari, o'quvchi — o'z jadvali. Sanalar `APP_TIMEZONE` (Asia/Tashkent) bo'yicha.
//! Har ro'yxat bitta SQL bilan olinadi (N+1 yo'q); to'lovlar ko'rsatilmaydi.
//!
//! Davomat foizi = (keldi + kechikdi) / (keldi + kechikdi + kelmadi). "Sababli" hisobga olinmaydi.

use axum::{Json, extract::State};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    error::AppResult,
    state::AppState,
};

/// Ketma-ket shuncha "kelmadi" — xavf guruhida
pub const RISK_STREAK: i64 = 3;
/// Oxirgi 30 kunda kelmaganlar ulushi (%) shundan ko'p yoki teng — xavf guruhida
pub const RISK_ABSENT_PCT: i64 = 25;
/// Ulush hisoblanishi uchun oyda kamida shuncha belgilangan dars bo'lishi kerak
pub const RISK_MIN_MARKED: i64 = 4;
/// "Tez boshlanadigan" guruhlar oralig'i (kun)
const STARTING_WITHIN_DAYS: i64 = 14;
/// Yo'qlamasi qilinmagan darslar shuncha kun orqaga qaraladi
const OVERDUE_LOOKBACK_DAYS: i64 = 14;

// ---------- sof funksiyalar (unit testlar bilan) ----------

/// Foiz (1 kasr xonasi); maxraj 0 bo'lsa — `None` (ma'lumot yo'q, 0% emas)
pub fn rate(part: i64, total: i64) -> Option<f64> {
    (total > 0).then(|| (part as f64 * 1000.0 / total as f64).round() / 10.0)
}

/// Joriy va oldingi davr farqi (foiz punktlarida)
pub fn delta(cur: Option<f64>, prev: Option<f64>) -> Option<f64> {
    Some(((cur? - prev?) * 10.0).round() / 10.0)
}

/// Hafta boshi — dushanba
pub fn week_start(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

/// Mahalliy kun boshining UTC vaqti (leads.created_at kabi TIMESTAMPTZ ustunlar uchun)
pub fn day_start_utc(d: NaiveDate, tz: Tz) -> DateTime<Utc> {
    tz.from_local_datetime(&d.and_time(NaiveTime::MIN))
        .earliest()
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or_else(|| d.and_time(NaiveTime::MIN).and_utc())
}

/// Xavf qoidasi: ketma-ket 3+ marta kelmagan YOKI oyda (kamida 4 ta belgilangan darsdan) 25%+ kelmagan
pub fn is_at_risk(streak: i64, absent_30: i64, marked_30: i64) -> bool {
    streak >= RISK_STREAK || (marked_30 >= RISK_MIN_MARKED && absent_30 * 100 >= RISK_ABSENT_PCT * marked_30)
}

// ---------- javob tiplari ----------

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Dashboard {
    Admin(Box<AdminDash>),
    Manager(Box<ManagerDash>),
    Teacher(Box<TeacherDash>),
    Student(Box<StudentDash>),
}

#[derive(Serialize)]
pub struct Rate {
    pub attended: i64,
    pub marked: i64,
    pub rate: Option<f64>,
}

impl Rate {
    fn new(attended: i64, marked: i64) -> Self {
        Self { attended, marked, rate: rate(attended, marked) }
    }
}

/// Joriy hafta (dushanbadan bugungacha) va o'tgan haftaning xuddi shu kunlari
#[derive(Serialize)]
pub struct WeekCompare {
    pub current: Rate,
    pub previous: Rate,
    pub delta: Option<f64>,
}

#[derive(Serialize, FromRow, Debug, PartialEq)]
pub struct ActiveTotal {
    pub active: i64,
    /// O'chirilmaganlar (faol + nofaol)
    pub total: i64,
}

#[derive(Serialize)]
pub struct AdminKpi {
    /// Faqat owner uchun: adminlar soni (admin adminlarni ko'rmaydi)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub admins: Option<ActiveTotal>,
    /// Kamida bitta faol guruhga yozilgan o'quvchilar
    pub active_students: i64,
    pub active_groups: i64,
    pub teachers: i64,
    pub managers: i64,
    pub lessons_today: i64,
    pub attendance_week: WeekCompare,
    pub leads_week: i64,
    pub leads_prev_week: i64,
    /// Oxirgi 30 kun: kelgan lidlar va ulardan o'quvchi bo'lganlari
    pub leads_30d: i64,
    pub enrolled_30d: i64,
    pub conversion: Option<f64>,
    pub students_without_group: i64,
}

#[derive(Serialize, FromRow)]
pub struct DayPoint {
    pub date: NaiveDate,
    pub attended: i64,
    pub marked: i64,
    #[sqlx(skip)]
    pub rate: Option<f64>,
}

#[derive(Serialize, FromRow)]
pub struct Count {
    pub key: String,
    pub count: i64,
}

#[derive(Serialize, FromRow)]
pub struct TodayLesson {
    pub id: Uuid,
    pub group_id: Uuid,
    pub group_name: String,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub teacher_name: String,
    pub room_name: Option<String>,
    pub status: String,
    pub attendance_taken: bool,
    pub students: i64,
}

#[derive(Serialize, FromRow)]
pub struct OverdueLesson {
    pub id: Uuid,
    pub group_id: Uuid,
    pub group_name: String,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub teacher_name: String,
    #[serde(skip)]
    pub total: i64,
}

#[derive(Serialize, FromRow)]
pub struct NewLead {
    pub id: Uuid,
    pub full_name: String,
    pub source: String,
    pub course_name: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(skip)]
    pub total: i64,
}

#[derive(Serialize, FromRow)]
pub struct StartingGroup {
    pub id: Uuid,
    pub name: String,
    pub course_name: String,
    pub start_date: NaiveDate,
    pub capacity: i32,
    pub enrolled: i64,
}

#[derive(Serialize, FromRow)]
pub struct AtRisk {
    pub student_id: Uuid,
    pub full_name: String,
    pub group_id: Uuid,
    pub group_name: String,
    pub streak: i64,
    pub absent_30: i64,
    pub marked_30: i64,
}

#[derive(Serialize, FromRow)]
pub struct Ungrouped {
    pub id: Uuid,
    pub full_name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct Listed<T> {
    pub items: Vec<T>,
    pub total: i64,
}

#[derive(Serialize)]
pub struct SystemInfo {
    pub telegram_enabled: bool,
    pub jobs_pending: i64,
    pub jobs_failed: i64,
}

#[derive(Serialize)]
pub struct AdminDash {
    pub today: NaiveDate,
    pub kpi: AdminKpi,
    pub attendance_30d: Vec<DayPoint>,
    pub leads_by_source: Vec<Count>,
    pub students_by_course: Vec<Count>,
    pub today_lessons: Vec<TodayLesson>,
    pub overdue: Listed<OverdueLesson>,
    pub new_leads: Listed<NewLead>,
    pub at_risk: Vec<AtRisk>,
    pub starting_groups: Vec<StartingGroup>,
    pub ungrouped: Vec<Ungrouped>,
    pub system: SystemInfo,
}

#[derive(Serialize)]
pub struct ManagerDash {
    pub today: NaiveDate,
    pub active_groups: i64,
    pub active_students: i64,
    pub attendance_week: WeekCompare,
    pub today_lessons: Vec<TodayLesson>,
    pub overdue: Listed<OverdueLesson>,
    pub new_leads: Listed<NewLead>,
    pub starting_groups: Vec<StartingGroup>,
    pub at_risk: Vec<AtRisk>,
}

#[derive(Serialize, FromRow)]
pub struct GroupRate {
    pub id: Uuid,
    pub name: String,
    pub course_name: String,
    pub students: i64,
    pub attended: i64,
    pub marked: i64,
    #[sqlx(skip)]
    pub rate: Option<f64>,
}

#[derive(Serialize)]
pub struct TeacherDash {
    pub today: NaiveDate,
    pub attendance_week: WeekCompare,
    pub today_lessons: Vec<TodayLesson>,
    pub overdue: Listed<OverdueLesson>,
    pub groups: Vec<GroupRate>,
    pub at_risk: Vec<AtRisk>,
}

#[derive(Serialize, FromRow)]
pub struct NextLesson {
    pub id: Uuid,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub group_name: String,
    pub teacher_name: String,
    pub room_name: Option<String>,
}

#[derive(Serialize, FromRow)]
pub struct StudentGroup {
    pub id: Uuid,
    pub name: String,
    pub course_name: String,
    pub teacher_name: String,
    pub week_days: Vec<i16>,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub lessons_done: i64,
    pub total_lessons: i32,
}

#[derive(Serialize)]
pub struct StudentDash {
    pub today: NaiveDate,
    pub next_lessons: Vec<NextLesson>,
    /// Oxirgi 30 kun va butun davr
    pub attendance_30d: Rate,
    pub attendance_all: Rate,
    pub absent_all: i64,
    pub groups: Vec<StudentGroup>,
}

// ---------- ko'lam (scope) ----------

/// Kim nimani ko'radi: `$n` doim bind qilinadi (All uchun NULL)
#[derive(Clone, Copy)]
pub enum Scope {
    All,
    /// Admin: faqat o'z tenant'i (biznesi) ichidagi guruhlar va odamlar
    Tenant(Uuid),
    Manager(Uuid),
    Teacher(Uuid),
}

impl Scope {
    fn id(self) -> Option<Uuid> {
        match self {
            Scope::All => None,
            Scope::Tenant(id) | Scope::Manager(id) | Scope::Teacher(id) => Some(id),
        }
    }
    /// `lessons l JOIN groups g` so'rovlari uchun (o'qituvchi — darsning o'qituvchisi, o'rinbosar ham)
    fn lessons(self, n: u8) -> String {
        match self {
            Scope::All => format!("${n}::uuid IS NULL"),
            Scope::Tenant(_) => format!("g.tenant_id = ${n}"),
            Scope::Manager(_) => format!("g.manager_id = ${n}"),
            Scope::Teacher(_) => format!("l.teacher_id = ${n}"),
        }
    }
    /// faqat `groups g` so'rovlari uchun
    fn groups(self, n: u8) -> String {
        match self {
            Scope::All => format!("${n}::uuid IS NULL"),
            Scope::Tenant(_) => format!("g.tenant_id = ${n}"),
            Scope::Manager(_) => format!("g.manager_id = ${n}"),
            Scope::Teacher(_) => format!("g.teacher_id = ${n}"),
        }
    }
}

struct Ctx<'a> {
    st: &'a AppState,
    today: NaiveDate,
    now: NaiveTime,
    scope: Scope,
}

// ---------- so'rovlar ----------

impl Ctx<'_> {
    async fn week_compare(&self) -> AppResult<WeekCompare> {
        let start = week_start(self.today);
        let (prev_start, prev_end) = (start - Duration::days(7), self.today - Duration::days(7));
        let sql = format!(
            "SELECT
               count(*) FILTER (WHERE l.date >= $1 AND a.status IN ('present','late')),
               count(*) FILTER (WHERE l.date >= $1 AND a.status <> 'excused'),
               count(*) FILTER (WHERE l.date <= $4 AND a.status IN ('present','late')),
               count(*) FILTER (WHERE l.date <= $4 AND a.status <> 'excused')
             FROM attendance a JOIN lessons l ON l.id = a.lesson_id JOIN groups g ON g.id = l.group_id
             WHERE l.date BETWEEN $3 AND $2 AND {}",
            self.scope.lessons(5)
        );
        let (ca, cm, pa, pm): (i64, i64, i64, i64) = sqlx::query_as(&sql)
            .bind(start)
            .bind(self.today)
            .bind(prev_start)
            .bind(prev_end)
            .bind(self.scope.id())
            .fetch_one(&self.st.db)
            .await?;
        let (current, previous) = (Rate::new(ca, cm), Rate::new(pa, pm));
        Ok(WeekCompare { delta: delta(current.rate, previous.rate), current, previous })
    }

    async fn today_lessons(&self) -> AppResult<Vec<TodayLesson>> {
        let sql = format!(
            "SELECT l.id, l.group_id, g.name AS group_name, l.start_time, l.end_time,
                    t.full_name AS teacher_name, r.name AS room_name, l.status,
                    EXISTS (SELECT 1 FROM attendance a WHERE a.lesson_id = l.id) AS attendance_taken,
                    (SELECT count(*) FROM enrollments e WHERE e.group_id = l.group_id AND e.status = 'active') AS students
             FROM lessons l
             JOIN groups g ON g.id = l.group_id
             JOIN persons t ON t.id = l.teacher_id
             LEFT JOIN rooms r ON r.id = l.room_id
             WHERE l.date = $1 AND l.status <> 'cancelled' AND {}
             ORDER BY l.start_time, g.name",
            self.scope.lessons(2)
        );
        Ok(sqlx::query_as(&sql).bind(self.today).bind(self.scope.id()).fetch_all(&self.st.db).await?)
    }

    /// Tugagan, lekin yo'qlamasi qilinmagan darslar (oxirgi 14 kun, faol guruhlar, o'quvchisi bor)
    async fn overdue(&self) -> AppResult<Listed<OverdueLesson>> {
        let sql = format!(
            "SELECT l.id, l.group_id, g.name AS group_name, l.date, l.start_time, t.full_name AS teacher_name,
                    count(*) OVER () AS total
             FROM lessons l
             JOIN groups g ON g.id = l.group_id AND g.status = 'active'
             JOIN persons t ON t.id = l.teacher_id
             WHERE l.status <> 'cancelled'
               AND l.date >= $1::date - $4::int
               AND (l.date < $1 OR (l.date = $1 AND l.end_time <= $2))
               AND NOT EXISTS (SELECT 1 FROM attendance a WHERE a.lesson_id = l.id)
               AND EXISTS (SELECT 1 FROM enrollments e WHERE e.group_id = l.group_id AND e.status = 'active')
               AND {}
             ORDER BY l.date, l.start_time
             LIMIT 20",
            self.scope.lessons(3)
        );
        let items: Vec<OverdueLesson> = sqlx::query_as(&sql)
            .bind(self.today)
            .bind(self.now)
            .bind(self.scope.id())
            .bind(OVERDUE_LOOKBACK_DAYS as i32)
            .fetch_all(&self.st.db)
            .await?;
        Ok(Listed { total: items.first().map_or(0, |i| i.total), items })
    }

    /// Yangi lidlar. Menejer — o'ziga biriktirilgan yoki hali hech kimga biriktirilmaganlar.
    async fn new_leads(&self) -> AppResult<Listed<NewLead>> {
        let filter = match self.scope {
            Scope::Manager(_) => "(l.assigned_manager_id = $1 OR l.assigned_manager_id IS NULL)",
            _ => "$1::uuid IS NULL OR TRUE",
        };
        let sql = format!(
            "SELECT l.id, l.full_name, l.source, c.name AS course_name, l.created_at, count(*) OVER () AS total
             FROM leads l LEFT JOIN courses c ON c.id = l.course_id
             WHERE l.status = 'new' AND ({filter})
             ORDER BY l.created_at DESC
             LIMIT 8"
        );
        let items: Vec<NewLead> = sqlx::query_as(&sql).bind(self.scope.id()).fetch_all(&self.st.db).await?;
        Ok(Listed { total: items.first().map_or(0, |i| i.total), items })
    }

    /// 14 kun ichida boshlanadigan, bo'sh joyi bor guruhlar
    async fn starting_groups(&self) -> AppResult<Vec<StartingGroup>> {
        let sql = format!(
            "SELECT * FROM (
               SELECT g.id, g.name, c.name AS course_name, g.start_date, g.capacity,
                      (SELECT count(*) FROM enrollments e WHERE e.group_id = g.id AND e.status = 'active') AS enrolled
               FROM groups g JOIN courses c ON c.id = g.course_id
               WHERE g.status IN ('draft','active') AND g.start_date BETWEEN $1 AND $1::date + $2::int AND {}
             ) s
             WHERE enrolled < capacity
             ORDER BY start_date, name",
            self.scope.groups(3)
        );
        Ok(sqlx::query_as(&sql)
            .bind(self.today)
            .bind(STARTING_WITHIN_DAYS as i32)
            .bind(self.scope.id())
            .fetch_all(&self.st.db)
            .await?)
    }

    /// Xavf guruhidagi o'quvchilar (faol guruh + faol a'zolik). Qoida — `is_at_risk`.
    async fn at_risk(&self) -> AppResult<Vec<AtRisk>> {
        let sql = format!(
            "WITH marks AS (
               SELECT a.student_id, l.group_id, l.date, a.status,
                      row_number() OVER (PARTITION BY a.student_id, l.group_id
                                         ORDER BY l.date DESC, l.lesson_no DESC) AS rn
               FROM attendance a
               JOIN lessons l ON l.id = a.lesson_id
               JOIN groups g ON g.id = l.group_id AND g.status = 'active'
               JOIN enrollments e ON e.group_id = l.group_id AND e.student_id = a.student_id AND e.status = 'active'
               WHERE l.date <= $1 AND l.date > $1::date - 90 AND {}
             ), agg AS (
               SELECT student_id, group_id,
                      coalesce(min(rn) FILTER (WHERE status <> 'absent'), max(rn) + 1) - 1 AS streak,
                      count(*) FILTER (WHERE status = 'absent' AND date > $1::date - 30) AS absent_30,
                      count(*) FILTER (WHERE status <> 'excused' AND date > $1::date - 30) AS marked_30
               FROM marks GROUP BY student_id, group_id
             )
             SELECT agg.student_id, p.full_name, agg.group_id, g.name AS group_name,
                    agg.streak, agg.absent_30, agg.marked_30
             FROM agg
             JOIN persons p ON p.id = agg.student_id AND p.deleted_at IS NULL
             JOIN groups g ON g.id = agg.group_id
             WHERE agg.streak >= $3 OR (agg.marked_30 >= $4 AND agg.absent_30 * 100 >= $5 * agg.marked_30)
             ORDER BY agg.streak DESC, agg.absent_30 DESC, p.full_name
             LIMIT 20",
            self.scope.lessons(2)
        );
        let rows: Vec<AtRisk> = sqlx::query_as(&sql)
            .bind(self.today)
            .bind(self.scope.id())
            .bind(RISK_STREAK)
            .bind(RISK_MIN_MARKED)
            .bind(RISK_ABSENT_PCT)
            .fetch_all(&self.st.db)
            .await?;
        // SQL shart bilan bir xil — qoida o'zgarsa, test ikkalasini solishtiradi
        debug_assert!(rows.iter().all(|r| is_at_risk(r.streak, r.absent_30, r.marked_30)));
        Ok(rows)
    }

    async fn group_counts(&self) -> AppResult<(i64, i64)> {
        let sql = format!(
            "SELECT count(DISTINCT g.id),
                    count(DISTINCT e.student_id) FILTER (WHERE e.status = 'active')
             FROM groups g LEFT JOIN enrollments e ON e.group_id = g.id
             WHERE g.status = 'active' AND {}",
            self.scope.groups(1)
        );
        Ok(sqlx::query_as(&sql).bind(self.scope.id()).fetch_one(&self.st.db).await?)
    }
}

async fn admin(cx: &Ctx<'_>, is_owner: bool) -> AppResult<AdminDash> {
    let tz = cx.st.cfg.timezone;
    let week = day_start_utc(week_start(cx.today), tz);
    let prev_week = day_start_utc(week_start(cx.today) - Duration::days(7), tz);
    let now_utc = Utc::now();
    let prev_week_now = now_utc - Duration::days(7);
    let month = day_start_utc(cx.today - Duration::days(29), tz);

    #[derive(FromRow)]
    struct K {
        active_students: i64,
        active_groups: i64,
        teachers: i64,
        managers: i64,
        leads_week: i64,
        leads_prev_week: i64,
        leads_30d: i64,
        enrolled_30d: i64,
        ungrouped: i64,
    }
    // Admin faqat o'z tenant'ini ko'radi (owner — hammasini)
    let tenant = match cx.scope {
        Scope::Tenant(id) => Some(id),
        _ => None,
    };
    let k: K = sqlx::query_as(
        "SELECT
           (SELECT count(DISTINCT e.student_id) FROM enrollments e
              JOIN groups g ON g.id = e.group_id AND g.status IN ('draft','active')
              JOIN persons p ON p.id = e.student_id AND p.deleted_at IS NULL AND p.status = 'active'
             WHERE e.status = 'active' AND ($5::uuid IS NULL OR g.tenant_id = $5)) AS active_students,
           (SELECT count(*) FROM groups WHERE status = 'active' AND ($5::uuid IS NULL OR tenant_id = $5)) AS active_groups,
           (SELECT count(*) FROM persons WHERE role = 'teacher' AND status = 'active' AND deleted_at IS NULL
              AND ($5::uuid IS NULL OR tenant_id = $5)) AS teachers,
           (SELECT count(*) FROM persons WHERE role = 'manager' AND status = 'active' AND deleted_at IS NULL
              AND ($5::uuid IS NULL OR tenant_id = $5)) AS managers,
           (SELECT count(*) FROM leads WHERE created_at >= $1) AS leads_week,
           (SELECT count(*) FROM leads WHERE created_at >= $2 AND created_at < $3) AS leads_prev_week,
           (SELECT count(*) FROM leads WHERE created_at >= $4) AS leads_30d,
           (SELECT count(*) FROM leads WHERE created_at >= $4 AND status = 'enrolled') AS enrolled_30d,
           (SELECT count(*) FROM persons p WHERE p.role = 'student' AND p.status = 'active' AND p.deleted_at IS NULL
              AND ($5::uuid IS NULL OR p.tenant_id = $5)
              AND NOT EXISTS (SELECT 1 FROM enrollments e WHERE e.student_id = p.id AND e.status = 'active')) AS ungrouped",
    )
    .bind(week)
    .bind(prev_week)
    .bind(prev_week_now)
    .bind(month)
    .bind(tenant)
    .fetch_one(&cx.st.db)
    .await?;

    let mut attendance_30d: Vec<DayPoint> = sqlx::query_as(
        "SELECT d::date AS date, coalesce(s.attended, 0) AS attended, coalesce(s.marked, 0) AS marked
         FROM generate_series($1::date - 29, $1::date, interval '1 day') d
         LEFT JOIN (
           SELECT l.date,
                  count(*) FILTER (WHERE a.status IN ('present','late')) AS attended,
                  count(*) FILTER (WHERE a.status <> 'excused') AS marked
           FROM attendance a JOIN lessons l ON l.id = a.lesson_id JOIN groups g ON g.id = l.group_id
           WHERE l.date BETWEEN $1::date - 29 AND $1 AND ($2::uuid IS NULL OR g.tenant_id = $2)
           GROUP BY l.date
         ) s ON s.date = d::date
         ORDER BY 1",
    )
    .bind(cx.today)
    .bind(tenant)
    .fetch_all(&cx.st.db)
    .await?;
    for p in &mut attendance_30d {
        p.rate = rate(p.attended, p.marked);
    }

    let leads_by_source: Vec<Count> = sqlx::query_as(
        "SELECT source AS key, count(*) AS count FROM leads WHERE created_at >= $1 GROUP BY source ORDER BY 2 DESC",
    )
    .bind(month)
    .fetch_all(&cx.st.db)
    .await?;
    let students_by_course: Vec<Count> = sqlx::query_as(
        "SELECT c.name AS key, count(DISTINCT e.student_id) AS count
         FROM enrollments e
         JOIN groups g ON g.id = e.group_id AND g.status IN ('draft','active')
         JOIN courses c ON c.id = g.course_id
         WHERE e.status = 'active' AND ($1::uuid IS NULL OR g.tenant_id = $1)
         GROUP BY c.id, c.name ORDER BY 2 DESC, 1 LIMIT 12",
    )
    .bind(tenant)
    .fetch_all(&cx.st.db)
    .await?;
    let ungrouped: Vec<Ungrouped> = sqlx::query_as(
        "SELECT p.id, p.full_name, p.created_at FROM persons p
         WHERE p.role = 'student' AND p.status = 'active' AND p.deleted_at IS NULL
           AND ($1::uuid IS NULL OR p.tenant_id = $1)
           AND NOT EXISTS (SELECT 1 FROM enrollments e WHERE e.student_id = p.id AND e.status = 'active')
         ORDER BY p.created_at DESC LIMIT 8",
    )
    .bind(tenant)
    .fetch_all(&cx.st.db)
    .await?;
    let (jobs_pending, jobs_failed): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM notification_jobs n JOIN persons s ON s.id = n.student_id
                  WHERE n.status = 'pending' AND ($1::uuid IS NULL OR s.tenant_id = $1)),
                (SELECT count(*) FROM notification_jobs n JOIN persons s ON s.id = n.student_id
                  WHERE n.status = 'failed' AND ($1::uuid IS NULL OR s.tenant_id = $1))",
    )
    .bind(tenant)
    .fetch_one(&cx.st.db)
    .await?;

    let admins: Option<ActiveTotal> = if is_owner {
        Some(
            sqlx::query_as(
                "SELECT count(*) FILTER (WHERE status = 'active') AS active, count(*) AS total
                 FROM persons WHERE role = 'admin' AND deleted_at IS NULL",
            )
            .fetch_one(&cx.st.db)
            .await?,
        )
    } else {
        None
    };

    let today_lessons = cx.today_lessons().await?;
    Ok(AdminDash {
        today: cx.today,
        kpi: AdminKpi {
            admins,
            active_students: k.active_students,
            active_groups: k.active_groups,
            teachers: k.teachers,
            managers: k.managers,
            lessons_today: today_lessons.len() as i64,
            attendance_week: cx.week_compare().await?,
            leads_week: k.leads_week,
            leads_prev_week: k.leads_prev_week,
            leads_30d: k.leads_30d,
            enrolled_30d: k.enrolled_30d,
            conversion: rate(k.enrolled_30d, k.leads_30d),
            students_without_group: k.ungrouped,
        },
        attendance_30d,
        leads_by_source,
        students_by_course,
        today_lessons,
        overdue: cx.overdue().await?,
        new_leads: cx.new_leads().await?,
        at_risk: cx.at_risk().await?,
        starting_groups: cx.starting_groups().await?,
        ungrouped,
        system: SystemInfo { telegram_enabled: cx.st.cfg.telegram_enabled, jobs_pending, jobs_failed },
    })
}

async fn manager(cx: &Ctx<'_>) -> AppResult<ManagerDash> {
    let (active_groups, active_students) = cx.group_counts().await?;
    Ok(ManagerDash {
        today: cx.today,
        active_groups,
        active_students,
        attendance_week: cx.week_compare().await?,
        today_lessons: cx.today_lessons().await?,
        overdue: cx.overdue().await?,
        new_leads: cx.new_leads().await?,
        starting_groups: cx.starting_groups().await?,
        at_risk: cx.at_risk().await?,
    })
}

async fn teacher(cx: &Ctx<'_>, id: Uuid) -> AppResult<TeacherDash> {
    let mut groups: Vec<GroupRate> = sqlx::query_as(
        "SELECT g.id, g.name, c.name AS course_name,
                (SELECT count(*) FROM enrollments e WHERE e.group_id = g.id AND e.status = 'active') AS students,
                count(a.lesson_id) FILTER (WHERE a.status IN ('present','late')) AS attended,
                count(a.lesson_id) FILTER (WHERE a.status <> 'excused') AS marked
         FROM groups g
         JOIN courses c ON c.id = g.course_id
         LEFT JOIN lessons l ON l.group_id = g.id AND l.date > $1::date - 30 AND l.date <= $1
         LEFT JOIN attendance a ON a.lesson_id = l.id
         WHERE g.status = 'active' AND g.teacher_id = $2
         GROUP BY g.id, c.name
         ORDER BY g.name",
    )
    .bind(cx.today)
    .bind(id)
    .fetch_all(&cx.st.db)
    .await?;
    for g in &mut groups {
        g.rate = rate(g.attended, g.marked);
    }
    Ok(TeacherDash {
        today: cx.today,
        attendance_week: cx.week_compare().await?,
        today_lessons: cx.today_lessons().await?,
        overdue: cx.overdue().await?,
        groups,
        at_risk: cx.at_risk().await?,
    })
}

async fn student(cx: &Ctx<'_>, id: Uuid) -> AppResult<StudentDash> {
    let next_lessons: Vec<NextLesson> = sqlx::query_as(
        "SELECT l.id, l.date, l.start_time, l.end_time, g.name AS group_name,
                t.full_name AS teacher_name, r.name AS room_name
         FROM lessons l
         JOIN enrollments e ON e.group_id = l.group_id AND e.student_id = $1 AND e.status = 'active'
         JOIN groups g ON g.id = l.group_id AND g.status IN ('draft','active')
         JOIN persons t ON t.id = l.teacher_id
         LEFT JOIN rooms r ON r.id = l.room_id
         WHERE l.status = 'scheduled' AND (l.date > $2 OR (l.date = $2 AND l.end_time > $3))
         ORDER BY l.date, l.start_time
         LIMIT 6",
    )
    .bind(id)
    .bind(cx.today)
    .bind(cx.now)
    .fetch_all(&cx.st.db)
    .await?;
    let (a30, m30, a_all, m_all, absent_all): (i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE l.date > $2::date - 30 AND a.status IN ('present','late')),
                count(*) FILTER (WHERE l.date > $2::date - 30 AND a.status <> 'excused'),
                count(*) FILTER (WHERE a.status IN ('present','late')),
                count(*) FILTER (WHERE a.status <> 'excused'),
                count(*) FILTER (WHERE a.status = 'absent')
         FROM attendance a JOIN lessons l ON l.id = a.lesson_id
         WHERE a.student_id = $1",
    )
    .bind(id)
    .bind(cx.today)
    .fetch_one(&cx.st.db)
    .await?;
    let groups: Vec<StudentGroup> = sqlx::query_as(
        "SELECT g.id, g.name, c.name AS course_name, t.full_name AS teacher_name, g.week_days,
                g.start_time, g.end_time,
                (SELECT count(*) FROM lessons l WHERE l.group_id = g.id AND l.status = 'completed') AS lessons_done,
                g.total_lessons
         FROM enrollments e
         JOIN groups g ON g.id = e.group_id AND g.status IN ('draft','active')
         JOIN courses c ON c.id = g.course_id
         JOIN persons t ON t.id = g.teacher_id
         WHERE e.student_id = $1 AND e.status = 'active'
         ORDER BY g.start_date",
    )
    .bind(id)
    .fetch_all(&cx.st.db)
    .await?;
    Ok(StudentDash {
        today: cx.today,
        next_lessons,
        attendance_30d: Rate::new(a30, m30),
        attendance_all: Rate::new(a_all, m_all),
        absent_all,
        groups,
    })
}

pub async fn get(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Dashboard>> {
    Ok(Json(build(&st, &user, st.today(), st.now_time()).await?))
}

/// Testlar sanani o'zi beradi
pub async fn build(st: &AppState, user: &AuthUser, today: NaiveDate, now: NaiveTime) -> AppResult<Dashboard> {
    let scope = match user.role {
        Role::Owner => Scope::All,
        Role::Admin => Scope::Tenant(user.tenant.unwrap_or(user.id)),
        Role::Manager => Scope::Manager(user.id),
        Role::Teacher | Role::Student => Scope::Teacher(user.id),
    };
    let cx = Ctx { st, today, now, scope };
    Ok(match user.role {
        Role::Owner | Role::Admin => Dashboard::Admin(Box::new(admin(&cx, user.role == Role::Owner).await?)),
        Role::Manager => Dashboard::Manager(Box::new(manager(&cx).await?)),
        Role::Teacher => Dashboard::Teacher(Box::new(teacher(&cx, user.id).await?)),
        Role::Student => Dashboard::Student(Box::new(student(&cx, user.id).await?)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_and_deltas() {
        assert_eq!(rate(0, 0), None, "ma'lumot yo'q — 0% emas");
        assert_eq!(rate(1, 3), Some(33.3));
        assert_eq!(rate(2, 3), Some(66.7));
        assert_eq!(rate(5, 5), Some(100.0));
        assert_eq!(delta(Some(80.0), Some(75.5)), Some(4.5));
        assert_eq!(delta(Some(70.0), Some(75.0)), Some(-5.0));
        assert_eq!(delta(Some(70.0), None), None);
    }

    #[test]
    fn weeks_start_on_monday() {
        let d = |s: &str| s.parse::<NaiveDate>().unwrap();
        assert_eq!(week_start(d("2026-12-17")), d("2026-12-14")); // payshanba
        assert_eq!(week_start(d("2026-12-14")), d("2026-12-14")); // dushanba
        assert_eq!(week_start(d("2026-12-20")), d("2026-12-14")); // yakshanba
        assert_eq!(week_start(d("2027-01-01")), d("2026-12-28")); // yil chegarasi
    }

    #[test]
    fn tashkent_day_starts_at_19_utc() {
        let d = "2026-12-14".parse::<NaiveDate>().unwrap();
        let t = day_start_utc(d, chrono_tz::Asia::Tashkent);
        assert_eq!(t.to_rfc3339(), "2026-12-13T19:00:00+00:00");
    }

    #[test]
    fn at_risk_rule() {
        assert!(is_at_risk(3, 3, 3), "3 ta ketma-ket");
        assert!(!is_at_risk(2, 2, 3), "2 ta ketma-ket, darslar kam");
        assert!(is_at_risk(0, 2, 8), "25% aniq");
        assert!(!is_at_risk(1, 1, 8), "12.5%");
        assert!(!is_at_risk(1, 1, 3), "33%, lekin 4 tadan kam dars");
        assert!(is_at_risk(1, 1, 4), "25%, 4 ta dars");
    }
}

/// Haqiqiy bazada: ko'lam (scope), xavf qoidasi, haftalik solishtirish, yo'qlamasiz darslar
#[cfg(test)]
mod db_tests {
    use sqlx::PgPool;

    use super::*;
    use crate::test_support as ts;

    struct Fixture {
        st: AppState,
        admin: AuthUser,
        m1: AuthUser,
        m2: AuthUser,
        t1: AuthUser,
        g1: Uuid,
        s1: Uuid,
        s2: Uuid,
    }

    fn day(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    async fn lesson(db: &PgPool, g: Uuid, t: Uuid, no: i32, date: &str) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO lessons (group_id, lesson_no, date, start_time, end_time, teacher_id)
             VALUES ($1, $2, $3, '10:00', '12:00', $4) RETURNING id",
        )
        .bind(g)
        .bind(no)
        .bind(day(date))
        .bind(t)
        .fetch_one(db)
        .await
        .unwrap()
    }

    async fn mark(db: &PgPool, lesson: Uuid, student: Uuid, status: &str, by: Uuid) {
        sqlx::query("INSERT INTO attendance (lesson_id, student_id, status, marked_by) VALUES ($1,$2,$3,$4)")
            .bind(lesson)
            .bind(student)
            .bind(status)
            .bind(by)
            .execute(db)
            .await
            .unwrap();
    }

    async fn enroll(db: &PgPool, g: Uuid, s: Uuid) {
        sqlx::query("INSERT INTO enrollments (group_id, student_id) VALUES ($1, $2)")
            .bind(g)
            .bind(s)
            .execute(db)
            .await
            .unwrap();
    }

    /// m1 ning g1 guruhi (o'qituvchi t1, s1 va s2), m2 ning g2 guruhi (o'quvchisiz), m2 ning g3 si 3 kundan keyin boshlanadi
    async fn fixture(db: PgPool) -> Fixture {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let tn = Some(admin.id);
        let m1 = ts::person_in(&db, Role::Manager, "men_a", tn).await;
        let m2 = ts::person_in(&db, Role::Manager, "men_b", tn).await;
        let t1 = ts::person_in(&db, Role::Teacher, "teach_a", tn).await;
        let s1 = ts::person_in(&db, Role::Student, "stud_a", tn).await.id;
        let s2 = ts::person_in(&db, Role::Student, "stud_b", tn).await.id;
        let c = ts::course(&db).await;
        let g1 = ts::group(&db, c, t1.id, m1.id, "active", day("2026-11-02"), 10).await;
        let g2 = ts::group(&db, c, t1.id, m2.id, "active", day("2026-11-02"), 10).await;
        let _g3 = ts::group(&db, c, t1.id, m2.id, "draft", day("2026-12-20"), 2).await;
        enroll(&db, g1, s1).await;
        enroll(&db, g1, s2).await;
        // s1: oxirgi 3 dars kelmadi (xavf); s2: hammasiga keldi.
        // Bu hafta (14–17 dek): 14 va 16; o'tgan hafta: 7 va 9.
        let dates = ["2026-12-02", "2026-12-07", "2026-12-09", "2026-12-14", "2026-12-16"];
        for (i, d) in dates.iter().enumerate() {
            let l = lesson(&db, g1, t1.id, i as i32 + 1, d).await;
            mark(&db, l, s1, if i >= 2 { "absent" } else { "present" }, t1.id).await;
            mark(&db, l, s2, "present", t1.id).await;
        }
        // Bugungi (17-dek) darslar: g1 — 10:00–12:00 (yo'qlamasiz), g2 — o'quvchisiz
        lesson(&db, g1, t1.id, 6, "2026-12-17").await;
        lesson(&db, g2, t1.id, 1, "2026-12-17").await;
        // Yangi lid: biri m2 ga biriktirilgan, biri hech kimga
        sqlx::query(
            "INSERT INTO leads (full_name, phone, source, assigned_manager_id) VALUES
             ('Lid A', '+998901110001', 'landing', NULL), ('Lid B', '+998901110002', 'chatbot', $1)",
        )
        .bind(m2.id)
        .execute(&db)
        .await
        .unwrap();
        Fixture { st, admin, m1, m2, t1, g1, s1, s2 }
    }

    const NOON: NaiveTime = NaiveTime::from_hms_opt(13, 0, 0).unwrap();

    #[sqlx::test(migrations = "../../migrations")]
    async fn admin_sees_everything(db: PgPool) {
        let f = fixture(db).await;
        let Dashboard::Admin(d) = build(&f.st, &f.admin, day("2026-12-17"), NOON).await.unwrap() else {
            panic!("admin dashboard kutilgan")
        };
        assert_eq!(d.kpi.active_groups, 2);
        assert_eq!(d.kpi.active_students, 2);
        assert_eq!(d.kpi.managers, 2);
        assert_eq!(d.kpi.lessons_today, 2);
        // Bu hafta: s1 0/2, s2 2/2 → 50%; o'tgan hafta: s1 1/2 (7-dek keldi, 9-dek kelmadi), s2 2/2 → 75%
        let w = &d.kpi.attendance_week;
        assert_eq!((w.current.attended, w.current.marked), (2, 4));
        assert_eq!((w.previous.attended, w.previous.marked), (3, 4));
        assert_eq!(w.current.rate, Some(50.0));
        assert_eq!(w.delta, Some(-25.0));
        // Xavf: faqat s1 (3 ta ketma-ket)
        assert_eq!(d.at_risk.len(), 1);
        assert_eq!(d.at_risk[0].student_id, f.s1);
        assert_eq!(d.at_risk[0].streak, 3);
        // 13:00 da g1 ning 10–12 darsi tugagan, yo'qlamasi yo'q; g2 o'quvchisiz — hisobga olinmaydi
        assert_eq!(d.overdue.total, 1);
        assert_eq!(d.overdue.items[0].group_id, f.g1);
        assert_eq!(d.new_leads.total, 2);
        assert_eq!(d.starting_groups.len(), 1, "g3: 3 kundan keyin, 0/2 joy");
        assert_eq!(d.attendance_30d.len(), 30, "har kun uchun nuqta");
        assert_eq!(d.attendance_30d.last().unwrap().date, day("2026-12-17"));
        assert!(d.kpi.students_without_group == 0 && d.ungrouped.is_empty());
        assert!(!d.system.telegram_enabled);
        assert_eq!(d.kpi.admins, None, "admin adminlar sonini ko'rmaydi");
        let _ = f.s2;
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn owner_sees_admin_counts(db: PgPool) {
        let f = fixture(db.clone()).await;
        let off = ts::person(&db, Role::Admin, "adm_off").await;
        let gone = ts::person(&db, Role::Admin, "adm_gone").await;
        sqlx::query("UPDATE persons SET status = 'inactive' WHERE id = $1").bind(off.id).execute(&db).await.unwrap();
        sqlx::query("UPDATE persons SET status = 'inactive', deleted_at = now() WHERE id = $1")
            .bind(gone.id)
            .execute(&db)
            .await
            .unwrap();
        let existing: Option<Uuid> = sqlx::query_scalar("SELECT id FROM persons WHERE role = 'owner' AND deleted_at IS NULL")
            .fetch_optional(&db)
            .await
            .unwrap();
        let owner = match existing {
            Some(id) => AuthUser { id, role: Role::Owner, tenant: None, sid: Uuid::nil() },
            None => ts::person(&db, Role::Owner, "own_a").await,
        };
        let Dashboard::Admin(d) = build(&f.st, &owner, day("2026-12-17"), NOON).await.unwrap() else {
            panic!()
        };
        // adm (faol) + adm_off (nofaol); o'chirilgani hisobga olinmaydi
        assert_eq!(d.kpi.admins, Some(ActiveTotal { active: 1, total: 2 }));
        let _ = f.admin;
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn manager_sees_only_own_groups_and_leads(db: PgPool) {
        let f = fixture(db).await;
        let Dashboard::Manager(d) = build(&f.st, &f.m1, day("2026-12-17"), NOON).await.unwrap() else {
            panic!()
        };
        assert_eq!((d.active_groups, d.active_students), (1, 2));
        assert_eq!(d.today_lessons.len(), 1);
        assert_eq!(d.at_risk.len(), 1);
        assert!(d.starting_groups.is_empty(), "g3 — m2 niki");
        assert_eq!(d.new_leads.total, 1, "faqat biriktirilmagan lid");

        let Dashboard::Manager(d) = build(&f.st, &f.m2, day("2026-12-17"), NOON).await.unwrap() else {
            panic!()
        };
        assert!(d.at_risk.is_empty());
        assert_eq!(d.overdue.total, 0);
        assert_eq!(d.starting_groups.len(), 1);
        assert_eq!(d.new_leads.total, 2);
        assert_eq!(d.attendance_week.current.rate, None, "ma'lumot yo'q");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn teacher_and_student_views(db: PgPool) {
        let f = fixture(db).await;
        // 11:00 da dars hali tugamagan — yo'qlamasiz deb hisoblanmaydi
        let eleven = NaiveTime::from_hms_opt(11, 0, 0).unwrap();
        let Dashboard::Teacher(d) = build(&f.st, &f.t1, day("2026-12-17"), eleven).await.unwrap() else {
            panic!()
        };
        assert_eq!(d.today_lessons.len(), 2);
        assert!(d.today_lessons.iter().all(|l| !l.attendance_taken));
        assert_eq!(d.overdue.total, 0);
        let g1 = d.groups.iter().find(|g| g.id == f.g1).unwrap();
        assert_eq!((g1.attended, g1.marked), (7, 10));
        assert_eq!(g1.rate, Some(70.0));

        let s1 = AuthUser { id: f.s1, role: Role::Student, tenant: None, sid: Uuid::nil() };
        let Dashboard::Student(d) = build(&f.st, &s1, day("2026-12-17"), eleven).await.unwrap() else {
            panic!()
        };
        assert_eq!(d.next_lessons.len(), 1, "bugungi dars hali tugamagan");
        assert_eq!(d.attendance_all.rate, Some(40.0));
        assert_eq!(d.absent_all, 3);
        assert_eq!(d.groups.len(), 1);
        let _ = f.m2;
    }
}
