use super::*;

// ───────────────────────── Bilet, oqim va fon ishlari ─────────────────────────

pub(super) struct RunHandle {
    pub(super) owner: Uuid,
    pub(super) agent: Uuid,
    pub(super) inbox: mpsc::Sender<Client>,
}

#[derive(Default)]
pub struct AgentHub {
    pub(super) tickets: Mutex<HashMap<String, (AuthUser, Instant)>>,
    /// Foydalanuvchining hamma ochiq oynalariga boradigan hodisalar oqimi
    pub(super) users: Mutex<HashMap<Uuid, broadcast::Sender<Value>>>,
    /// Hozir ishlayotgan agentlar (suhbat id bo'yicha)
    pub(super) runs: Mutex<HashMap<Uuid, RunHandle>>,
    /// Suhbat bo'yicha javob kutayotgan savol/tasdiq (yangi ochilgan oyna ko'rishi uchun)
    pub(super) pending: Mutex<HashMap<Uuid, Value>>,
}

impl AgentHub {
    pub(super) fn issue(&self, user: AuthUser) -> String {
        let t = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let mut map = self.tickets.lock().unwrap();
        map.retain(|_, (_, at)| at.elapsed() < TICKET_TTL);
        // Bilet to'planib ketmasin
        if map.len() >= 1000 {
            map.clear();
        }
        map.insert(t.clone(), (user, Instant::now()));
        // Hech kim tinglamayotgan oqimlar tozalanadi
        self.users.lock().unwrap().retain(|_, tx| tx.receiver_count() > 0);
        t
    }

    /// Bilet bir marta ishlaydi
    pub(super) fn redeem(&self, ticket: &str) -> Option<AuthUser> {
        let (user, at) = self.tickets.lock().unwrap().remove(ticket)?;
        (at.elapsed() < TICKET_TTL).then_some(user)
    }

    pub(super) fn user_tx(&self, id: Uuid) -> broadcast::Sender<Value> {
        self.users.lock().unwrap().entry(id).or_insert_with(|| broadcast::channel(256).0).clone()
    }

    pub(super) fn subscribe(&self, id: Uuid) -> broadcast::Receiver<Value> {
        self.user_tx(id).subscribe()
    }

    pub(super) fn publish(&self, user: Uuid, v: Value) {
        let _ = self.user_tx(user).send(v);
    }

    pub(super) fn runs_of(&self, user: Uuid) -> usize {
        self.runs.lock().unwrap().values().filter(|r| r.owner == user).count()
    }

    /// Yangi ulangan oyna uchun: hozir ishlayotganlar va ularning kutayotgan savoli
    pub(super) fn sync_event(&self, user: Uuid) -> Value {
        let runs = self.runs.lock().unwrap();
        let pending = self.pending.lock().unwrap();
        let list: Vec<Value> = runs
            .iter()
            .filter(|(_, r)| r.owner == user)
            .map(|(c, r)| json!({ "conversation": c, "agent": r.agent, "pending": pending.get(c) }))
            .collect();
        json!({ "type": "sync", "runs": list })
    }
}
