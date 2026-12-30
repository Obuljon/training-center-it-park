use super::*;

// ───────────────────────── WebSocket ─────────────────────────

#[derive(Deserialize)]
pub struct WsQuery {
    pub(super) ticket: String,
}

/// GET /agent/ws?ticket=…
pub async fn ws(State(st): State<AppState>, Query(q): Query<WsQuery>, up: WebSocketUpgrade) -> AppResult<Response> {
    let user = st.agent.redeem(&q.ticket).ok_or(AppError::Unauthorized)?;
    Ok(up.max_message_size(16 * 1024).on_upgrade(move |sock| session(st, user, sock)))
}

#[derive(Debug)]
pub(super) enum Client {
    Message { agent: Uuid, conversation: Option<Uuid>, text: String },
    Answer { conversation: Uuid, id: String, text: String },
    Approve { conversation: Uuid, id: String, ok: bool },
    Cancel { conversation: Uuid },
}

pub(super) fn parse_client(raw: &str) -> Option<Client> {
    let v: Value = serde_json::from_str(raw).ok()?;
    let s = |k: &str| v[k].as_str().map(str::to_string);
    let u = |k: &str| v[k].as_str().and_then(|x| x.parse::<Uuid>().ok());
    match v["type"].as_str()? {
        "message" => Some(Client::Message { agent: u("agent")?, conversation: u("conversation"), text: s("text")? }),
        "answer" => Some(Client::Answer { conversation: u("conversation")?, id: s("id")?, text: s("text")? }),
        "approve" => Some(Client::Approve { conversation: u("conversation")?, id: s("id")?, ok: v["ok"].as_bool()? }),
        "cancel" => Some(Client::Cancel { conversation: u("conversation")? }),
        _ => None,
    }
}

pub(super) async fn session(st: AppState, user: AuthUser, mut sock: WebSocket) {
    let text = |v: Value| Message::Text(v.to_string().into());
    let mut rx = st.agent.subscribe(user.id);
    if sock.send(text(st.agent.sync_event(user.id))).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            ev = rx.recv() => match ev {
                Ok(v) => if sock.send(text(v)).await.is_err() { break },
                // Oqim ortda qoldi: oyna tarixni qayta yuklaydi (`sync`)
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    if sock.send(text(st.agent.sync_event(user.id))).await.is_err() { break }
                }
                Err(_) => break,
            },
            msg = sock.recv() => match msg {
                Some(Ok(Message::Text(t))) => {
                    if let Some(c) = parse_client(t.as_str()) {
                        on_client(&st, &user, c).await;
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                _ => {}
            },
        }
    }
    let _ = sock.send(Message::Close(None)).await;
}

/// Mijoz xabarini yo'naltiradi: yangi xabar — agentni fonda ishga tushiradi; javob/bekor — ishlayotgan agentga boradi
pub(super) async fn on_client(st: &AppState, user: &AuthUser, c: Client) {
    match c {
        Client::Message { agent, conversation, text } => {
            let err = |code: &str| st.agent.publish(user.id, json!({ "type": "error", "code": code, "agent": agent, "conversation": conversation }));
            let text = text.trim().to_string();
            if text.is_empty() || text.chars().count() > MAX_TEXT {
                return err("bad_message");
            }
            // Hisob o'chirilgan/nofaol bo'lsa yoki token bekor qilingan bo'lsa — rad etiladi
            if !still_active(st, user).await {
                return err("auth");
            }
            let Ok(a) = load_agent(st, user, agent).await else { return err("no_agent") };
            if !st.limits.check(crate::limits::Policy::Heavy, &[&user.id.to_string()]).await {
                return err("rate_limit");
            }
            let keys = agent_llms(st, user.scope(), &a).await;
            if keys.is_empty() {
                return err("llm_key");
            }
            start_turn(st, user, a, conversation, text, Arc::new(RealLlm::new(st.clone(), keys))).await;
        }
        Client::Answer { conversation, .. } | Client::Approve { conversation, .. } | Client::Cancel { conversation } => {
            let inbox = st.agent.runs.lock().unwrap().get(&conversation).filter(|r| r.owner == user.id).map(|r| r.inbox.clone());
            if let Some(inbox) = inbox {
                let answered = !matches!(c, Client::Cancel { .. });
                let _ = inbox.try_send(c);
                if answered {
                    resolve_prompts(st, conversation).await;
                }
            }
        }
    }
}

pub(super) async fn still_active(st: &AppState, user: &AuthUser) -> bool {
    // Qurilma chiqarib yuborilgan bo'lsa ochiq WebSocket ham ishlamaydi
    if !crate::modules::sessions::alive(&st.db, user.sid, user.id).await.unwrap_or(false) {
        return false;
    }
    sqlx::query_scalar::<_, bool>("SELECT status = 'active' FROM persons WHERE id = $1 AND deleted_at IS NULL")
        .bind(user.id)
        .fetch_optional(&st.db)
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
}
