use super::*;

// ───────────────────────── REST: bilet, suhbatlar, bildirishnomalar ─────────────────────────

/// POST /agent/ticket
pub async fn ticket(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Value>> {
    user.require(AGENT_ROLES)?;
    Ok(Json(json!({ "ticket": st.agent.issue(user) })))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ConversationRow {
    pub id: Uuid,
    pub title: String,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize)]
pub struct ConvQuery {
    pub(super) agent: Uuid,
}

/// GET /agent/conversations?agent=… — shu agent bilan o'zining oxirgi suhbatlari
pub async fn conversations(user: AuthUser, State(st): State<AppState>, Query(q): Query<ConvQuery>) -> AppResult<Json<Vec<ConversationRow>>> {
    user.require(AGENT_ROLES)?;
    let rows = sqlx::query_as(
        "SELECT id, title, updated_at FROM agent_conversations WHERE person_id = $1 AND agent_id = $2 ORDER BY updated_at DESC LIMIT 30",
    )
    .bind(user.id)
    .bind(q.agent)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

pub(super) async fn ensure_own(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<()> {
    let ok: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM agent_conversations WHERE id = $1 AND person_id = $2)")
        .bind(id)
        .bind(user.id)
        .fetch_one(&st.db)
        .await?;
    if ok { Ok(()) } else { Err(AppError::NotFound("Suhbat")) }
}

/// GET /agent/conversations/{id} — qadamlar (mijoz tarixni shundan chizadi) va hozirgi holat (ishlayaptimi, nima kutyapti)
pub async fn conversation(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    user.require(AGENT_ROLES)?;
    ensure_own(&st, &user, id).await?;
    let steps: Vec<Value> = sqlx::query_scalar(
        "SELECT step FROM (SELECT id, step FROM agent_messages WHERE conversation_id = $1 ORDER BY id DESC LIMIT 200) t ORDER BY id",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    let agent: Uuid = sqlx::query_scalar("SELECT agent_id FROM agent_conversations WHERE id = $1").bind(id).fetch_one(&st.db).await?;
    let busy = st.agent.runs.lock().unwrap().contains_key(&id);
    let pending = st.agent.pending.lock().unwrap().get(&id).cloned();
    Ok(Json(json!({ "id": id, "agent": agent, "steps": steps, "busy": busy, "pending": pending })))
}

/// DELETE /agent/conversations/{id}
pub async fn remove_conversation(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    user.require(AGENT_ROLES)?;
    ensure_own(&st, &user, id).await?;
    st.agent.runs.lock().unwrap().remove(&id);
    sqlx::query("DELETE FROM agent_conversations WHERE id = $1").bind(id).execute(&st.db).await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct NotificationRow {
    pub id: i64,
    pub agent_id: Uuid,
    pub agent_name: String,
    pub conversation_id: Uuid,
    pub kind: String,
    pub text: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub read: bool,
}

/// GET /agent/notifications — oxirgi 20 ta va o'qilmaganlar soni
pub async fn notifications(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Value>> {
    user.require(AGENT_ROLES)?;
    let items: Vec<NotificationRow> = sqlx::query_as(
        "SELECT n.id, n.agent_id, a.name AS agent_name, n.conversation_id, n.kind, n.text, n.created_at, (n.read_at IS NOT NULL) AS read
         FROM agent_notifications n JOIN agents a ON a.id = n.agent_id
         WHERE n.person_id = $1 ORDER BY n.id DESC LIMIT 20",
    )
    .bind(user.id)
    .fetch_all(&st.db)
    .await?;
    let unread: i64 = sqlx::query_scalar("SELECT count(*) FROM agent_notifications WHERE person_id = $1 AND read_at IS NULL")
        .bind(user.id)
        .fetch_one(&st.db)
        .await?;
    Ok(Json(json!({ "unread": unread, "items": items })))
}

#[derive(Deserialize)]
pub struct ReadReq {
    /// Bo'sh qoldirilsa — hammasi o'qilgan deb belgilanadi
    pub conversation: Option<Uuid>,
    pub id: Option<i64>,
}

/// POST /agent/notifications/read — `id`, `conversation` yoki (ikkalasi ham yo'q) hammasi
pub async fn mark_read(user: AuthUser, State(st): State<AppState>, Json(r): Json<ReadReq>) -> AppResult<Json<Value>> {
    user.require(AGENT_ROLES)?;
    sqlx::query(
        "UPDATE agent_notifications SET read_at = now()
         WHERE person_id = $1 AND read_at IS NULL AND ($2::uuid IS NULL OR conversation_id = $2) AND ($3::bigint IS NULL OR id = $3)",
    )
    .bind(user.id)
    .bind(r.conversation)
    .bind(r.id)
    .execute(&st.db)
    .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Bildirishnoma yozadi va ochiq oynalarga yuboradi. `done`/`failed` eskilari almashtiriladi (suhbatda bittadan ortiq to'planmasin).
pub(super) async fn notify(st: &AppState, user: Uuid, agent: Uuid, conv: Uuid, kind: &str, text: &str) {
    if matches!(kind, "done" | "failed") {
        let _ = sqlx::query(
            "UPDATE agent_notifications SET read_at = now() WHERE conversation_id = $1 AND kind IN ('done', 'failed') AND read_at IS NULL",
        )
        .bind(conv)
        .execute(&st.db)
        .await;
    }
    let id: Result<i64, _> = sqlx::query_scalar(
        "INSERT INTO agent_notifications (person_id, agent_id, conversation_id, kind, text) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(user)
    .bind(agent)
    .bind(conv)
    .bind(kind)
    .bind(text)
    .fetch_one(&st.db)
    .await;
    match id {
        Ok(id) => st.agent.publish(
            user,
            json!({ "type": "notification", "id": id, "kind": kind, "text": text, "conversation": conv, "agent": agent }),
        ),
        Err(e) => tracing::warn!(error = ?e, "bildirishnoma yozilmadi"),
    }
}

/// Javob berilgan savol/tasdiq bildirishnomalari o'qilgan hisoblanadi
pub(super) async fn resolve_prompts(st: &AppState, conv: Uuid) {
    let _ = sqlx::query("UPDATE agent_notifications SET read_at = now() WHERE conversation_id = $1 AND kind IN ('ask', 'confirm') AND read_at IS NULL")
        .bind(conv)
        .execute(&st.db)
        .await;
}
