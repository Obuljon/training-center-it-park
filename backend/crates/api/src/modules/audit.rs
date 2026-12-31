use serde_json::Value;
use sqlx::PgExecutor;
use uuid::Uuid;

/// Muhim o'zgarishlarni audit_log'ga yozadi. Xato bo'lsa asosiy amalni to'xtatmaydi.
pub async fn log<'e>(
    db: impl PgExecutor<'e>,
    actor: Uuid,
    action: &str,
    entity: &str,
    entity_id: impl ToString,
    payload: Value,
) {
    let res =
        sqlx::query("INSERT INTO audit_log (actor_id, action, entity, entity_id, payload) VALUES ($1,$2,$3,$4,$5)")
            .bind(actor)
            .bind(action)
            .bind(entity)
            .bind(entity_id.to_string())
            .bind(payload)
            .execute(db)
            .await;
    if let Err(e) = res {
        tracing::warn!(error = ?e, "audit log yozilmadi");
    }
}
