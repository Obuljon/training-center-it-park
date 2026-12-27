use super::*;

// ───────────────────────── Saqlash formati ─────────────────────────

pub(super) fn step_to_json(s: &Step) -> Value {
    match s {
        Step::User(t) => json!({ "t": "user", "text": t }),
        Step::Assistant { text, calls } => json!({
            "t": "assistant", "text": text,
            "calls": calls.iter().map(|c| json!({ "id": c.id, "name": c.name, "args": c.args, "extra": c.extra })).collect::<Vec<_>>(),
        }),
        Step::Tool { call_id, content } => json!({ "t": "tool", "call_id": call_id, "content": content }),
    }
}

pub(super) fn step_from_json(v: &Value) -> Option<Step> {
    match v["t"].as_str()? {
        "user" => Some(Step::User(v["text"].as_str()?.to_string())),
        "assistant" => Some(Step::Assistant {
            text: v["text"].as_str().map(str::to_string),
            calls: v["calls"]
                .as_array()?
                .iter()
                .filter_map(|c| {
                    Some(ToolCall { id: c["id"].as_str()?.into(), name: c["name"].as_str()?.into(), args: c["args"].clone(), extra: c.get("extra").filter(|v| v.is_object()).cloned() })
                })
                .collect(),
        }),
        "tool" => Some(Step::Tool { call_id: v["call_id"].as_str()?.into(), content: v["content"].as_str()?.into() }),
        _ => None,
    }
}

/// Oxirgi qadamlar; tarix foydalanuvchi xabaridan boshlanadi (yetim vosita natijasi bo'lmasin)
pub(super) async fn load_steps(st: &AppState, conv: Uuid) -> Vec<Step> {
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT step FROM (SELECT id, step FROM agent_messages WHERE conversation_id = $1 ORDER BY id DESC LIMIT $2) t ORDER BY id",
    )
    .bind(conv)
    .bind(HISTORY_STEPS)
    .fetch_all(&st.db)
    .await
    .unwrap_or_default();
    let mut steps: Vec<Step> = rows.iter().filter_map(step_from_json).collect();
    let first_user = steps.iter().position(|s| matches!(s, Step::User(_))).unwrap_or(steps.len());
    steps.drain(..first_user);
    steps
}
