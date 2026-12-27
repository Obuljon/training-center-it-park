mod allocation {
    use chrono::NaiveDate;
    use uuid::Uuid;

    use super::super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn row(start: &str, no: i32, amount: i64) -> PeriodRow {
        PeriodRow {
            enrollment_id: Uuid::nil(),
            group_id: Uuid::nil(),
            group_name: "G".into(),
            period_no: no,
            period_start: d(start),
            amount,
        }
    }

    #[test]
    fn partial_payments_roll_into_next_period() {
        // 300 000 / davr: 1-kun 150 000, ertasi 200 000 → 1-davr yopiladi, 50 000 keyingisiga o'tadi
        let rows = vec![row("2026-12-01", 0, 300_000), row("2026-12-31", 1, 300_000)];
        let (p, b) = allocate(rows.clone(), 150_000, d("2026-12-02"));
        assert_eq!((p[0].paid, p[0].due), (150_000, 150_000));
        assert_eq!(b.debt, 450_000);
        let (p, b) = allocate(rows, 350_000, d("2026-12-03"));
        assert_eq!((p[0].paid, p[0].due), (300_000, 0));
        assert_eq!((p[1].paid, p[1].due), (50_000, 250_000));
        assert_eq!((b.charged, b.paid, b.debt, b.advance), (600_000, 350_000, 250_000, 0));
    }

    #[test]
    fn overpayment_is_advance_and_overdue_respects_grace() {
        let rows = vec![row("2026-12-01", 0, 100_000)];
        let (_, b) = allocate(rows.clone(), 250_000, d("2026-12-20"));
        assert_eq!((b.debt, b.overdue, b.advance), (0, 0, 150_000));
        // to'lanmagan: davr boshidan GRACE_DAYS gacha qarz emas, keyin muddati o'tgan
        let (_, b) = allocate(rows.clone(), 0, d("2026-12-03"));
        assert_eq!((b.debt, b.overdue, b.days_overdue), (100_000, 0, 0));
        let (p, b) = allocate(rows, 0, d("2026-12-04"));
        assert!(p[0].overdue);
        assert_eq!((b.overdue, b.days_overdue), (100_000, 3));
    }

    #[test]
    fn oldest_period_is_paid_first_across_groups() {
        let rows = vec![row("2026-12-01", 0, 100_000), row("2026-12-05", 0, 200_000)];
        let (p, _) = allocate(rows, 150_000, d("2026-12-31"));
        assert_eq!((p[0].due, p[1].due), (0, 150_000));
    }
}

mod db_tests {
    use chrono::Duration;
    use uuid::Uuid;

    use super::super::*;
    use crate::state::AppState;
    use crate::{auth::Role, test_support as ts};
    use axum::extract::{Json, Path, State};
    use sqlx::PgPool;

    async fn enroll(db: &PgPool, group: Uuid, student: Uuid) {
        sqlx::query("INSERT INTO enrollments (group_id, student_id) VALUES ($1, $2)")
            .bind(group)
            .bind(student)
            .execute(db)
            .await
            .unwrap();
    }

    fn pay_req(amount: i64, method: &str) -> Json<PayReq> {
        Json(PayReq { amount, method: method.into(), paid_at: None, note: None })
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fee_charges_payments_and_void(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let tenant = admin.tenant.unwrap();
        let teacher = ts::person_in(&db, Role::Teacher, "teacher1", Some(tenant)).await;
        let student = ts::person_in(&db, Role::Student, "student1", Some(tenant)).await;
        let course = ts::course_in(&db, tenant).await;
        let group = ts::group(&db, course, teacher.id, admin.id, "active", st.today(), 10).await;
        enroll(&db, group, student.id).await;
        let sid = student.id;

        // Narx yo'q — hisob yo'q
        let b = billing(admin.clone(), State(st.clone()), Path(sid)).await.unwrap().0;
        assert_eq!(b.balance.charged, 0);
        // Narx qo'yilganda birinchi davr darhol hisoblanadi
        let fee = |f| Json(FeeReq { monthly_fee: Some(f), billing_start: None });
        let _ = set_fee(admin.clone(), State(st.clone()), Path((group, sid)), fee(300_000)).await.unwrap();
        let b = billing(admin.clone(), State(st.clone()), Path(sid)).await.unwrap().0;
        assert_eq!((b.balance.charged, b.balance.debt, b.periods.len()), (300_000, 300_000, 1));
        // Takror hisob yozilmaydi
        assert_eq!(accrue(&db, st.today(), None).await.unwrap(), 0);
        // Qisman to'lov
        let b = pay(admin.clone(), State(st.clone()), Path(sid), pay_req(150_000, "cash")).await.unwrap().0;
        assert_eq!((b.balance.paid, b.balance.debt), (150_000, 150_000));
        // Narx o'zgarsa, yozilgan davrga ta'sir qilmaydi, keyingi davr yangi narxda yoziladi
        let _ = set_fee(admin.clone(), State(st.clone()), Path((group, sid)), fee(500_000)).await.unwrap();
        let b = billing(admin.clone(), State(st.clone()), Path(sid)).await.unwrap().0;
        assert_eq!(b.balance.charged, 300_000);
        accrue(&db, st.today() + Duration::days(PERIOD_DAYS), None).await.unwrap();
        let amounts: Vec<i64> = sqlx::query_scalar("SELECT amount FROM charges WHERE student_id = $1 ORDER BY period_no")
            .bind(sid)
            .fetch_all(&db)
            .await
            .unwrap();
        assert_eq!(amounts, vec![300_000, 500_000]);
        // Bekor qilish: sababsiz mumkin emas; sabab bilan — to'lov hisobga olinmaydi; ikkinchi marta — xato
        let pid = b.payments[0].id;
        let reason = |r: &str| Json(VoidReq { reason: r.into() });
        assert!(void(admin.clone(), State(st.clone()), Path(pid), reason("  ")).await.is_err());
        let b = void(admin.clone(), State(st.clone()), Path(pid), reason("Xato kiritilgan")).await.unwrap().0;
        assert_eq!(b.balance.paid, 0);
        assert!(void(admin.clone(), State(st.clone()), Path(pid), reason("yana")).await.is_err());
        // Noto'g'ri qiymatlar
        for (amount, method) in [(0, "cash"), (-5, "cash"), (10, "bitcoin")] {
            assert!(pay(admin.clone(), State(st.clone()), Path(sid), pay_req(amount, method)).await.is_err());
        }
        let future = Json(PayReq { amount: 1, method: "card".into(), paid_at: Some(st.today() + Duration::days(1)), note: None });
        assert!(pay(admin.clone(), State(st.clone()), Path(sid), future).await.is_err());
        // Narx olib tashlansa hisob to'xtaydi, guruhdan chiqsa ham
        let _ = set_fee(admin.clone(), State(st.clone()), Path((group, sid)), Json(FeeReq { monthly_fee: None, billing_start: None })).await.unwrap();
        assert_eq!(accrue(&db, st.today() + Duration::days(400), None).await.unwrap(), 0);
        let _ = set_fee(admin.clone(), State(st.clone()), Path((group, sid)), fee(100_000)).await.unwrap();
        sqlx::query("UPDATE enrollments SET status = 'left' WHERE group_id = $1").bind(group).execute(&db).await.unwrap();
        assert_eq!(accrue(&db, st.today() + Duration::days(400), None).await.unwrap(), 0);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn roles_and_tenants_are_enforced(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let a1 = ts::person(&db, Role::Admin, "admin1").await;
        let a2 = ts::person(&db, Role::Admin, "admin2").await;
        let manager = ts::person_in(&db, Role::Manager, "manager1", a1.tenant).await;
        let teacher = ts::person_in(&db, Role::Teacher, "teacher1", a1.tenant).await;
        let student = ts::person_in(&db, Role::Student, "student1", a1.tenant).await;
        let sid = student.id;
        // O'qituvchi va o'quvchi ko'ra olmaydi va to'lov qabul qila olmaydi
        assert!(billing(teacher.clone(), State(st.clone()), Path(sid)).await.is_err());
        assert!(billing(student.clone(), State(st.clone()), Path(sid)).await.is_err());
        assert!(pay(teacher.clone(), State(st.clone()), Path(sid), pay_req(1000, "cash")).await.is_err());
        assert!(debtors(teacher.clone(), State(st.clone())).await.is_err());
        // Boshqa admin (boshqa tenant) ko'ra olmaydi
        assert!(billing(a2.clone(), State(st.clone()), Path(sid)).await.is_err());
        assert!(pay(a2.clone(), State(st.clone()), Path(sid), pay_req(1000, "cash")).await.is_err());
        // Admin va menejer ishlay oladi
        assert!(billing(a1.clone(), State(st.clone()), Path(sid)).await.is_ok());
        assert!(pay(manager.clone(), State(st.clone()), Path(sid), pay_req(1000, "transfer")).await.is_ok());
        // O'quvchi bo'lmagan odam uchun to'lov yo'q
        assert!(billing(a1.clone(), State(st.clone()), Path(teacher.id)).await.is_err());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn debtors_list_only_overdue(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let tenant = admin.tenant.unwrap();
        let teacher = ts::person_in(&db, Role::Teacher, "teacher1", Some(tenant)).await;
        let s1 = ts::person_in(&db, Role::Student, "debtor", Some(tenant)).await;
        let s2 = ts::person_in(&db, Role::Student, "payer", Some(tenant)).await;
        let course = ts::course_in(&db, tenant).await;
        let group = ts::group(&db, course, teacher.id, admin.id, "active", st.today(), 10).await;
        let start = st.today() - Duration::days(10);
        for s in [&s1, &s2] {
            sqlx::query("INSERT INTO enrollments (group_id, student_id, monthly_fee, billing_start) VALUES ($1, $2, 200000, $3)")
                .bind(group)
                .bind(s.id)
                .bind(start)
                .execute(&db)
                .await
                .unwrap();
        }
        sqlx::query("INSERT INTO payments (student_id, amount, method, created_by) VALUES ($1, 200000, 'cash', $2)")
            .bind(s2.id)
            .bind(admin.id)
            .execute(&db)
            .await
            .unwrap();
        let list = debtors(admin.clone(), State(st.clone())).await.unwrap().0;
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].student_id, list[0].overdue, list[0].days_overdue), (s1.id, 200_000, 10));
        // Boshqa tenant ko'rmaydi
        let other = ts::person(&db, Role::Admin, "other").await;
        assert!(debtors(other, State(st)).await.unwrap().0.is_empty());
    }

    async fn parent(db: &PgPool, student: Uuid, name: &str, lang: &str, text: bool, voice: bool) {
        sqlx::query(
            "INSERT INTO parent_contacts (student_id, full_name, phone, language, notify_text, notify_voice)
             VALUES ($1, $2, '+998901112233', $3, $4, $5)",
        )
        .bind(student)
        .bind(name)
        .bind(lang)
        .bind(text)
        .bind(voice)
        .execute(db)
        .await
        .unwrap();
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn reminders_preview_confirm_cooldown_and_cancel(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let tenant = admin.tenant.unwrap();
        let teacher = ts::person_in(&db, Role::Teacher, "teacher1", Some(tenant)).await;
        let course = ts::course_in(&db, tenant).await;
        let group = ts::group(&db, course, teacher.id, admin.id, "active", st.today(), 10).await;
        let start = st.today() - Duration::days(10);
        let mut students = Vec::new();
        for login in ["debtor1", "debtor2", "debtor3"] {
            let s = ts::person_in(&db, Role::Student, login, Some(tenant)).await;
            sqlx::query("INSERT INTO enrollments (group_id, student_id, monthly_fee, billing_start) VALUES ($1, $2, 250000, $3)")
                .bind(group)
                .bind(s.id)
                .bind(start)
                .execute(&db)
                .await
                .unwrap();
            students.push(s);
        }
        // 1-qarzdor: ikki tilda ota-ona; 2-qarzdor: ota-onasi yo'q; 3-qarzdor: xabar o'chirilgan ota-ona
        parent(&db, students[0].id, "Ota Uz", "uz", true, true).await;
        parent(&db, students[0].id, "Ota Ru", "ru", true, false).await;
        parent(&db, students[2].id, "Ota Off", "uz", false, false).await;

        let ask = |confirm: bool, ids: Option<Vec<Uuid>>| Json(RemindReq { student_ids: ids, confirm });
        // Ko'rib chiqish: hech narsa yuborilmaydi
        let r = remind(admin.clone(), State(st.clone()), ask(false, None)).await.unwrap().0;
        assert_eq!((r.students, r.messages, r.skipped_no_parent, r.skipped_recent), (1, 2, 2, 0));
        assert_eq!(r.sample.len(), 2);
        assert!(r.sample.iter().any(|s| s.lang == "uz" && s.text.contains("250 000 so'm")));
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM notification_jobs").fetch_one(&db).await.unwrap();
        assert_eq!(n, 0);
        // Tasdiq: ikkita xabar navbatga tushadi (har ota-ona o'z tilida, o'z sozlamasi bilan)
        let r = remind(admin.clone(), State(st.clone()), ask(true, None)).await.unwrap().0;
        assert!(r.confirmed && r.messages == 2);
        let rows: Vec<(String, String, bool, bool, String)> = sqlx::query_as(
            "SELECT kind, language, send_text, send_voice, status FROM notification_jobs ORDER BY language",
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(
            rows,
            vec![
                ("payment_due".to_string(), "ru".to_string(), true, false, "pending".to_string()),
                ("payment_due".to_string(), "uz".to_string(), true, true, "pending".to_string()),
            ]
        );
        // Takror: shu kunlarda qayta yuborilmaydi
        let r = remind(admin.clone(), State(st.clone()), ask(true, None)).await.unwrap().0;
        assert_eq!((r.messages, r.skipped_recent), (0, 2));
        // Tanlangan o'quvchi bilan cheklash
        let r = remind(admin.clone(), State(st.clone()), ask(false, Some(vec![students[1].id]))).await.unwrap().0;
        assert_eq!((r.students, r.messages, r.skipped_no_parent), (0, 0, 1));
        // To'lov qarzni yopsa, kutilayotgan eslatma bekor bo'ladi
        let _ = pay(admin.clone(), State(st.clone()), Path(students[0].id), pay_req(250_000, "cash")).await.unwrap();
        let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM notification_jobs WHERE status = 'pending'")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(pending, 0);
        // Ruxsat: o'qituvchi yubora olmaydi, boshqa tenant o'quvchilarini ko'rmaydi
        assert!(remind(teacher.clone(), State(st.clone()), ask(true, None)).await.is_err());
        let other = ts::person(&db, Role::Admin, "other").await;
        let r = remind(other, State(st.clone()), ask(true, None)).await.unwrap().0;
        assert_eq!((r.students, r.messages), (0, 0));
    }
}
