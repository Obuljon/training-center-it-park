//! Admin AI agentlari (WebSocket).
//!
//! Admin bir nechta agent yaratadi (nom, ko'rsatma, API kalit, ruxsat etilgan vositalar) va hammasi bilan bitta chatda gaplashadi.
//! Agentning ishi sahifa yoki ulanishga bog'liq emas: u serverda fonda davom etadi. Agent savol bersa, tasdiq kutsa yoki ishni tugatsa
//! — qo'ng'iroqchaga (bildirishnoma) tushadi, bosilsa shu suhbat ochiladi.
//!
//! Agent vositalar (tool) bilan ishlaydi: o'qish vositalari darhol bajariladi, yozuvchilari avval adminga tasdiqlash kartasi sifatida
//! ko'rsatiladi. `ask_user` — agent ish o'rtasida adminga savol beradi va javob kutadi; shuning uchun WebSocket (ikki tomonlama) kerak.
//! Vositalar mavjud REST handler'larni **admin nomidan** chaqiradi — ruxsat va tenant tekshiruvlari bir xil.
//!
//! Ulanish: `POST /agent/ticket` (Bearer token bilan) → bir martalik 30 soniyalik bilet → `GET /agent/ws?ticket=…`.
//! Token havolaga qo'yilmaydi (brauzer WebSocket'ga sarlavha qo'sha olmaydi). Bir foydalanuvchining hamma oynalari bitta oqimni oladi.
//!
//! Mijoz → server: `{type:"message",agent,conversation?,text}`, `{type:"answer",conversation,id,text}`,
//! `{type:"approve",conversation,id,ok}`, `{type:"cancel",conversation}`.
//! Server → mijoz (har hodisada `conversation` va `agent`): `sync{runs}`, `conversation`, `assistant{text}`, `tool{id,name,args}`,
//! `tool_result{id,name,ok,result}`, `ask{id,question,choices}`, `confirm{id,tool,args,labels}`, `done`, `error{code}`,
//! `notification{id,kind,text}`.

mod crud;
mod history;
mod hub;
mod rest;
mod run;
mod socket;
#[cfg(test)]
mod tests;
mod tools;

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{
    Json,
    extract::{
        Path, Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::Response,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc};
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    domain::llm::{self, Step, ToolCall, ToolDef, Turn},
    error::{AppError, AppResult},
    modules::{audit, chat, llm_keys, llm_pool},
    state::AppState,
};

pub use crud::*;
pub use hub::AgentHub;
pub use rest::*;
pub use socket::ws;

use history::*;
use hub::*;
use socket::*;
use run::*;

/// Bir "aylanish"dagi (foydalanuvchi xabari → javob) eng ko'p LLM murojaati
const MAX_STEPS: usize = 8;
/// LLM'ga beriladigan oxirgi qadamlar soni
const HISTORY_STEPS: i64 = 60;
const MAX_TEXT: usize = 4000;
const TICKET_TTL: Duration = Duration::from_secs(30);
/// Savol/tasdiqlashga javob kutish muddati
const ANSWER_TIMEOUT: Duration = Duration::from_secs(600);
/// Bir foydalanuvchining bir vaqtda ishlayotgan agentlari
const MAX_RUNS_PER_USER: usize = 3;
const MAX_AGENTS: i64 = 12;
const MAX_LIST: usize = 40;
const MAX_RESULT_CHARS: usize = 8000;
