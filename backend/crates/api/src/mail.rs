//! Xat yuborish (SMTP). Sozlanmagan bo'lsa email kod himoyasi majburiy bo'lmaydi.
//! Jurnalga xat matni, manzil yoki parol yozilmaydi — faqat SMTP xato kodi.

use std::time::Duration;

use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::Mailbox, transport::smtp::authentication::Credentials};

use crate::config::MailConfig;

#[derive(Clone)]
pub enum Mailer {
    Smtp { transport: Box<AsyncSmtpTransport<Tokio1Executor>>, from: Mailbox, log_codes: bool },
    /// Testlar uchun: xatlar xotirada yig'iladi
    #[cfg(test)]
    Memory(std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>),
}

impl Mailer {
    pub fn smtp(c: &MailConfig, name: &str) -> anyhow::Result<Self> {
        // secure = boshidanoq TLS (465), aks holda STARTTLS majburiy (587). Ochiq ulanish yo'q.
        let builder = if c.secure {
            AsyncSmtpTransport::<Tokio1Executor>::relay(&c.host)?
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&c.host)?
        };
        let transport = builder
            .port(c.port)
            .credentials(Credentials::new(c.user.clone(), c.password.clone()))
            .timeout(Some(Duration::from_secs(15)))
            .build();
        Ok(Self::Smtp { transport: Box::new(transport), from: Mailbox::new(Some(name.to_string()), c.user.parse()?), log_codes: c.log_codes })
    }

    /// Muvaffaqiyatsiz bo'lsa `false` — sababi jurnalda
    pub async fn send(&self, to: &str, subject: &str, body: String) -> bool {
        match self {
            Self::Smtp { transport, from, log_codes } => {
                let Ok(to) = to.parse::<Mailbox>() else { return false };
                let Ok(msg) = Message::builder().from(from.clone()).to(to).subject(subject).body(body) else { return false };
                match transport.send(msg).await {
                    Ok(_) => true,
                    Err(e) => {
                        let code = e.status().map(|c| c.to_string());
                        if *log_codes {
                            tracing::error!(smtp_code = code.as_deref().unwrap_or("ulanish"), "xat yuborilmadi");
                        } else {
                            tracing::error!("xat yuborilmadi");
                        }
                        false
                    }
                }
            }
            #[cfg(test)]
            Self::Memory(sent) => {
                sent.lock().unwrap().push((to.to_string(), body));
                true
            }
        }
    }
}
