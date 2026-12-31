//! Matnni ovozga aylantirish (TTS) va Telegram voice note formatiga (OGG/Opus) keltirish.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
};

use anyhow::{Context, bail};
use tokio::{io::AsyncWriteExt, process::Command};

use crate::config::TtsConfig;

pub struct VoiceFile {
    pub path: PathBuf,
    pub duration_secs: i32,
}

pub struct Tts {
    cfg: TtsConfig,
    http: reqwest::Client,
    dir: PathBuf,
}

impl Tts {
    pub fn new(cfg: TtsConfig, dir: PathBuf) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        Ok(Self {
            cfg,
            http: reqwest::Client::new(),
            dir,
        })
    }

    pub fn enabled(&self) -> bool {
        !matches!(self.cfg, TtsConfig::None)
    }

    /// `name` — fayl nomi uchun (masalan, job id)
    /// `lang`: "uz" | "ru" | "en" — ovoz shu tilga qarab tanlanadi
    pub async fn synthesize(&self, text: &str, lang: &str, name: &str) -> anyhow::Result<VoiceFile> {
        let ogg = self.dir.join(format!("{name}.ogg"));
        match &self.cfg {
            TtsConfig::None => bail!("TTS o'chirilgan (TTS_PROVIDER=none)"),
            TtsConfig::Azure {
                key,
                region,
                voice_uz,
                voice_ru,
                voice_en,
            } => {
                let (voice, xml_lang) = match lang {
                    "ru" => (voice_ru, "ru-RU"),
                    "en" => (voice_en, "en-US"),
                    _ => (voice_uz, "uz-UZ"),
                };
                let ssml = format!(
                    "<speak version='1.0' xml:lang='{xml_lang}'><voice name='{voice}'><prosody rate='-5%'>{}</prosody></voice></speak>",
                    xml_escape(text)
                );
                let resp = self
                    .http
                    .post(format!(
                        "https://{region}.tts.speech.microsoft.com/cognitiveservices/v1"
                    ))
                    .header("Ocp-Apim-Subscription-Key", key)
                    .header("Content-Type", "application/ssml+xml")
                    // To'g'ridan-to'g'ri Telegram voice formatida (OGG/Opus)
                    .header("X-Microsoft-OutputFormat", "ogg-48khz-16bit-mono-opus")
                    .header("User-Agent", "training-center-notifier")
                    .body(ssml)
                    .send()
                    .await
                    .context("Azure TTS so'rovi")?;
                if !resp.status().is_success() {
                    bail!(
                        "Azure TTS xatosi: {} {}",
                        resp.status(),
                        resp.text().await.unwrap_or_default()
                    );
                }
                tokio::fs::write(&ogg, resp.bytes().await?).await?;
            }
            TtsConfig::Service { url, token } => {
                let mut req = self
                    .http
                    .post(format!("{}/say", url.trim_end_matches('/')))
                    .timeout(std::time::Duration::from_secs(90))
                    .json(&serde_json::json!({ "lang": lang, "text": text }));
                if let Some(t) = token {
                    req = req.header("X-TTS-Token", t);
                }
                let resp = req.send().await.context("TTS servisiga ulanib bo'lmadi (tts/ ishlayaptimi?)")?;
                if !resp.status().is_success() {
                    bail!("TTS servis xatosi: {}", resp.status());
                }
                let mp3 = self.dir.join(format!("{name}.mp3"));
                tokio::fs::write(&mp3, resp.bytes().await?).await?;
                let r = to_ogg_opus(&mp3, &ogg).await;
                let _ = tokio::fs::remove_file(&mp3).await;
                r?;
            }
            TtsConfig::Command { cmd } => {
                let wav = self.dir.join(format!("{name}.wav"));
                let cmdline = cmd.replace("{out}", &wav.to_string_lossy()).replace("{lang}", lang);
                let mut child = Command::new("sh")
                    .arg("-c")
                    .arg(&cmdline)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .spawn()
                    .with_context(|| format!("TTS_COMMAND ishga tushmadi: {cmdline}"))?;
                child.stdin.take().unwrap().write_all(text.as_bytes()).await?;
                let out = child.wait_with_output().await?;
                if !out.status.success() {
                    bail!("TTS_COMMAND xato: {}", String::from_utf8_lossy(&out.stderr));
                }
                to_ogg_opus(&wav, &ogg).await?;
                let _ = tokio::fs::remove_file(&wav).await;
            }
        }
        let duration_secs = probe_duration(&ogg).await.unwrap_or(0);
        Ok(VoiceFile {
            path: ogg,
            duration_secs,
        })
    }

    /// Bir kundan eski ovozli fayllarni o'chiradi
    pub async fn cleanup_old(&self) {
        let Ok(mut rd) = tokio::fs::read_dir(&self.dir).await else {
            return;
        };
        while let Ok(Some(e)) = rd.next_entry().await {
            let old = e
                .metadata()
                .await
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age.as_secs() > 86_400);
            if old {
                let _ = tokio::fs::remove_file(e.path()).await;
            }
        }
    }
}

/// Telegram voice note: OGG konteyner, Opus kodek, mono
async fn to_ogg_opus(input: &Path, output: &Path) -> anyhow::Result<()> {
    let st = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(input)
        .args([
            "-ac",
            "1",
            "-ar",
            "48000",
            "-c:a",
            "libopus",
            "-b:a",
            "32k",
            "-application",
            "voip",
        ])
        .arg(output)
        .status()
        .await
        .context("ffmpeg topilmadi — o'rnating: sudo apt install ffmpeg")?;
    if !st.success() {
        bail!("ffmpeg OGG/Opus ga o'gira olmadi");
    }
    Ok(())
}

async fn probe_duration(path: &Path) -> anyhow::Result<i32> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(path)
        .output()
        .await?;
    let secs: f64 = String::from_utf8_lossy(&out.stdout).trim().parse()?;
    Ok(secs.ceil() as i32)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}
