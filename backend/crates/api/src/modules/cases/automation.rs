//! Fon ishlari (foydalanuvchisiz): davomat skaneri va ota-ona javoblarini tahlil qilish.

use uuid::Uuid;

use crate::{
    domain::messages::{CaseMessage, case_thanks_text},
    error::{AppError, AppResult},
    i18n::Lang,
    state::AppState,
};

use super::{
    Analysis,
    repo::{self, CandidateFilter, CaseCtx},
    writer,
};

/// Necha ketma-ket qoldirilgan dars case ochadi
const STREAK_MIN: i64 = 2;
/// Faqat shu muddatdagi darslar hisobga olinadi
const LOOKBACK_DAYS: i64 = 21;
/// Yopilgan/rad etilgan case'dan keyin shu kun ichida qayta ochilmaydi
const COOLDOWN_DAYS: i32 = 7;
/// Bir skanerda ochiladigan case'lar chegarasi (LLM sarfi)
const MAX_NEW_PER_SCAN: i64 = 25;
const QUIET_SECS: f64 = 60.0;

/// Yangi case'larni ochadi (matnni yozib "tasdiq kutmoqda" holatiga qo'yadi). Qaytadi: ochilganlar soni.
pub async fn scan(st: &AppState, tenant: Option<Uuid>) -> anyhow::Result<usize> {
    let filter = CandidateFilter {
        since: st.today() - chrono::Duration::days(LOOKBACK_DAYS),
        streak_min: STREAK_MIN,
        tenant,
        cooldown_days: COOLDOWN_DAYS,
        limit: MAX_NEW_PER_SCAN,
    };
    let mut opened = 0;
    for c in repo::candidates(&st.db, filter).await? {
        let lang = Lang::parse(&c.language).unwrap_or_default();
        let message = CaseMessage {
            lang,
            parent_name: &c.parent_name,
            student_name: &c.student_name,
            course_name: &c.course_name,
            absent_count: c.streak,
            center_name: st.cfg.center_name(lang),
        };
        let (text, ai_written) = writer::draft_message(st, &message).await;
        opened += usize::from(repo::insert(&st.db, &c, lang, &text, ai_written).await?);
    }
    if opened > 0 {
        tracing::info!(opened, "davomat case'lari ochildi");
    }
    Ok(opened)
}

/// Javobni tahlil qilib "javobni ko'rib chiqish" holatiga o'tkazadi. `None` — ish allaqachon boshqa holatda.
pub(super) async fn apply_reply(st: &AppState, c: &CaseCtx, id: Uuid, text: &str) -> AppResult<Option<Analysis>> {
    let a = writer::analyse_reply(st, c, text).await;
    let suggested = a.reply.clone().unwrap_or_else(|| {
        case_thanks_text(c.lang(), &c.parent_name, &c.student_name, st.cfg.center_name(c.lang()))
    });
    let saved = repo::save_reply(&st.db, id, text, &a, &suggested).await?;
    Ok(saved.then_some(a))
}

/// Notifier Telegram'dan yozib qo'ygan javoblarni tahlil qiladi. Ota-ona bir necha xabar yozishi mumkin,
/// shuning uchun oxirgi xabardan `QUIET_SECS` o'tgach.
pub async fn analyse_pending(st: &AppState) -> AppResult<()> {
    for (id, text) in repo::quiet_replies(&st.db, QUIET_SECS).await? {
        let c = repo::find(&st.db, None, id).await?.ok_or(AppError::NotFound("Case"))?;
        apply_reply(st, &c, id, &text).await?;
    }
    Ok(())
}
