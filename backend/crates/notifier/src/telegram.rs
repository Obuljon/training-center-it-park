//! TDLib (Telegram Database Library) orqali **oddiy Telegram akkaunt** nomidan xabar yuborish.
//!
//! Bot API'dan farqi: ota-ona botga /start bosishi shart emas — username yoki telefon raqam
//! orqali to'g'ridan-to'g'ri shaxsiy xabar yuboriladi (xuddi odam yozgandek).
//!
//! Muhim: buning uchun markazning alohida Telegram raqami kerak. Birinchi marta
//! `cargo run -p notifier -- login` bilan kiriladi, sessiya TDLIB_DIR da saqlanadi.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::{Context, anyhow, bail};
use tdlib_rs::{
    enums::{self, AuthorizationState, ChatType, InputFile, InputMessageContent, Update},
    functions, types,
};
use tokio::sync::watch;

use crate::config::Config;

type SendResults = Arc<Mutex<HashMap<i64, Result<(), String>>>>;

pub struct Telegram {
    client_id: i32,
    auth_rx: watch::Receiver<Option<AuthorizationState>>,
    /// sendMessage vaqtinchalik id → yakuniy natija (MessageSendSucceeded/Failed)
    results: SendResults,
}

pub struct Recipient {
    pub chat_id: i64,
    pub user_id: i64,
}

impl Telegram {
    /// Klientni yaratadi va update'larni qabul qiluvchi fon vazifasini ishga tushiradi.
    pub async fn start(cfg: &Config) -> anyhow::Result<Self> {
        let client_id = tdlib_rs::create_client();
        let (auth_tx, auth_rx) = watch::channel(None);
        let results: SendResults = Arc::default();

        let res = results.clone();
        tokio::spawn(async move {
            loop {
                let got = tokio::task::spawn_blocking(tdlib_rs::receive)
                    .await
                    .ok()
                    .flatten();
                match got {
                    Some((update, _)) => handle_update(update, &auth_tx, &res),
                    None => tokio::time::sleep(Duration::from_millis(20)).await,
                }
            }
        });

        // TDLib update yubora boshlashi uchun birinchi so'rov
        let _ = functions::set_log_verbosity_level(1, client_id).await;

        let tg = Self {
            client_id,
            auth_rx,
            results,
        };
        tg.set_parameters(cfg).await?;
        Ok(tg)
    }

    async fn set_parameters(&self, cfg: &Config) -> anyhow::Result<()> {
        std::fs::create_dir_all(&cfg.tdlib_dir)?;
        let mut rx = self.auth_rx.clone();
        // Birinchi auth holatini kutamiz
        let state = rx.wait_for(|s| s.is_some()).await?.clone();
        if !matches!(state, Some(AuthorizationState::WaitTdlibParameters)) {
            return Ok(());
        }
        functions::set_tdlib_parameters(
            false,
            cfg.tdlib_dir.join("db").to_string_lossy().into(),
            cfg.tdlib_dir.join("files").to_string_lossy().into(),
            String::new(),
            true,
            true,
            false,
            false,
            cfg.api_id,
            cfg.api_hash.clone(),
            "uz".into(),
            "Training Center Notifier".into(),
            String::new(),
            env!("CARGO_PKG_VERSION").into(),
            self.client_id,
        )
        .await
        .map_err(|e| anyhow!("setTdlibParameters: {}", e.message))?;
        Ok(())
    }

    /// Avtorizatsiya holati `Ready` bo'lguncha kutadi.
    /// `interactive = true` bo'lsa terminaldan telefon, kod va 2FA parolni so'raydi (login buyrug'i).
    pub async fn authorize(&self, interactive: bool) -> anyhow::Result<()> {
        let mut rx = self.auth_rx.clone();
        loop {
            let state = rx.borrow().clone();
            match state {
                Some(AuthorizationState::Ready) => return Ok(()),
                Some(AuthorizationState::WaitTdlibParameters) | None => {}
                Some(
                    AuthorizationState::Closed
                    | AuthorizationState::Closing
                    | AuthorizationState::LoggingOut,
                ) => {
                    bail!("TDLib sessiyasi yopildi")
                }
                Some(other) if !interactive => {
                    bail!(
                        "Telegram akkaunt avtorizatsiya qilinmagan ({other:?}). Avval: cargo run -p notifier -- login"
                    )
                }
                Some(AuthorizationState::WaitPhoneNumber) => {
                    let phone = ask("Markaz Telegram raqami (+998...): ");
                    if let Err(e) =
                        functions::set_authentication_phone_number(phone, None, self.client_id)
                            .await
                    {
                        eprintln!("Xato: {}", e.message);
                    }
                }
                Some(AuthorizationState::WaitCode(_)) => {
                    let code = ask("Telegram'ga kelgan kod: ");
                    if let Err(e) = functions::check_authentication_code(code, self.client_id).await
                    {
                        eprintln!("Xato: {}", e.message);
                    }
                }
                Some(AuthorizationState::WaitPassword(_)) => {
                    let pass = ask("Ikki bosqichli parol (2FA): ");
                    if let Err(e) =
                        functions::check_authentication_password(pass, self.client_id).await
                    {
                        eprintln!("Xato: {}", e.message);
                    }
                }
                Some(AuthorizationState::WaitEmailAddress(_)) => {
                    let email = ask("Email: ");
                    if let Err(e) =
                        functions::set_authentication_email_address(email, self.client_id).await
                    {
                        eprintln!("Xato: {}", e.message);
                    }
                }
                Some(AuthorizationState::WaitEmailCode(_)) => {
                    let code = ask("Emailga kelgan kod: ");
                    let r = functions::check_authentication_email_code(
                        enums::EmailAddressAuthentication::Code(
                            types::EmailAddressAuthenticationCode { code },
                        ),
                        self.client_id,
                    )
                    .await;
                    if let Err(e) = r {
                        eprintln!("Xato: {}", e.message);
                    }
                }
                Some(AuthorizationState::WaitOtherDeviceConfirmation(x)) => {
                    println!("Boshqa qurilmada tasdiqlang: {}", x.link);
                }
                Some(AuthorizationState::WaitRegistration(_)) => {
                    bail!(
                        "Bu raqam Telegram'da ro'yxatdan o'tmagan — avval telefonda Telegram'ga kiring"
                    )
                }
                Some(other) => tracing::debug!(?other, "auth holati"),
            }
            rx.changed().await?;
        }
    }

    pub async fn me(&self) -> anyhow::Result<String> {
        let enums::User::User(u) = functions::get_me(self.client_id)
            .await
            .map_err(|e| anyhow!(e.message))?;
        let username = u
            .usernames
            .as_ref()
            .and_then(|n| n.active_usernames.first().cloned())
            .map(|n| format!(" (@{n})"))
            .unwrap_or_default();
        Ok(format!("{} {}{username}", u.first_name, u.last_name))
    }

    /// Qabul qiluvchini topadi: avval saqlangan user_id, keyin username, keyin telefon raqam.
    pub async fn resolve(
        &self,
        cached_user_id: Option<i64>,
        username: Option<&str>,
        phone: &str,
        display_name: &str,
    ) -> anyhow::Result<Recipient> {
        if let Some(uid) = cached_user_id
            && let Ok(enums::Chat::Chat(chat)) =
                functions::create_private_chat(uid, false, self.client_id).await
        {
            return Ok(Recipient {
                chat_id: chat.id,
                user_id: uid,
            });
        }
        let mut errors = Vec::new();
        if let Some(u) = username {
            match functions::search_public_chat(u.to_string(), self.client_id).await {
                Ok(enums::Chat::Chat(chat)) => {
                    if let ChatType::Private(p) = chat.r#type {
                        return Ok(Recipient {
                            chat_id: chat.id,
                            user_id: p.user_id,
                        });
                    }
                    errors.push(format!("@{u} — shaxsiy akkaunt emas (kanal/guruh)"));
                }
                Err(e) => errors.push(format!("@{u}: {}", e.message)),
            }
        }
        // Telefon orqali: kontaktga qo'shib, user_id olamiz (raqam Telegram'da bo'lmasa user_id = 0)
        let contact = types::ImportedContact {
            phone_number: phone.to_string(),
            first_name: display_name.to_string(),
            ..Default::default()
        };
        match functions::import_contacts(vec![contact], self.client_id).await {
            Ok(enums::ImportedContacts::ImportedContacts(r)) => match r.user_ids.first() {
                Some(&uid) if uid != 0 => {
                    let enums::Chat::Chat(chat) =
                        functions::create_private_chat(uid, false, self.client_id)
                            .await
                            .map_err(|e| anyhow!(e.message))?;
                    return Ok(Recipient {
                        chat_id: chat.id,
                        user_id: uid,
                    });
                }
                _ => errors.push(format!(
                    "{phone} — Telegram'da topilmadi yoki maxfiylik sozlamasi yopiq"
                )),
            },
            Err(e) => errors.push(format!("importContacts: {}", e.message)),
        }
        bail!("Qabul qiluvchi topilmadi: {}", errors.join("; "))
    }

    pub async fn send_text(&self, chat_id: i64, text: &str) -> anyhow::Result<()> {
        let content = InputMessageContent::InputMessageText(types::InputMessageText {
            text: types::FormattedText {
                text: text.to_string(),
                entities: vec![],
            },
            link_preview_options: None,
            clear_draft: false,
        });
        self.send(chat_id, content, Duration::from_secs(30)).await
    }

    pub async fn send_voice(
        &self,
        chat_id: i64,
        path: &std::path::Path,
        duration: i32,
    ) -> anyhow::Result<()> {
        let path = std::fs::canonicalize(path).context("ovozli fayl topilmadi")?;
        let content = InputMessageContent::InputMessageVoiceNote(types::InputMessageVoiceNote {
            voice_note: InputFile::Local(types::InputFileLocal {
                path: path.to_string_lossy().into(),
            }),
            duration,
            waveform: String::new(),
            caption: None,
            self_destruct_type: None,
        });
        // Fayl yuklanishi uchun ko'proq vaqt
        self.send(chat_id, content, Duration::from_secs(120)).await
    }

    /// Xabar yuboradi va Telegram serveri qabul qilganini (MessageSendSucceeded) kutadi.
    async fn send(
        &self,
        chat_id: i64,
        content: InputMessageContent,
        timeout: Duration,
    ) -> anyhow::Result<()> {
        let enums::Message::Message(msg) =
            functions::send_message(chat_id, None, None, None, content, self.client_id)
                .await
                .map_err(|e| anyhow!("sendMessage: {}", e.message))?;
        let temp_id = msg.id;
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            if let Some(r) = self.results.lock().unwrap().remove(&temp_id) {
                return r.map_err(|e| anyhow!("Telegram rad etdi: {e}"));
            }
            if tokio::time::Instant::now() > deadline {
                bail!("Yuborish tasdig'i {}s ichida kelmadi", timeout.as_secs());
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
}

fn handle_update(
    update: Update,
    auth_tx: &watch::Sender<Option<AuthorizationState>>,
    results: &SendResults,
) {
    match update {
        Update::AuthorizationState(u) => {
            let _ = auth_tx.send(Some(u.authorization_state));
        }
        Update::MessageSendSucceeded(u) => {
            results.lock().unwrap().insert(u.old_message_id, Ok(()));
        }
        Update::MessageSendFailed(u) => {
            results.lock().unwrap().insert(
                u.old_message_id,
                Err(format!("{} ({})", u.error.message, u.error.code)),
            );
        }
        _ => {}
    }
}

fn ask(prompt: &str) -> String {
    use std::io::Write;
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    std::io::stdin().read_line(&mut s).ok();
    s.trim().to_string()
}
