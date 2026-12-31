# Serverga qo'yish (Nginx + systemd)

Ubuntu 22.04/24.04 server uchun. Docker ishlatilmaydi.

```
internet ─▶ Nginx :80/:443
             ├─ example.uz        ─▶ landing (Next.js)   127.0.0.1:3000
             ├─ panel.example.uz  ─▶ admin/dist (fayllar)
             └─ /api/...          ─▶ Rust API            127.0.0.1:8080
                                      ├─ PostgreSQL 5432, Redis 6379
                                      └─ TTS 127.0.0.1:8090 (tashqariga yopiq)
             notifier (Telegram) — port ochmaydi
```

Quyida `example.uz` va `panel.example.uz` o'rniga o'z domeningizni yozing. Ikkala domenning DNS `A` yozuvi
server IP'siga qaratilgan bo'lishi kerak. Server: kamida 2 CPU, 4 GB RAM (Rust release yig'ish uchun; 2 GB bo'lsa swap qo'shing).

## 1. Dasturlar

```bash
sudo apt update
```
```bash
sudo apt install -y nginx postgresql redis-server ffmpeg python3-venv git curl build-essential pkg-config libssl-dev ufw certbot python3-certbot-nginx
```

Node.js 20+ (`/usr/bin/node` bo'lishi kerak — NodeSource paketidan) va Rust (`rustup`, 3-qadamdagi foydalanuvchi nomidan).

## 2. Firewall

Faqat SSH va veb ochiq qoladi; 8080, 8090, 3000, 5432, 6379 tashqaridan yopiq.

```bash
sudo ufw allow OpenSSH && sudo ufw allow 'Nginx Full' && sudo ufw enable
```

## 3. Foydalanuvchi va kod

```bash
sudo adduser --disabled-password --gecos "" trainingcenter
```
```bash
sudo mkdir -p /opt/training-center && sudo chown trainingcenter: /opt/training-center
```
```bash
sudo -u trainingcenter git clone https://github.com/Obuljon/training-center-it-park.git /opt/training-center
```

Deploy skripti servislarni qayta ishga tushira olishi uchun (faqat shu buyruqqa ruxsat):

```bash
echo 'trainingcenter ALL=(root) NOPASSWD: /usr/bin/systemctl restart tc-*' | sudo tee /etc/sudoers.d/trainingcenter && sudo chmod 440 /etc/sudoers.d/trainingcenter
```

Rust'ni o'rnating:

```bash
sudo -iu trainingcenter bash -c 'curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y'
```

## 4. Baza

`setup-db.sh` `sudo -u postgres` so'raydi, `trainingcenter` da esa bu huquq yo'q. Shuning uchun bazani o'zingizning
(sudo huquqli) foydalanuvchingizdan yarating:

```bash
cd /opt/training-center && sudo -u trainingcenter cp backend/.env.example backend/.env
```
```bash
DB_PASS=$(openssl rand -hex 24)
sudo -u postgres psql -c "CREATE ROLE training_center LOGIN PASSWORD '$DB_PASS'"
sudo -u postgres createdb -O training_center training_center
sudo sed -i "s|^DATABASE_URL=.*|DATABASE_URL=postgres://training_center:$DB_PASS@localhost:5432/training_center|" backend/.env
unset DB_PASS
```

Jadvallar API birinchi ishga tushganda o'zi yaratiladi.

## 5. Sozlamalar

`sudo -u trainingcenter nano /opt/training-center/backend/.env` — quyidagilarni albatta o'zgartiring:

| Kalit | Qiymat |
|---|---|
| `BIND_ADDR` | `127.0.0.1:8080` |
| `TRUST_PROXY` | `1` |
| `JWT_SECRET` | `openssl rand -hex 32` natijasi |
| `SECRETS_KEY` | yana bir `openssl rand -hex 32` (keyin **o'zgartirmang**) |
| `CORS_ORIGINS` | `https://panel.example.uz,https://example.uz` |
| `OWNER_PASSWORD` | o'zingizning kuchli parolingiz (birinchi ishga tushishdan **oldin**) |
| `TTS_TOKEN` | `openssl rand -hex 24` |

```bash
sudo chmod 600 /opt/training-center/backend/.env
```

Landing uchun `/opt/training-center/landing/.env.local`:

```bash
printf 'API_URL=http://127.0.0.1:8080\nSITE_URL=https://example.uz\n' | sudo -u trainingcenter tee /opt/training-center/landing/.env.local
```

## 6. Servislar va birinchi yig'ish

```bash
sudo cp /opt/training-center/deploy/systemd/tc-*.service /etc/systemd/system/ && sudo systemctl daemon-reload
```
```bash
sudo systemctl enable tc-api tc-tts tc-landing
```
```bash
sudo -iu trainingcenter bash /opt/training-center/deploy/deploy.sh
```

Birinchi yig'ish bir necha daqiqa davom etadi.

## 7. Nginx va HTTPS

```bash
sudo cp /opt/training-center/deploy/nginx/training-center.conf /etc/nginx/sites-available/training-center
```
```bash
sudo sed -i 's/example\.uz/SIZNING-DOMEN.uz/g' /etc/nginx/sites-available/training-center
```
```bash
sudo ln -s /etc/nginx/sites-available/training-center /etc/nginx/sites-enabled/ && sudo rm -f /etc/nginx/sites-enabled/default
```
```bash
sudo nginx -t && sudo systemctl reload nginx
```

HTTPS (certbot sozlamaga 443 blokini va HTTP→HTTPS yo'naltirishni o'zi qo'shadi, sertifikatni o'zi yangilaydi):

```bash
sudo certbot --nginx -d SIZNING-DOMEN.uz -d www.SIZNING-DOMEN.uz -d panel.SIZNING-DOMEN.uz --redirect
```

Login va parollar faqat HTTPS orqali yuborilishi kerak — sertifikatsiz panelga kirmang.

## 8. Telegram xabarnomalari (ixtiyoriy)

`backend/.env` da `TG_API_ID`, `TG_API_HASH` va `TELEGRAM_ENABLED=true` qiling, so'ng:

```bash
sudo systemctl enable tc-notifier && sudo -iu trainingcenter bash /opt/training-center/deploy/deploy.sh
```

Akkaunt paneldan ulanadi: Sozlamalar → Telegram akkaunt. Eski tizimda (glibc < 2.38) oldin
`bash backend/scripts/build-tdlib.sh` ni bajaring.

## Yangilash

```bash
sudo -iu trainingcenter bash -c 'cd /opt/training-center && git pull && bash deploy/deploy.sh'
```

`deploy/nginx` yoki `deploy/systemd` fayllari o'zgargan bo'lsa, 6–7-qadamlardagi nusxalashni qaytaring
(certbot qo'shgan qatorlar ustidan yozilmasin — Nginx faylini qo'lda tahrirlang).

## Zaxira nusxa

Kunlik baza nusxasi (`sudo crontab -u postgres -e`):

```
0 3 * * * pg_dump -Fc training_center > /var/lib/postgresql/tc-$(date +\%u).dump
```

Bazadan tashqari `backend/.env` (ayniqsa `SECRETS_KEY`) va `backend/data/` (Telegram sessiyasi, audio fayllar) ni ham
boshqa joyga nusxalab qo'ying.

`STORAGE_DRIVER=local` bo'lsa, suratlar va audio `backend/data/storage/` da turadi — zaxiraga albatta kiradi.

## Fayl ombori: Cloudflare R2 (ixtiyoriy)

1. Cloudflare'da **R2 Object Storage** ni yoqing, ikkita bucket yarating: `tc-public`, `tc-private`.
2. **Manage R2 API Tokens** → **Object Read & Write**, faqat shu ikki bucket uchun.
3. `backend/.env`: `STORAGE_DRIVER=s3`, `S3_ENDPOINT=https://<account_id>.r2.cloudflarestorage.com`,
   `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY` (namuna: `backend/.env.example`).
4. API'ni qayta ishga tushiring. Lokal ombordagi **audio** avtomatik nusxalanadi. Suratlar nusxalanmaydi:
   `backend/data/storage/public/img/` ni `tc-public` ga `img/` papkasi bilan qo'lda yuklang.
5. `S3_PUBLIC_URL` — faqat `tc-public` ga o'z domeningizni ulagandan keyin. `tc-private` ni hech qachon ochiq qilmang.

## Tekshirish va xatolar

```bash
systemctl status 'tc-*'
```
```bash
journalctl -u tc-api -n 100 --no-pager
```

| Belgisi | Sababi |
|---|---|
| `502 Bad Gateway` | servis ishlamayapti — `journalctl -u tc-api` / `tc-landing` |
| Panel ochiladi, so'rovlar 404/CORS | `CORS_ORIGINS` yoki Nginx `location /api/` |
| Agent chati ulanmaydi | Nginx'da `location = /api/agent/ws` (WebSocket sarlavhalari) |
| Hamma foydalanuvchi bitta limitga tushadi | `TRUST_PROXY=1` qo'yilmagan |
| Fayl yuklashda `413` | `client_max_body_size` |
