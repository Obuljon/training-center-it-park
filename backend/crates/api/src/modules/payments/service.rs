//! To'lov qoidalari. HTTP handler'lar va agent vositalari faqat shu service orqali ishlaydi.

use std::collections::HashSet;

use chrono::Duration;
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, STAFF},
    domain::messages::{PaymentMessage, payment_text},
    error::{AppError, AppResult},
    modules::audit,
    state::AppState,
};

use super::{
    Billing, Debtor, FeeReq, GRACE_DAYS, PERIOD_DAYS, PayReq, PeriodRow, RemindReq, RemindResult, Sample, VoidReq, allocate,
    repo::{self, DebtRow, NewPayment},
};

const MAX_AMOUNT: i64 = 1_000_000_000;
const METHODS: [&str; 3] = ["cash", "card", "transfer"];
/// Bir ota-onaga shuncha kun ichida bir o'quvchi uchun qayta eslatma yuborilmaydi
const REMIND_COOLDOWN_DAYS: i32 = 3;

/// Bitta foydalanuvchi nomidan to'lov amallari. Ruxsat yaratishda tekshiriladi, tenant — har bir amalda.
pub struct PaymentService<'a> {
    st: &'a AppState,
    user: &'a AuthUser,
}

impl<'a> PaymentService<'a> {
    pub fn new(st: &'a AppState, user: &'a AuthUser) -> AppResult<Self> {
        user.require(STAFF)?;
        Ok(Self { st, user })
    }

    pub async fn billing(&self, student: Uuid) -> AppResult<Billing> {
        self.ensure_student(student).await?;
        self.billing_of(student).await
    }

    pub async fn set_fee(&self, group: Uuid, student: Uuid, req: FeeReq) -> AppResult<()> {
        crate::tenant::ensure_group(self.st, self.user, group).await?;
        self.ensure_student(student).await?;
        let fee = req.monthly_fee.filter(|f| *f != 0);
        if let Some(f) = fee
            && !(1..=MAX_AMOUNT).contains(&f)
        {
            return Err(AppError::bad("Oylik summa noto'g'ri"));
        }
        let today = self.st.today();
        if let Some(d) = req.billing_start
            && d > today + Duration::days(PERIOD_DAYS)
        {
            return Err(AppError::bad("To'lov boshlanadigan sana juda uzoq kelajakda"));
        }
        let mut tx = self.st.db.begin().await?;
        let (enrollment, _, start) = repo::lock_enrollment(&mut *tx, group, student)
            .await?
            .filter(|(_, status, _)| status == "active" || status == "frozen")
            .ok_or_else(|| AppError::Conflict("O'quvchi bu guruhda emas".into()))?;
        // Narx olib tashlansa davr bog'lanishi bekor; qayta qo'yilganda yangi davr boshlanadi (o'tib ketgan oylar yozilmaydi)
        let new_start = fee.map(|_| start.or(req.billing_start).unwrap_or(today));
        repo::update_fee(&mut *tx, enrollment, fee, new_start).await?;
        audit::log(
            &mut *tx,
            self.user.id,
            "set_fee",
            "student",
            student,
            json!({ "group": group, "monthly_fee": fee, "billing_start": new_start }),
        )
        .await;
        tx.commit().await?;
        repo::accrue(&self.st.db, today, Some(student)).await?;
        Ok(())
    }

    pub async fn pay(&self, student: Uuid, req: PayReq) -> AppResult<Billing> {
        self.ensure_student(student).await?;
        if !(1..=MAX_AMOUNT).contains(&req.amount) {
            return Err(AppError::bad("To'lov summasi noto'g'ri"));
        }
        if !METHODS.contains(&req.method.as_str()) {
            return Err(AppError::bad("To'lov usuli noto'g'ri"));
        }
        let today = self.st.today();
        let paid_at = req.paid_at.unwrap_or(today);
        if paid_at > today {
            return Err(AppError::bad("To'lov sanasi kelajakda bo'lishi mumkin emas"));
        }
        let note = req.note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        if note.as_ref().is_some_and(|n| n.chars().count() > 300) {
            return Err(AppError::bad("Izoh juda uzun"));
        }
        let payment = repo::insert_payment(
            &self.st.db,
            NewPayment { student, amount: req.amount, paid_at, method: &req.method, note: note.as_deref(), created_by: self.user.id },
        )
        .await?;
        audit::log(
            &self.st.db,
            self.user.id,
            "payment",
            "student",
            student,
            json!({ "payment": payment, "amount": req.amount, "method": req.method, "paid_at": paid_at }),
        )
        .await;
        let billing = self.billing_of(student).await?;
        // Qarz yopilgan bo'lsa, hali yuborilmagan eslatmalar ketmasin
        if billing.balance.overdue == 0 {
            repo::cancel_pending_reminders(&self.st.db, student).await?;
        }
        Ok(billing)
    }

    pub async fn void(&self, payment: Uuid, req: VoidReq) -> AppResult<Billing> {
        let reason = req.reason.trim();
        if reason.is_empty() || reason.chars().count() > 200 {
            return Err(AppError::bad("Bekor qilish sababini yozing (200 belgigacha)"));
        }
        let student = repo::payment_student(&self.st.db, payment).await?.ok_or(AppError::NotFound("To'lov"))?;
        self.ensure_student(student).await?;
        if !repo::void_payment(&self.st.db, payment, self.user.id, reason).await? {
            return Err(AppError::Conflict("To'lov allaqachon bekor qilingan".into()));
        }
        audit::log(&self.st.db, self.user.id, "payment_void", "student", student, json!({ "payment": payment, "reason": reason })).await;
        self.billing_of(student).await
    }

    /// Muddati o'tgan qarzi bor o'quvchilar (eng ko'p qarzdan boshlab). Hisoblar avval yoziladi.
    pub async fn debtors(&self) -> AppResult<Vec<Debtor>> {
        let today = self.st.today();
        repo::accrue(&self.st.db, today, None).await?;
        let rows = repo::debt_rows(&self.st.db, self.user.scope()).await?;
        let mut out: Vec<Debtor> = rows.chunk_by(|a, b| a.student_id == b.student_id).filter_map(|c| debtor(c, today)).collect();
        out.sort_by(|a, b| b.overdue.cmp(&a.overdue).then(a.full_name.cmp(&b.full_name)));
        Ok(out)
    }

    /// Muddati o'tgan o'quvchilarning ota-onalariga eslatma. `confirm: false` — faqat ko'rib chiqish.
    pub async fn remind(&self, req: RemindReq) -> AppResult<RemindResult> {
        let mut debtors = self.debtors().await?;
        if let Some(ids) = req.student_ids.as_ref().filter(|v| !v.is_empty()) {
            debtors.retain(|d| ids.contains(&d.student_id));
        }
        let ids: Vec<Uuid> = debtors.iter().map(|d| d.student_id).collect();
        let parents = repo::parents_of(&self.st.db, &ids, REMIND_COOLDOWN_DAYS).await?;

        let mut tx = self.st.db.begin().await?;
        let (mut messages, mut skipped_recent) = (0usize, 0usize);
        let mut students = HashSet::new();
        let mut with_parent = HashSet::new();
        let mut sample: Vec<Sample> = Vec::new();
        for parent in &parents {
            with_parent.insert(parent.student_id);
            if parent.recent {
                skipped_recent += 1;
                continue;
            }
            let d = debtors.iter().find(|d| d.student_id == parent.student_id).expect("qarzdor ro'yxatda");
            let text = payment_text(&PaymentMessage {
                lang: parent.language,
                parent_name: &parent.full_name,
                student_name: &d.full_name,
                amount: d.overdue,
                center_name: self.st.cfg.center_name(parent.language),
            });
            if !sample.iter().any(|x| x.lang == parent.language.code()) {
                sample.push(Sample {
                    lang: parent.language.code().to_string(),
                    student_name: d.full_name.clone(),
                    text: text.clone(),
                });
            }
            if req.confirm {
                repo::queue_reminder(&mut *tx, parent, &text).await?;
            }
            messages += 1;
            students.insert(parent.student_id);
        }
        if req.confirm && messages > 0 {
            audit::log(
                &mut *tx,
                self.user.id,
                "payment_remind",
                "payments",
                self.user.id,
                json!({ "students": students.len(), "messages": messages }),
            )
            .await;
        }
        tx.commit().await?;
        Ok(RemindResult {
            confirmed: req.confirm,
            students: students.len(),
            messages,
            skipped_no_parent: ids.iter().filter(|i| !with_parent.contains(i)).count(),
            skipped_recent,
            cooldown_days: REMIND_COOLDOWN_DAYS,
            telegram_enabled: self.st.cfg.telegram_enabled,
            sample,
        })
    }

    async fn ensure_student(&self, id: Uuid) -> AppResult<()> {
        crate::tenant::ensure_person(self.st, self.user, id).await?;
        if !repo::is_student(&self.st.db, id).await? {
            return Err(AppError::NotFound("O'quvchi"));
        }
        Ok(())
    }

    async fn billing_of(&self, student: Uuid) -> AppResult<Billing> {
        let db = &self.st.db;
        let today = self.st.today();
        repo::accrue(db, today, Some(student)).await?;
        let (periods, balance) = allocate(repo::periods_of(db, student).await?, repo::paid_total(db, student).await?, today);
        Ok(Billing {
            balance,
            grace_days: GRACE_DAYS,
            period_days: PERIOD_DAYS,
            fees: repo::fees_of(db, student).await?,
            periods,
            payments: repo::payments_of(db, student).await?,
        })
    }
}

/// Bitta o'quvchining hisoblaridan qarzdor yozuvi; muddati o'tgan qarz bo'lmasa — `None`
fn debtor(rows: &[DebtRow], today: chrono::NaiveDate) -> Option<Debtor> {
    let first = rows.first()?;
    let periods: Vec<PeriodRow> = rows.iter().map(|r| r.period.clone()).collect();
    let (list, balance) = allocate(periods, first.paid, today);
    if balance.overdue == 0 {
        return None;
    }
    let mut groups: Vec<String> = list.iter().filter(|p| p.overdue).map(|p| p.row.group_name.clone()).collect();
    groups.sort();
    groups.dedup();
    Some(Debtor {
        student_id: first.student_id,
        full_name: first.full_name.clone(),
        phone: first.phone.clone(),
        debt: balance.debt,
        overdue: balance.overdue,
        days_overdue: balance.days_overdue,
        groups,
    })
}
