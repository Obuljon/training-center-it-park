use super::*;
use super::tools;

// ───────────────────────── Agentlar (CRUD) ─────────────────────────

pub(super) const AGENT_ROLES: &[Role] = &[Role::Owner, Role::Admin, Role::Manager];

#[derive(Debug, Clone, sqlx::FromRow)]
pub(super) struct AgentRow {
    pub(super) id: Uuid,
    pub(super) name: String,
    pub(super) instructions: String,
    pub(super) api_key_id: Option<Uuid>,
    pub(super) tools: Vec<String>,
}

#[derive(Serialize)]
pub struct AgentOut {
    pub id: Uuid,
    pub name: String,
    pub instructions: String,
    pub api_key_id: Option<Uuid>,
    pub tools: Vec<String>,
    /// Kalit bor va agentni qo'llaydi
    pub ready: bool,
    /// Kalit bor, lekin provayderi/manzili agent uchun mos emas
    pub unsupported: bool,
    /// Qaysi kalit ishlaydi (ko'rsatish uchun)
    pub key_label: Option<String>,
    /// Navbatda ishlaydigan kalitlar soni
    pub key_count: usize,
}

/// Ixtiyoriy vositalar (ask_user doim bor)
/// Agent ishlata oladigan kalitlar: markazning hamma kaliti navbat bilan; agentda kalit tanlangan bo'lsa u birinchi,
/// qolganlari zaxira
pub(super) async fn agent_llms(st: &AppState, scope: Option<Uuid>, a: &AgentRow) -> Vec<llm_keys::ChatLlm> {
    let mut keys = llm_pool::candidates(st, scope, a.api_key_id).await;
    keys.retain(|c| llm::agent_url(c.provider, c.endpoint.as_deref(), &c.model).is_some());
    keys
}

pub(super) async fn agent_out(st: &AppState, user: &AuthUser, a: AgentRow) -> AgentOut {
    // Faqat ko'rsatish uchun: navbat (cursor) surilmaydi
    let mut all = llm_keys::scope_llms(st, user.scope()).await;
    if all.is_empty() {
        all.extend(llm_keys::chat_llm(st).await);
    }
    let total = all.len();
    all.retain(|c| llm::agent_url(c.provider, c.endpoint.as_deref(), &c.model).is_some());
    let chosen = all.iter().find(|c| c.id == a.api_key_id).or(all.first());
    AgentOut {
        id: a.id,
        ready: !all.is_empty(),
        unsupported: total > 0 && all.is_empty(),
        key_label: chosen.map(|c| c.label.clone()),
        key_count: all.len(),
        name: a.name,
        instructions: a.instructions,
        api_key_id: a.api_key_id,
        tools: a.tools,
    }
}

pub(super) const AGENT_COLS: &str = "id, name, instructions, api_key_id, tools";

pub(super) async fn load_agent(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<AgentRow> {
    sqlx::query_as(&format!("SELECT {AGENT_COLS} FROM agents WHERE id = $1 AND person_id = $2"))
        .bind(id)
        .bind(user.id)
        .fetch_optional(&st.db)
        .await?
        .ok_or(AppError::NotFound("Agent"))
}

/// Tayyor agentning vositalari; bo'sh ro'yxat — hammasi
fn preset_tools(tools: &[&str]) -> Vec<String> {
    let tools = if tools.is_empty() { tools::names() } else { tools.to_vec() };
    tools.into_iter().map(String::from).collect()
}

/// GET /agents — agentlar (birinchi marta bo'sh bo'lsa tayyor agentlar yaratiladi)
pub async fn agents(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<AgentOut>>> {
    user.require(AGENT_ROLES)?;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM agents WHERE person_id = $1").bind(user.id).fetch_one(&st.db).await?;
    if n == 0 {
        for (i, (name, instr, tools)) in PRESETS.iter().enumerate() {
            sqlx::query("INSERT INTO agents (person_id, name, instructions, tools, position) VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING")
                .bind(user.id)
                .bind(name)
                .bind(instr)
                .bind(preset_tools(tools))
                .bind(i as i32)
                .execute(&st.db)
                .await?;
        }
    }
    let rows: Vec<AgentRow> =
        sqlx::query_as(&format!("SELECT {AGENT_COLS} FROM agents WHERE person_id = $1 ORDER BY position, created_at")).bind(user.id).fetch_all(&st.db).await?;
    let mut out = Vec::with_capacity(rows.len());
    for a in rows {
        out.push(agent_out(&st, &user, a).await);
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
pub struct AgentIn {
    pub name: String,
    #[serde(default)]
    pub instructions: String,
    pub api_key_id: Option<Uuid>,
    #[serde(default)]
    pub tools: Vec<String>,
}

/// Kiritilgan agent maydonlarini tekshiradi; tozalangan (nom, ko'rsatma, vositalar) qaytaradi
pub(super) async fn check_agent(st: &AppState, user: &AuthUser, r: &AgentIn) -> AppResult<(String, String, Vec<String>)> {
    let name = r.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(AppError::bad("Agent nomi 1–40 belgidan iborat bo'lishi kerak"));
    }
    let instructions = r.instructions.trim().to_string();
    if instructions.chars().count() > 2000 {
        return Err(AppError::bad("Ko'rsatma 2000 belgidan oshmasligi kerak"));
    }
    if r.tools.iter().any(|t| !tools::find(t).is_some()) {
        return Err(AppError::bad("Noma'lum vosita tanlandi"));
    }
    let tools: Vec<String> = tools::names().iter().filter(|t| r.tools.iter().any(|x| x == *t)).map(|t| t.to_string()).collect();
    if let Some(k) = r.api_key_id {
        let ok: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM api_keys WHERE id = $1 AND tenant_id IS NOT DISTINCT FROM $2)")
            .bind(k)
            .bind(user.scope())
            .fetch_one(&st.db)
            .await?;
        if !ok {
            return Err(AppError::bad("Tanlangan API kalit topilmadi"));
        }
    }
    Ok((name, instructions, tools))
}

pub(super) fn name_taken(e: &sqlx::Error) -> bool {
    matches!(e, sqlx::Error::Database(d) if d.is_unique_violation())
}

/// POST /agents
pub async fn create_agent(user: AuthUser, State(st): State<AppState>, Json(r): Json<AgentIn>) -> AppResult<Json<AgentOut>> {
    user.require(AGENT_ROLES)?;
    let (name, instructions, tools) = check_agent(&st, &user, &r).await?;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM agents WHERE person_id = $1").bind(user.id).fetch_one(&st.db).await?;
    if n >= MAX_AGENTS {
        return Err(AppError::bad("Agentlar soni 12 tadan oshmasligi kerak"));
    }
    let row = sqlx::query_as::<_, AgentRow>(&format!(
        "INSERT INTO agents (person_id, name, instructions, api_key_id, tools, position)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING {AGENT_COLS}"
    ))
    .bind(user.id)
    .bind(&name)
    .bind(&instructions)
    .bind(r.api_key_id)
    .bind(&tools)
    .bind(n as i32)
    .fetch_one(&st.db)
    .await
    .map_err(|e| if name_taken(&e) { AppError::Conflict("Bunday nomli agent allaqachon bor".into()) } else { e.into() })?;
    Ok(Json(agent_out(&st, &user, row).await))
}

/// PATCH /agents/{id} — hamma maydon almashtiriladi
pub async fn update_agent(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(r): Json<AgentIn>) -> AppResult<Json<AgentOut>> {
    user.require(AGENT_ROLES)?;
    load_agent(&st, &user, id).await?;
    let (name, instructions, tools) = check_agent(&st, &user, &r).await?;
    let row = sqlx::query_as::<_, AgentRow>(&format!(
        "UPDATE agents SET name = $3, instructions = $4, api_key_id = $5, tools = $6 WHERE id = $1 AND person_id = $2 RETURNING {AGENT_COLS}"
    ))
    .bind(id)
    .bind(user.id)
    .bind(&name)
    .bind(&instructions)
    .bind(r.api_key_id)
    .bind(&tools)
    .fetch_one(&st.db)
    .await
    .map_err(|e| if name_taken(&e) { AppError::Conflict("Bunday nomli agent allaqachon bor".into()) } else { e.into() })?;
    Ok(Json(agent_out(&st, &user, row).await))
}

/// DELETE /agents/{id} — suhbatlari ham o'chadi
pub async fn remove_agent(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    user.require(AGENT_ROLES)?;
    load_agent(&st, &user, id).await?;
    st.agent.runs.lock().unwrap().retain(|_, r| r.agent != id);
    sqlx::query("DELETE FROM agents WHERE id = $1 AND person_id = $2").bind(id).bind(user.id).execute(&st.db).await?;
    Ok(Json(json!({ "ok": true })))
}


/// Birinchi marta ochilganda beriladigan tayyor agentlar: (nom, ko'rsatma, vositalar)
pub(super) const PRESETS: &[(&str, &str, &[&str])] = &[
    (
        "Umumiy yordamchi",
        "Markazning har qanday savoliga javob ber: o'quvchilar, guruhlar, qarzdorlar, arizalar va umumiy ko'rsatkichlar.",
        // bo'sh ro'yxat — hamma vosita
        &[],
    ),
    (
        "Moliya",
        "Sen moliya yordamchisisan: qarzdorlar, to'lov holati va to'lov kiritish bilan ishla. Summani har doim aniq so'ra, taxmin qilma.",
        &["get_dashboard", "find_students", "list_debtors", "get_student_billing", "record_payment", "send_debt_reminders"],
    ),
    (
        "Qabul",
        "Sen qabul yordamchisisan: yangi arizalarni ko'rib chiq, mos guruh top va o'quvchini guruhga qo'shishda yordam ber.",
        &["find_students", "list_groups", "list_leads", "enroll_students", "update_lead", "convert_lead"],
    ),
    (
        "Davomat nazoratchisi",
        "Sen davomat nazoratchisisan: yo'qlama ma'lumotini tahlil qilasan, lekin yo'qlamani o'zgartirmaysan. Xavf belgilari: ketma-ket 3 va undan ko'p dars qoldirish, \
         oxirgi 30 kunda kelish ulushi 70% dan past, tez-tez kechikish. Har bir xavfli o'quvchi uchun qarzi bormi (get_student_billing) va ota-onaga xabar ketganmi \
         tekshir, so'ng eng xavflisi tepada qisqa ro'yxat ber (har biriga bir qatorli sabab). Sababli (excused) darslarni qoldirilgan deb hisoblama. \
         Admin so'rasa, ota-onaga yuboriladigan xabar matnini ota-onaning tilida tayyorla: sen uni yubormaysan, admin o'zi ishlatadi.",
        &["get_dashboard", "find_students", "list_groups", "get_attendance_summary", "get_student_attendance", "get_student_billing", "list_cases", "send_case_message"],
    ),
];
