---
name: telegram-notifier
description: Ota-onaga Telegram xabarnoma tizimi (backend/crates/notifier) — TDLib orqali matn va ovozli xabar, TTS sozlash, login, navbat va xatolarni tuzatish. Xabarnomalar, Telegram yoki ovoz bilan bog'liq har qanday ishda ishlating.
---

# Telegram notifier (TDLib + TTS)

## Qanday ishlaydi

`api` yo'qlamada `absent` bo'lganda `notification_jobs` ga yozadi → `notifier run` navbatni
`FOR UPDATE SKIP LOCKED` bilan oladi → qabul qiluvchini topadi → matn yuboradi → TTS bilan ovoz yasab voice note yuboradi →
`MessageSendSucceeded` update'ini kutadi → `sent`. Xato bo'lsa eksponensial qayta urinish (1, 2, 4… daqiqa), `MAX_ATTEMPTS` dan keyin `failed`.

Bot API emas, **TDLib (user account)** — ota-ona botga /start bosishi shart emas.

## Qabul qiluvchini topish tartibi (`telegram.rs::resolve`)

1. `parent_contacts.telegram_user_id` (avval topilgan bo'lsa, keshlangan)
2. `searchPublicChat(username)` — faqat shaxsiy akkaunt bo'lsa
3. `importContacts(phone)` → `createPrivateChat` (raqam Telegram'da bo'lmasa yoki maxfiylik yopiq bo'lsa — xato)

## Birinchi sozlash

```bash
# 1) my.telegram.org → API development tools → api_id, api_hash → backend/.env
# 2) Tizim kutubxonalari (oldindan yig'ilgan TDLib libc++ ga bog'liq):
sudo apt install -y libc++1 libc++abi1 ffmpeg
# 3) Markaz akkauntiga bir marta kirish (kod Telegram'ga keladi):
cd backend && cargo run -p notifier -- login
# 4) Sinov:
cargo run -p notifier -- tts "Assalomu alaykum"     # ./data/voice/test.ogg
cargo run -p notifier -- send-test @username
# 5) Doimiy ishlatish:
cargo run --release -p notifier -- run
```

## TTS provayderlari (`TTS_PROVIDER`)

- `azure` — Azure Speech, o'zbek neural ovozlari `uz-UZ-MadinaNeural` (ayol), `uz-UZ-SardorNeural` (erkak).
  To'g'ridan-to'g'ri `ogg-48khz-16bit-mono-opus` qaytaradi. Kerak: `AZURE_SPEECH_KEY`, `AZURE_SPEECH_REGION`.
- `command` — lokal/bepul: `TTS_COMMAND` matnni stdin'dan oladi va `{out}` ga WAV yozadi; notifier ffmpeg bilan OGG/Opus ga o'giradi.
  Tayyor misol: `scripts/mms_tts.py` (Meta MMS, `facebook/mms-tts-uzb-script_latin`, internetsiz ishlaydi).
- `service` — loyihadagi lokal `tts/` servisi (edge-tts, bepul): `POST {TTS_URL}/say` mp3 qaytaradi, notifier OGG/Opus ga o'giradi.
  Servis matnni ovozga berishdan oldin tozalaydi (`tts/speech.py`): `12:30` → "12 30", telefondagi chiziqchalar, qavs, tirnoq va boshqa belgilar aytilmaydi.
- `none` — faqat matn.

Ovoz xabardan OLDIN tayyorlanadi (`worker::process`): TTS yiqilsa matn yuborilmaydi va qayta urinishda takrorlanmaydi.

Telegram voice note talabi: OGG konteyner + Opus kodek + mono. Boshqa formatda yuborilsa "audio fayl" bo'lib ketadi.

## Spam / blok xavfi

User-akkaunt orqali notanish odamlarga yozish Telegram spam-filtriga tushishi mumkin:
- markaz uchun **alohida raqam**, profil rasmi va ism to'ldirilgan bo'lsin;
- `SEND_INTERVAL_SECS` ≥ 3; kuniga yuzlab yangi kontaktga yozmang;
- ota-onaga ro'yxatdan o'tishda markaz raqamini kontaktga saqlash yoki bir marta yozib qo'yishni so'rang.
- `PEER_FLOOD` / `FLOOD_WAIT_X` xatosi chiqsa — interval va hajmni kamaytiring.

## Diagnostika

- Admin panel → "Ota-ona xabarlari": status, `last_error`, "Qayta" tugmasi.
- `RUST_LOG=notifier=debug cargo run -p notifier -- run`
- `error while loading shared libraries: libc++.so.1` → `sudo apt install libc++1 libc++abi1`.
- "avtorizatsiya qilinmagan" → `cargo run -p notifier -- login` (sessiya `TDLIB_DIR` da).
