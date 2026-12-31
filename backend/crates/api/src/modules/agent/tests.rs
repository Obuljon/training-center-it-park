use std::collections::VecDeque;

use super::{tools::*, *};
use crate::test_support::{course_in, group, person_in};

/// Oldindan yozilgan javoblar ketma-ketligi; LLM'ga yuborilgan qadamlar yozib boriladi
struct Fake {
    script: Mutex<VecDeque<Result<Turn, &'static str>>>,
    seen: Mutex<Vec<Vec<Step>>>,
}

impl Fake {
    fn new(script: Vec<Result<Turn, &'static str>>) -> Arc<Self> {
        Arc::new(Self { script: Mutex::new(script.into()), seen: Mutex::new(vec![]) })
    }
}

impl AgentLlm for Fake {
    async fn step(&self, _: &str, steps: &[Step], _: &[ToolDef]) -> Result<Turn, &'static str> {
        self.seen.lock().unwrap().push(steps.to_vec());
        self.script.lock().unwrap().pop_front().unwrap_or(Err("llm_other"))
    }
}

fn say(t: &str) -> Result<Turn, &'static str> {
    Ok(Turn { text: Some(t.into()), calls: vec![] })
}

fn call(id: &str, name: &str, args: Value) -> Result<Turn, &'static str> {
    Ok(Turn { text: None, calls: vec![ToolCall { id: id.into(), name: name.into(), args, extra: None }] })
}

struct World {
    st: AppState,
    admin: AuthUser,
    student: Uuid,
    group: Uuid,
    agent: AgentRow,
}

async fn make_agent(db: &sqlx::PgPool, person: Uuid, name: &str, tools: &[&str]) -> AgentRow {
    sqlx::query_as(&format!("INSERT INTO agents (person_id, name, instructions, tools) VALUES ($1, $2, 'Qisqa javob ber', $3) RETURNING {AGENT_COLS}"))
        .bind(person)
        .bind(name)
        .bind(tools.iter().map(|t| t.to_string()).collect::<Vec<_>>())
        .fetch_one(db)
        .await
        .unwrap()
}

async fn world(db: sqlx::PgPool) -> World {
    let st = AppState::for_test(db.clone());
    let admin = person_in(&db, Role::Admin, "agent.admin", None).await;
    let teacher = person_in(&db, Role::Teacher, "agent.teacher", admin.tenant).await;
    let manager = person_in(&db, Role::Manager, "agent.manager", admin.tenant).await;
    let student = person_in(&db, Role::Student, "agent.student", admin.tenant).await;
    let c = course_in(&db, admin.id).await;
    let g = group(&db, c, teacher.id, manager.id, "draft", chrono::NaiveDate::from_ymd_opt(2030, 1, 1).unwrap(), 10).await;
    let agent = make_agent(&db, admin.id, "Umumiy", &names()).await;
    World { st, admin, student: student.id, group: g, agent }
}

/// Foydalanuvchi oqimiga ulangan "oyna": hodisalarni kutadi
struct Win {
    rx: broadcast::Receiver<Value>,
}

impl Win {
    fn open(w: &World) -> Self {
        Self { rx: w.st.agent.subscribe(w.admin.id) }
    }

    /// Berilgan turdagi hodisagacha kutadi (oldingilari ham qaytariladi)
    async fn until(&mut self, ty: &str) -> Vec<Value> {
        let mut got = vec![];
        loop {
            let ev = tokio::time::timeout(Duration::from_secs(10), self.rx.recv()).await.expect("hodisa kelmadi").expect("oqim yopildi");
            let hit = ev["type"] == ty;
            got.push(ev);
            if hit {
                return got;
            }
        }
    }
}

async fn go(w: &World, agent: &AgentRow, conv: Option<Uuid>, text: &str, llm: &Arc<Fake>) {
    start_turn(&w.st, &w.admin, agent.clone(), conv, text.into(), llm.clone()).await;
}

/// Hamma fon ishlari tugaguncha kutadi
async fn idle(w: &World) {
    for _ in 0..100 {
        if w.st.agent.runs.lock().unwrap().is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("agent tugamadi");
}

fn conv_of(ev: &[Value]) -> Uuid {
    ev.iter().find(|e| e["type"] == "conversation").unwrap()["id"].as_str().unwrap().parse().unwrap()
}

async fn reply(w: &World, c: Client) {
    on_client(&w.st, &w.admin, c).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn read_tool_runs_in_background_and_notifies(db: sqlx::PgPool) {
    let w = world(db).await;
    let llm = Fake::new(vec![call("c1", "find_students", json!({ "q": "agent" })), say("Bitta o'quvchi topildi")]);
    let mut win = Win::open(&w);
    go(&w, &w.agent, None, "o'quvchini top", &llm).await;
    let ev = win.until("done").await;
    assert_eq!(ev.iter().map(|e| e["type"].as_str().unwrap()).collect::<Vec<_>>(), ["conversation", "tool", "tool_result", "assistant", "done"]);
    assert!(ev.iter().all(|e| e["agent"] == json!(w.agent.id)), "har hodisada agent id");
    assert_eq!(ev[2]["ok"], true);
    assert!(ev[2]["result"].as_str().unwrap().contains("Test agent.student"));
    let conv = conv_of(&ev);
    // ish tugagach bildirishnoma: yozuv + oqimga hodisa
    let n = win.until("notification").await.pop().unwrap();
    assert_eq!((n["kind"].as_str(), n["text"].as_str()), (Some("done"), Some("Bitta o'quvchi topildi")));
    idle(&w).await;
    // 2-murojaatda LLM vosita natijasini ko'rgan; saqlandi va qayta yuklanadi
    {
        let seen = llm.seen.lock().unwrap();
        assert!(matches!(seen[1].last(), Some(Step::Tool { call_id, content }) if call_id == "c1" && content.contains("agent.student")));
    }
    assert_eq!(load_steps(&w.st, conv).await.len(), 4, "user, assistant(call), tool, assistant");
    // keyingi xabar — o'sha suhbatda, tarix bilan
    let llm2 = Fake::new(vec![say("Yana")]);
    go(&w, &w.agent, Some(conv), "yana", &llm2).await;
    win.until("done").await;
    assert_eq!(llm2.seen.lock().unwrap()[0].len(), 5, "oldingi 4 ta + yangi xabar");
}

#[sqlx::test(migrations = "../../migrations")]
async fn ask_user_pauses_notifies_and_resumes(db: sqlx::PgPool) {
    let w = world(db.clone()).await;
    let llm = Fake::new(vec![call("q1", "ask_user", json!({ "question": "Qaysi guruh?", "choices": ["A", "B"] })), say("Tushundim")]);
    let mut win = Win::open(&w);
    go(&w, &w.agent, None, "o'quvchini qo'sh", &llm).await;
    let ev = win.until("notification").await;
    let ask = ev.iter().find(|e| e["type"] == "ask").unwrap();
    assert_eq!((ask["id"].as_str(), ask["choices"].as_array().unwrap().len()), (Some("q1"), 2));
    let n = ev.last().unwrap();
    assert_eq!((n["kind"].as_str(), n["text"].as_str()), (Some("ask"), Some("Qaysi guruh?")));
    let conv = conv_of(&ev);

    // yangi ochilgan oyna kutayotgan savolni ko'radi (sync) va suhbat holati ham shuni aytadi
    let sync = w.st.agent.sync_event(w.admin.id);
    assert_eq!(sync["runs"][0]["conversation"], json!(conv));
    assert_eq!(sync["runs"][0]["pending"]["type"], "ask");
    let state = conversation(w.admin.clone(), State(w.st.clone()), Path(conv)).await.unwrap().0;
    assert_eq!((state["busy"].as_bool(), state["pending"]["id"].as_str()), (Some(true), Some("q1")));
    let unread = |kind: &'static str| {
        let db = db.clone();
        async move { sqlx::query_scalar::<_, i64>("SELECT count(*) FROM agent_notifications WHERE kind = $1 AND read_at IS NULL").bind(kind).fetch_one(&db).await.unwrap() }
    };
    assert_eq!(unread("ask").await, 1);

    // noto'g'ri id e'tiborsiz, to'g'risi davom ettiradi
    reply(&w, Client::Answer { conversation: conv, id: "boshqa".into(), text: "x".into() }).await;
    reply(&w, Client::Answer { conversation: conv, id: "q1".into(), text: "B guruh".into() }).await;
    win.until("done").await;
    idle(&w).await;
    assert!(matches!(llm.seen.lock().unwrap()[1].last(), Some(Step::Tool { content, .. }) if content == "B guruh"));
    assert_eq!(unread("ask").await, 0, "javob berilgach savol bildirishnomasi o'qilgan");
    assert!(w.st.agent.pending.lock().unwrap().is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn write_tool_needs_approval_and_declining_changes_nothing(db: sqlx::PgPool) {
    let w = world(db).await;
    let pay = json!({ "student_id": w.student, "amount": 150000, "method": "cash" });
    let count = || async { sqlx::query_scalar::<_, i64>("SELECT count(*) FROM payments WHERE student_id = $1").bind(w.student).fetch_one(&w.st.db).await.unwrap() };
    let mut win = Win::open(&w);

    // rad etildi
    let llm = Fake::new(vec![call("p1", "record_payment", pay.clone()), say("Bekor qilindi")]);
    go(&w, &w.agent, None, "150 ming to'lov kirit", &llm).await;
    let ev = win.until("confirm").await;
    let c = ev.last().unwrap();
    assert_eq!((c["tool"].as_str(), c["labels"]["student"].as_str()), (Some("record_payment"), Some("Test agent.student")));
    assert_eq!(count().await, 0, "tasdiqlashgacha yozilmaydi");
    let conv = conv_of(&ev);
    reply(&w, Client::Approve { conversation: conv, id: "p1".into(), ok: false }).await;
    win.until("done").await;
    idle(&w).await;
    assert_eq!(count().await, 0);
    assert!(matches!(llm.seen.lock().unwrap()[1].last(), Some(Step::Tool { content, .. }) if content.contains("declined")));

    // tasdiqlandi
    let llm = Fake::new(vec![call("p2", "record_payment", pay), say("Yozildi")]);
    go(&w, &w.agent, None, "150 ming to'lov kirit", &llm).await;
    let ev = win.until("confirm").await;
    reply(&w, Client::Approve { conversation: conv_of(&ev), id: "p2".into(), ok: true }).await;
    let ev = win.until("done").await;
    assert!(ev.iter().any(|e| e["type"] == "tool_result" && e["ok"] == true));
    idle(&w).await;
    assert_eq!(count().await, 1);
    let audited: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'agent.tool' AND actor_id = $1 AND payload->>'agent' = 'Umumiy'").bind(w.admin.id).fetch_one(&w.st.db).await.unwrap();
    assert_eq!(audited, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn enroll_and_argument_validation(db: sqlx::PgPool) {
    let w = world(db).await;
    let mut win = Win::open(&w);
    // noto'g'ri argument tasdiqlashsiz LLM'ga xato bo'lib qaytadi
    let llm = Fake::new(vec![call("e0", "enroll_students", json!({ "group_id": "yo'q", "student_ids": [] })), say("xato")]);
    go(&w, &w.agent, None, "qo'sh", &llm).await;
    let ev = win.until("done").await;
    assert!(ev.iter().all(|e| e["type"] != "confirm") && ev.iter().any(|e| e["type"] == "tool_result" && e["ok"] == false));
    idle(&w).await;

    let args = json!({ "group_id": w.group, "student_ids": [w.student] });
    let llm = Fake::new(vec![call("e1", "enroll_students", args), say("Qo'shildi")]);
    go(&w, &w.agent, None, "qo'sh", &llm).await;
    let ev = win.until("confirm").await;
    assert_eq!(ev.last().unwrap()["labels"]["students"][0], "Test agent.student");
    reply(&w, Client::Approve { conversation: conv_of(&ev), id: "e1".into(), ok: true }).await;
    win.until("done").await;
    idle(&w).await;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM enrollments WHERE group_id = $1 AND student_id = $2").bind(w.group).bind(w.student).fetch_one(&w.st.db).await.unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn converted_lead_password_never_reaches_the_model(db: sqlx::PgPool) {
    let w = world(db.clone()).await;
    let lead: Uuid = sqlx::query_scalar("INSERT INTO leads (full_name, phone) VALUES ('Yangi Talaba', '+998901112233') RETURNING id")
        .fetch_one(&db)
        .await
        .unwrap();
    let mut win = Win::open(&w);
    let llm = Fake::new(vec![call("c1", "convert_lead", json!({ "lead_id": lead })), say("Tayyor")]);
    go(&w, &w.agent, None, "o'quvchiga aylantir", &llm).await;
    let ev = win.until("confirm").await;
    assert_eq!(ev.last().unwrap()["labels"]["lead"], "Yangi Talaba");
    reply(&w, Client::Approve { conversation: conv_of(&ev), id: "c1".into(), ok: true }).await;
    let ev = win.until("done").await;
    idle(&w).await;
    let creds = ev.iter().find(|e| e["type"] == "credentials").expect("login-parol ekranga chiqadi");
    let password = creds["password"].as_str().unwrap();
    assert_eq!(creds["login"], "yangi.talaba");
    // Parol LLM ko'rgan tarixda ham, bazadagi suhbatda ham yo'q
    assert!(!format!("{:?}", llm.seen.lock().unwrap()).contains(password));
    let stored: String = sqlx::query_scalar("SELECT COALESCE(string_agg(step::text, ''), '') FROM agent_messages")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(stored.contains("credentials_shown_to_user") && !stored.contains(password));
}

#[sqlx::test(migrations = "../../migrations")]
async fn agent_can_only_use_its_own_tools_and_own_tenant_data(db: sqlx::PgPool) {
    let w = world(db.clone()).await;
    let other = person_in(&db, Role::Admin, "agent.other", None).await;
    let foreign = person_in(&db, Role::Student, "agent.foreign", other.tenant).await;
    let cx = Cx { st: w.st.clone(), user: w.admin.clone(), agent: w.agent.clone() };
    let r = run_tool(&cx, "find_students", &json!({})).await.unwrap();
    assert!(r.to_string().contains("agent.student") && !r.to_string().contains("agent.foreign"));

    let mut win = Win::open(&w);
    // boshqa tenant o'quvchisiga to'lov: tasdiq kartasigacha yetmaydi
    let llm = Fake::new(vec![call("x", "record_payment", json!({ "student_id": foreign.id, "amount": 1000, "method": "cash" })), say("ok")]);
    go(&w, &w.agent, None, "kiritish", &llm).await;
    let ev = win.until("done").await;
    assert!(ev.iter().all(|e| e["type"] != "confirm") && ev.iter().any(|e| e["type"] == "tool_result" && e["ok"] == false));
    idle(&w).await;
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM payments WHERE student_id = $1").bind(foreign.id).fetch_one(&db).await.unwrap(), 0);

    // vositasi cheklangan agent: ruxsat etilmagan vositani bajara olmaydi va LLM'ga ham berilmaydi
    let narrow = make_agent(&db, w.admin.id, "Faqat ro'yxat", &["list_groups"]).await;
    let names: Vec<&str> = definitions(&narrow.tools).iter().map(|d| d.name).collect();
    assert_eq!(names, ["ask_user", "list_groups"]);
    let llm = Fake::new(vec![call("n", "record_payment", json!({ "student_id": w.student, "amount": 5, "method": "cash" })), say("ok")]);
    go(&w, &narrow, None, "to'lov", &llm).await;
    let ev = win.until("done").await;
    assert!(ev.iter().all(|e| e["type"] != "confirm" && e["type"] != "tool"));
    assert!(matches!(llm.seen.lock().unwrap()[1].last(), Some(Step::Tool { content, .. }) if content.contains("not allowed")));
    idle(&w).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn cancel_keeps_history_valid_and_errors_notify(db: sqlx::PgPool) {
    let w = world(db.clone()).await;
    let mut win = Win::open(&w);
    // savol kutayotganda bekor: ikkala chaqiruvga ham natija yoziladi
    let two = Ok(Turn {
        text: None,
        calls: vec![
            ToolCall { id: "a".into(), name: "ask_user".into(), args: json!({ "question": "?" }), extra: None },
            ToolCall { id: "b".into(), name: "list_groups".into(), args: json!({}), extra: None },
        ],
    });
    go(&w, &w.agent, None, "savol", &Fake::new(vec![two])).await;
    let ev = win.until("ask").await;
    let conv = conv_of(&ev);
    reply(&w, Client::Cancel { conversation: conv }).await;
    let done = win.until("done").await.pop().unwrap();
    assert_eq!(done["cancelled"], true);
    idle(&w).await;
    let steps = load_steps(&w.st, conv).await;
    assert_eq!(steps.iter().filter(|s| matches!(s, Step::Tool { .. })).count(), 2);

    // LLM xatosi: xato hodisasi + "failed" bildirishnomasi (matnida kod)
    go(&w, &w.agent, None, "salom", &Fake::new(vec![Err("llm_busy")])).await;
    let ev = win.until("notification").await;
    assert!(ev.iter().any(|e| e["type"] == "error" && e["code"] == "llm_busy"));
    assert_eq!((ev.last().unwrap()["kind"].as_str(), ev.last().unwrap()["text"].as_str()), (Some("failed"), Some("llm_busy")));
    idle(&w).await;

    // cheksiz sikl: qadamlar chegarasi
    let looping = (0..MAX_STEPS + 2).map(|i| call(&format!("l{i}"), "list_debtors", json!({}))).collect();
    go(&w, &w.agent, None, "sikl", &Fake::new(looping)).await;
    let ev = win.until("notification").await;
    assert!(ev.iter().any(|e| e["type"] == "error" && e["code"] == "too_many_steps"));
    idle(&w).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn client_messages_are_validated(db: sqlx::PgPool) {
    let w = world(db.clone()).await;
    let mut win = Win::open(&w);
    let msg = |agent: Uuid, text: &str| Client::Message { agent, conversation: None, text: text.into() };
    let code = |win: &mut Win| {
        let ev = win.rx.try_recv().expect("xato hodisasi kutilgan");
        assert_eq!(ev["type"], "error");
        ev["code"].as_str().unwrap().to_string()
    };
    reply(&w, msg(w.agent.id, "   ")).await;
    assert_eq!(code(&mut win), "bad_message");
    reply(&w, msg(w.agent.id, &"x".repeat(MAX_TEXT + 1))).await;
    assert_eq!(code(&mut win), "bad_message");
    // boshqa odamning agenti
    let other = person_in(&db, Role::Admin, "agent.other2", None).await;
    let theirs = make_agent(&db, other.id, "Begona", &names()).await;
    reply(&w, msg(theirs.id, "salom")).await;
    assert_eq!(code(&mut win), "no_agent");
    // kalit tanlanmagan
    reply(&w, msg(w.agent.id, "salom")).await;
    assert_eq!(code(&mut win), "llm_key");
    // boshqa agentning suhbatiga yozib bo'lmaydi
    let llm = Fake::new(vec![say("a")]);
    go(&w, &w.agent, None, "bir", &llm).await;
    let conv = conv_of(&win.until("done").await);
    idle(&w).await;
    while win.rx.try_recv().is_ok() {} // tugash bildirishnomasi
    let second = make_agent(&db, w.admin.id, "Ikkinchi", &names()).await;
    go(&w, &second, Some(conv), "ikki", &Fake::new(vec![])).await;
    assert_eq!(code(&mut win), "no_conversation");
    // nofaol hisob
    sqlx::query("UPDATE persons SET status = 'inactive' WHERE id = $1").bind(w.admin.id).execute(&db).await.unwrap();
    reply(&w, msg(w.agent.id, "yana")).await;
    assert_eq!(code(&mut win), "auth");
}

#[sqlx::test(migrations = "../../migrations")]
async fn runs_are_limited_per_conversation_and_per_user(db: sqlx::PgPool) {
    let w = world(db.clone()).await;
    let mut win = Win::open(&w);
    let ask = || Fake::new(vec![call("q", "ask_user", json!({ "question": "?" })), say("ok")]);
    // bir suhbatda ikkita ish bo'lmaydi
    go(&w, &w.agent, None, "bir", &ask()).await;
    let conv = conv_of(&win.until("ask").await);
    go(&w, &w.agent, Some(conv), "ikki", &Fake::new(vec![])).await;
    assert_eq!(win.until("error").await.pop().unwrap()["code"], "busy");
    // foydalanuvchi boshiga chegara (3 ta)
    let mut convs = vec![conv];
    for _ in 0..2 {
        go(&w, &w.agent, None, "yana", &ask()).await;
        convs.push(conv_of(&win.until("ask").await));
    }
    go(&w, &w.agent, None, "to'rtinchi", &ask()).await;
    assert_eq!(win.until("error").await.pop().unwrap()["code"], "busy");
    assert_eq!(w.st.agent.runs_of(w.admin.id), 3);
    for c in convs {
        reply(&w, Client::Cancel { conversation: c }).await;
    }
    idle(&w).await;
    // agent o'chirilsa uning ishlari ham to'xtaydi
    go(&w, &w.agent, None, "bir", &ask()).await;
    win.until("ask").await;
    let _ = remove_agent(w.admin.clone(), State(w.st.clone()), Path(w.agent.id)).await.unwrap();
    assert!(w.st.agent.runs.lock().unwrap().is_empty());
    idle(&w).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn agents_crud_presets_and_key_ownership(db: sqlx::PgPool) {
    let st = AppState::for_test(db.clone());
    let a = person_in(&db, Role::Admin, "crud.admin", None).await;
    let b = person_in(&db, Role::Admin, "crud.other", None).await;
    let mgr = person_in(&db, Role::Manager, "crud.mgr", a.tenant).await;
    // menejer ham agentlardan foydalanadi (o'zining tayyor agentlari), o'qituvchi — yo'q
    assert_eq!(agents(mgr.clone(), State(st.clone())).await.unwrap().0.len(), 4);
    let tch = person_in(&db, Role::Teacher, "crud.tch", a.tenant).await;
    assert!(matches!(agents(tch, State(st.clone())).await, Err(AppError::Forbidden)));

    // birinchi ochilishda tayyor agentlar, ikkinchisida takrorlanmaydi
    let list = agents(a.clone(), State(st.clone())).await.unwrap().0;
    assert_eq!(list.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Umumiy yordamchi", "Moliya", "Qabul", "Davomat nazoratchisi"]);
    assert_eq!(list[1].tools, ["get_dashboard", "find_students", "list_debtors", "get_student_billing", "record_payment", "send_debt_reminders"]);
    assert!(list.iter().all(|x| !x.ready), "kalit yo'q");
    assert_eq!(agents(a.clone(), State(st.clone())).await.unwrap().0.len(), 4);
    assert_eq!(agents(b.clone(), State(st.clone())).await.unwrap().0.len(), 4, "har adminga o'zining nusxasi");

    let input = |name: &str, tools: &[&str], key: Option<Uuid>| AgentIn { name: name.into(), instructions: "  Ko'rsatma ".into(), api_key_id: key, tools: tools.iter().map(|t| t.to_string()).collect() };
    let c = create_agent(a.clone(), State(st.clone()), Json(input("  Yangi ", &["list_leads", "find_students", "list_leads"], None))).await.unwrap().0;
    assert_eq!((c.name.as_str(), c.instructions.as_str()), ("Yangi", "Ko'rsatma"));
    assert_eq!(c.tools, ["find_students", "list_leads"], "tartib va takror tozalandi");
    // tekshiruvlar
    let bad = |r: AppResult<Json<AgentOut>>| matches!(r, Err(AppError::BadRequest(_)));
    assert!(bad(create_agent(a.clone(), State(st.clone()), Json(input("", &[], None))).await));
    assert!(bad(create_agent(a.clone(), State(st.clone()), Json(input(&"n".repeat(41), &[], None))).await));
    assert!(bad(create_agent(a.clone(), State(st.clone()), Json(input("X", &["drop_tables"], None))).await));
    assert!(bad(create_agent(a.clone(), State(st.clone()), Json(AgentIn { instructions: "x".repeat(2001), ..input("Y", &[], None) })).await));
    assert!(matches!(create_agent(a.clone(), State(st.clone()), Json(input("yangi", &[], None))).await, Err(AppError::Conflict(_))), "nom katta-kichikligiga qaramay takrorlanmaydi");
    // boshqa adminning kaliti bilan agent yaratib bo'lmaydi
    let key_b: Uuid = sqlx::query_scalar("INSERT INTO api_keys (tenant_id, provider, label, secret, hint) VALUES ($1, 'groq', 'B', '\\x00', '1234') RETURNING id").bind(b.id).fetch_one(&db).await.unwrap();
    assert!(bad(create_agent(a.clone(), State(st.clone()), Json(input("Z", &[], Some(key_b)))).await));
    let key_a: Uuid = sqlx::query_scalar("INSERT INTO api_keys (tenant_id, provider, label, secret, hint) VALUES ($1, 'groq', 'A', '\\x00', '1234') RETURNING id").bind(a.id).fetch_one(&db).await.unwrap();
    let u = update_agent(a.clone(), State(st.clone()), Path(c.id), Json(input("Yangi 2", &["list_groups"], Some(key_a)))).await.unwrap().0;
    assert_eq!((u.name.as_str(), u.api_key_id, u.tools.len()), ("Yangi 2", Some(key_a), 1));
    assert!(!u.ready, "kalit ochilmaydigan (soxta) — tayyor emas");
    // boshqaning agenti: topilmadi
    assert!(matches!(update_agent(b.clone(), State(st.clone()), Path(c.id), Json(input("Q", &[], None))).await, Err(AppError::NotFound(_))));
    assert!(matches!(remove_agent(b.clone(), State(st.clone()), Path(c.id)).await, Err(AppError::NotFound(_))));
    // chegara: jami 12 ta
    for i in 0..7 {
        let _ = create_agent(a.clone(), State(st.clone()), Json(input(&format!("A{i}"), &[], None))).await.unwrap();
    }
    assert!(bad(create_agent(a.clone(), State(st.clone()), Json(input("A9", &[], None))).await));
    // o'chirilsa suhbatlari ham o'chadi
    let conv: Uuid = sqlx::query_scalar("INSERT INTO agent_conversations (person_id, agent_id, title) VALUES ($1, $2, 't') RETURNING id").bind(a.id).bind(c.id).fetch_one(&db).await.unwrap();
    let _ = remove_agent(a.clone(), State(st.clone()), Path(c.id)).await.unwrap();
    assert!(matches!(conversation(a.clone(), State(st.clone()), Path(conv)).await, Err(AppError::NotFound(_))));
}

#[sqlx::test(migrations = "../../migrations")]
async fn conversations_and_notifications_are_private(db: sqlx::PgPool) {
    let w = world(db.clone()).await;
    let other = person_in(&db, Role::Admin, "agent.other3", None).await;
    let mut win = Win::open(&w);
    go(&w, &w.agent, None, "birinchi xabar", &Fake::new(vec![say("Salom")])).await;
    let conv = conv_of(&win.until("done").await);
    win.until("notification").await;
    idle(&w).await;

    let q = |a: Uuid| Query(ConvQuery { agent: a });
    let list = conversations(w.admin.clone(), State(w.st.clone()), q(w.agent.id)).await.unwrap().0;
    assert_eq!((list.len(), list[0].title.as_str()), (1, "birinchi xabar"));
    assert!(conversations(other.clone(), State(w.st.clone()), q(w.agent.id)).await.unwrap().0.is_empty());
    let one = conversation(w.admin.clone(), State(w.st.clone()), Path(conv)).await.unwrap().0;
    assert_eq!((one["steps"].as_array().unwrap().len(), one["agent"].clone(), one["busy"].as_bool()), (2, json!(w.agent.id), Some(false)));
    assert!(matches!(conversation(other.clone(), State(w.st.clone()), Path(conv)).await, Err(AppError::NotFound(_))));
    assert!(matches!(remove_conversation(other.clone(), State(w.st.clone()), Path(conv)).await, Err(AppError::NotFound(_))));
    assert!(notifications(other.clone(), State(w.st.clone())).await.unwrap().0["items"].as_array().unwrap().is_empty());

    // bildirishnomalar: ro'yxat, soni, o'qilgan deb belgilash (hammasi / suhbat bo'yicha)
    let n = notifications(w.admin.clone(), State(w.st.clone())).await.unwrap().0;
    assert_eq!((n["unread"].as_i64(), n["items"][0]["agent_name"].as_str(), n["items"][0]["kind"].as_str()), (Some(1), Some("Umumiy"), Some("done")));
    let id = n["items"][0]["id"].as_i64().unwrap();
    let _ = mark_read(other.clone(), State(w.st.clone()), Json(ReadReq { conversation: None, id: None })).await.unwrap();
    assert_eq!(notifications(w.admin.clone(), State(w.st.clone())).await.unwrap().0["unread"], 1, "boshqaning o'qishi ta'sir qilmaydi");
    let _ = mark_read(w.admin.clone(), State(w.st.clone()), Json(ReadReq { conversation: Some(conv), id: Some(id) })).await.unwrap();
    let n = notifications(w.admin.clone(), State(w.st.clone())).await.unwrap().0;
    assert_eq!((n["unread"].as_i64(), n["items"][0]["read"].as_bool()), (Some(0), Some(true)));

    // suhbatda ikkinchi marta tugasa: eski "done" o'qilgan, yangisi bitta
    go(&w, &w.agent, Some(conv), "yana", &Fake::new(vec![say("Yana salom")])).await;
    win.until("notification").await;
    idle(&w).await;
    let n = notifications(w.admin.clone(), State(w.st.clone())).await.unwrap().0;
    assert_eq!(n["unread"], 1);
    // o'chirilgan suhbat bildirishnomasi ham ketadi
    let _ = remove_conversation(w.admin.clone(), State(w.st.clone()), Path(conv)).await.unwrap();
    assert!(notifications(w.admin.clone(), State(w.st.clone())).await.unwrap().0["items"].as_array().unwrap().is_empty());
}

/// Haqiqiy WebSocket: bilet → ulanish → sync; bilet bir martalik; bir nechta oyna bir xil oqimni oladi
#[sqlx::test(migrations = "../../migrations")]
async fn websocket_end_to_end(db: sqlx::PgPool) {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::{connect_async, tungstenite::Message as Ws};

    let w = world(db).await;
    let app = axum::Router::new().route("/api/agent/ws", axum::routing::get(ws)).with_state(w.st.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let url = |t: &str| format!("ws://{addr}/api/agent/ws?ticket={t}");
    let frame = |m: Option<Result<Ws, _>>| -> Value {
        match m.expect("ulanish yopildi").expect("xato") {
            Ws::Text(t) => serde_json::from_str(t.as_str()).unwrap(),
            other => panic!("kutilmagan freym: {other:?}"),
        }
    };

    // noto'g'ri bilet — ulanish rad etiladi
    assert!(connect_async(url("yolg'on")).await.is_err());
    let t1 = w.st.agent.issue(w.admin.clone());
    let (mut a, _) = connect_async(url(&t1)).await.unwrap();
    assert_eq!(frame(a.next().await), json!({ "type": "sync", "runs": [] }));
    assert!(connect_async(url(&t1)).await.is_err(), "bilet qayta ishlamaydi");
    // ikkinchi oyna ham ulanadi
    let t2 = w.st.agent.issue(w.admin.clone());
    let (mut b, _) = connect_async(url(&t2)).await.unwrap();
    assert_eq!(frame(b.next().await)["type"], "sync");

    // xabar: AI kaliti yo'q — ikkala oynaga aniq kod keladi
    let msg = |text: &str| Ws::Text(json!({ "type": "message", "agent": w.agent.id, "text": text }).to_string().into());
    a.send(msg("salom")).await.unwrap();
    for win in [&mut a, &mut b] {
        let ev = frame(win.next().await);
        assert_eq!((ev["type"].as_str(), ev["code"].as_str(), ev["agent"].clone()), (Some("error"), Some("llm_key"), json!(w.agent.id)));
    }
    // buzuq freym e'tiborsiz, ulanish ishlayveradi
    a.send(Ws::Text("buzuq".into())).await.unwrap();
    a.send(msg("yana")).await.unwrap();
    assert_eq!(frame(a.next().await)["code"], "llm_key");

    // fonda ishlayotgan agent: oyna yopilsa ham davom etadi, yangi oyna kutayotgan savolni sync'da ko'radi
    let llm = Fake::new(vec![call("q1", "ask_user", json!({ "question": "Qaysi?" })), say("ok")]);
    go(&w, &w.agent, None, "so'ra", &llm).await;
    loop {
        if frame(a.next().await)["type"] == "notification" {
            break;
        }
    }
    a.close(None).await.unwrap();
    b.close(None).await.unwrap();
    drop((a, b));
    let t3 = w.st.agent.issue(w.admin.clone());
    let (mut c, _) = connect_async(url(&t3)).await.unwrap();
    let sync = frame(c.next().await);
    assert_eq!((sync["runs"][0]["pending"]["type"].as_str(), sync["runs"][0]["pending"]["question"].as_str()), (Some("ask"), Some("Qaysi?")));
    // javob shu yangi oynadan keladi
    let conv = sync["runs"][0]["conversation"].as_str().unwrap().to_string();
    c.send(Ws::Text(json!({ "type": "answer", "conversation": conv, "id": "q1", "text": "Birinchisi" }).to_string().into())).await.unwrap();
    loop {
        if frame(c.next().await)["type"] == "done" {
            break;
        }
    }
    idle(&w).await;
}

fn att(id: Uuid, name: &str, group: &str, status: &str) -> AttRow {
    AttRow { student_id: id, full_name: name.into(), group_name: group.into(), status: status.into() }
}

#[test]
fn attendance_summary_ranks_by_risk_and_ignores_excused() {
    let (a, b, c) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let mut rows = vec![];
    // A: oxirgi 3 ta ketma-ket qoldirgan (o'rtadagi sababli ketma-ketlikni uzmaydi)
    for st in ["present", "absent", "excused", "absent", "absent"] {
        rows.push(att(a, "A", "G1", st));
    }
    // B: qoldirishlar bor, lekin oxirgisi kelgan — ketma-ketlik 0, ulush past
    for st in ["absent", "absent", "present"] {
        rows.push(att(b, "B", "G1", st));
    }
    // C: faqat sababli — ulush 100, qoldirish yo'q
    rows.push(att(c, "C", "G1", "excused"));
    let out = summarize_attendance(rows);
    assert_eq!(out.iter().map(|v| v["student"].as_str().unwrap()).collect::<Vec<_>>(), ["A", "B", "C"]);
    assert_eq!((out[0]["absent_streak"].as_i64(), out[0]["attended_pct"].as_i64(), out[0]["excused"].as_i64()), (Some(3), Some(25), Some(1)));
    assert_eq!((out[1]["absent_streak"].as_i64(), out[1]["attended_pct"].as_i64()), (Some(0), Some(33)));
    assert_eq!((out[2]["attended_pct"].as_i64(), out[2]["lessons"].as_i64()), (Some(100), Some(1)));
}

#[sqlx::test(migrations = "../../migrations")]
async fn attendance_tools_read_marked_lessons_within_the_tenant(db: sqlx::PgPool) {
    let w = world(db.clone()).await;
    let teacher: Uuid = sqlx::query_scalar("SELECT teacher_id FROM groups WHERE id = $1").bind(w.group).fetch_one(&db).await.unwrap();
    sqlx::query("INSERT INTO enrollments (group_id, student_id) VALUES ($1, $2)").bind(w.group).bind(w.student).execute(&db).await.unwrap();
    let today = w.st.today();
    let mut last_lesson = Uuid::nil();
    for (i, status) in ["present", "absent", "absent", "absent"].iter().enumerate() {
        let l: Uuid = sqlx::query_scalar(
            "INSERT INTO lessons (group_id, lesson_no, date, start_time, end_time, teacher_id, status)
             VALUES ($1, $2, $3, '10:00', '12:00', $4, 'completed') RETURNING id",
        )
        .bind(w.group)
        .bind(i as i32 + 1)
        .bind(today - chrono::Duration::days(5 - i as i64))
        .bind(teacher)
        .fetch_one(&db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO attendance (lesson_id, student_id, status, marked_by) VALUES ($1, $2, $3, $4)")
            .bind(l)
            .bind(w.student)
            .bind(status)
            .bind(teacher)
            .execute(&db)
            .await
            .unwrap();
        last_lesson = l;
    }
    // belgilanmagan (kelajak/yo'qlamasiz) dars hisobga kirmaydi
    sqlx::query("INSERT INTO lessons (group_id, lesson_no, date, start_time, end_time, teacher_id) VALUES ($1, 5, $2, '10:00', '12:00', $3)")
        .bind(w.group)
        .bind(today + chrono::Duration::days(2))
        .bind(teacher)
        .execute(&db)
        .await
        .unwrap();
    let parent: Uuid = sqlx::query_scalar("INSERT INTO parent_contacts (student_id, full_name, phone) VALUES ($1, 'Ota', '+998900000000') RETURNING id")
        .bind(w.student)
        .fetch_one(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO notification_jobs (student_id, parent_contact_id, lesson_id, send_text, send_voice, text, status) VALUES ($1, $2, $3, true, false, 'x', 'sent')")
        .bind(w.student)
        .bind(parent)
        .bind(last_lesson)
        .execute(&db)
        .await
        .unwrap();

    let cx = Cx { st: w.st.clone(), user: w.admin.clone(), agent: w.agent.clone() };
    let sum = run_tool(&cx, "get_attendance_summary", &json!({})).await.unwrap();
    assert_eq!(sum.as_array().unwrap().len(), 1);
    assert_eq!((sum[0]["absent_streak"].as_i64(), sum[0]["attended_pct"].as_i64(), sum[0]["lessons"].as_i64()), (Some(3), Some(25), Some(4)));
    let one = run_tool(&cx, "get_attendance_summary", &json!({ "group_id": w.group })).await.unwrap();
    assert_eq!(one[0]["student"], "Test agent.student");
    // sana oralig'i: faqat oxirgi ikki dars (3 va 4)
    let from = (today - chrono::Duration::days(3)).to_string();
    let narrow = run_tool(&cx, "get_attendance_summary", &json!({ "from": from })).await.unwrap();
    assert_eq!(narrow[0]["lessons"].as_i64(), Some(2));
    assert!(run_tool(&cx, "get_attendance_summary", &json!({ "from": "2020-01-01", "to": "2026-12-01" })).await.is_err(), "oraliq 366 kundan oshmasin");
    assert!(run_tool(&cx, "get_attendance_summary", &json!({ "from": "kecha" })).await.is_err());

    let det = run_tool(&cx, "get_student_attendance", &json!({ "student_id": w.student, "last": 2 })).await.unwrap();
    assert_eq!(det.as_array().unwrap().len(), 2);
    assert_eq!((det[0]["status"].as_str(), det[0]["parent_notice"].as_str(), det[1]["parent_notice"].as_str()), (Some("absent"), Some("sent"), None));

    // boshqa admin ham o'quvchini, ham guruhni ko'ra olmaydi
    let other = person_in(&db, Role::Admin, "att.other", None).await;
    let ocx = Cx { st: w.st.clone(), user: other, agent: w.agent.clone() };
    assert!(run_tool(&ocx, "get_student_attendance", &json!({ "student_id": w.student })).await.is_err());
    assert!(run_tool(&ocx, "get_attendance_summary", &json!({ "group_id": w.group })).await.is_err());
    assert_eq!(run_tool(&ocx, "get_attendance_summary", &json!({})).await.unwrap().as_array().unwrap().len(), 0);
}

/// Davomat vositalari qo'shilganda mavjud adminlarning agentlari yangilanadi (migratsiya qayta ishga tushiriladi)
#[sqlx::test(migrations = "../../migrations")]
async fn attendance_migration_updates_existing_agents(db: sqlx::PgPool) {
    let st = AppState::for_test(db.clone());
    let a = person_in(&db, Role::Admin, "mig.admin", None).await;
    let b = person_in(&db, Role::Admin, "mig.noagents", None).await;
    // eski holat: 8 ta vositali "Umumiy yordamchi", davomat agenti yo'q
    let old = [
        "get_dashboard", "find_students", "list_groups", "list_debtors",
        "get_student_billing", "list_leads", "enroll_students", "record_payment",
    ];
    make_agent(&db, a.id, "Umumiy yordamchi", &old).await;
    sqlx::query("DELETE FROM agents WHERE name = 'Davomat nazoratchisi'").execute(&db).await.unwrap();
    sqlx::raw_sql(include_str!("../../../../../migrations/20261226000003_agent_attendance_tools.sql")).execute(&db).await.unwrap();
    sqlx::raw_sql(include_str!("../../../../../migrations/20261226000003_agent_attendance_tools.sql")).execute(&db).await.unwrap(); // qayta ishlasa ham takrorlanmaydi
    let list = agents(a.clone(), State(st.clone())).await.unwrap().0;
    let general = list.iter().find(|x| x.name == "Umumiy yordamchi").unwrap();
    assert!(general.tools.contains(&"get_attendance_summary".to_string()) && general.tools.len() == 10);
    assert_eq!(list.iter().filter(|x| x.name == "Davomat nazoratchisi").count(), 1);
    // agenti yo'q admin uchun migratsiya hech narsa yaratmaydi (u birinchi ochilishda tayyorlarni oladi)
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM agents WHERE person_id = $1").bind(b.id).fetch_one(&db).await.unwrap(), 0);
}

#[test]
fn client_messages_parse_strictly() {
    let (a, c) = (Uuid::new_v4(), Uuid::new_v4());
    let m = json!({ "type": "message", "agent": a, "text": "salom" }).to_string();
    assert!(matches!(parse_client(&m), Some(Client::Message { agent, conversation: None, text }) if agent == a && text == "salom"));
    let m = json!({ "type": "message", "agent": a, "conversation": c, "text": "x" }).to_string();
    assert!(matches!(parse_client(&m), Some(Client::Message { conversation: Some(x), .. }) if x == c));
    assert!(parse_client(&json!({ "type": "message", "text": "agentsiz" }).to_string()).is_none(), "agent majburiy");
    assert!(matches!(parse_client(&json!({ "type": "approve", "conversation": c, "id": "x", "ok": true }).to_string()), Some(Client::Approve { ok: true, .. })));
    assert!(parse_client(&json!({ "type": "approve", "conversation": c, "id": "x" }).to_string()).is_none(), "ok majburiy");
    assert!(matches!(parse_client(&json!({ "type": "cancel", "conversation": c }).to_string()), Some(Client::Cancel { .. })));
    assert!(parse_client(&json!({ "type": "cancel" }).to_string()).is_none(), "suhbat majburiy");
    assert!(parse_client(r#"{"type":"nima"}"#).is_none());
    assert!(parse_client("buzuq").is_none());
}

#[test]
fn results_are_trimmed_for_the_model() {
    let big: Vec<Value> = (0..100).map(|i| json!({ "i": i })).collect();
    let s = shape(Value::Array(big));
    assert!(s.contains("\"total\":100") && s.contains("\"showing\":40"));
    assert!(shape(json!({ "x": "я".repeat(20000) })).chars().count() < MAX_RESULT_CHARS + 30);
}

#[sqlx::test(migrations = "../../migrations")]
async fn tickets_are_one_time_and_roles_are_limited(db: sqlx::PgPool) {
    let w = world(db.clone()).await;
    let t = ticket(w.admin.clone(), State(w.st.clone())).await.unwrap().0["ticket"].as_str().unwrap().to_string();
    assert!(t.len() >= 64);
    assert_eq!(w.st.agent.redeem(&t).map(|u| u.id), Some(w.admin.id));
    assert!(w.st.agent.redeem(&t).is_none(), "bilet bir marta");
    let manager = person_in(&db, Role::Teacher, "agent.tch2", w.admin.tenant).await;
    assert!(matches!(ticket(manager.clone(), State(w.st.clone())).await, Err(AppError::Forbidden)));
    assert!(matches!(notifications(manager, State(w.st.clone())).await, Err(AppError::Forbidden)));
}

#[test]
fn registry_is_consistent() {
    let names = names();
    assert_eq!(names.iter().collect::<std::collections::HashSet<_>>().len(), names.len(), "nom takrorlanmasin");
    for (preset, _, tools) in PRESETS {
        assert!(tools.iter().all(|t| find(t).is_some()), "{preset}: noma'lum vosita");
    }
}
