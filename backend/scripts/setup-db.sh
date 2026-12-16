#!/usr/bin/env bash
# =====================================================================
#  Lokal PostgreSQL'da loyiha uchun alohida foydalanuvchi va baza yaratadi,
#  backend/.env dagi DATABASE_URL ni yangilaydi va ulanishni tekshiradi.
#
#    bash backend/scripts/setup-db.sh
#
#  Qayta ishga tushirish xavfsiz: foydalanuvchi bor bo'lsa paroli yangilanadi,
#  baza bor bo'lsa ma'lumotlarga tegilmaydi.
#
#  Superuser sifatida qanday ulaniladi (shu tartibda sinab ko'riladi):
#    1) sudo -u postgres psql   (Ubuntu/Debian standarti, parol so'ralmaydi — faqat sudo paroli)
#    2) PG_SUPERUSER / PG_SUPERPASS muhit o'zgaruvchilari yoki terminalda so'raladi
#
#  Sozlash: DB_NAME (default training_center), DB_USER (default training_center),
#           DB_HOST (default localhost), DB_PORT (default 5432)
# =====================================================================
set -euo pipefail
cd "$(dirname "$0")/.."   # backend/

DB_NAME=${DB_NAME:-training_center}
DB_USER=${DB_USER:-training_center}
DB_HOST=${DB_HOST:-localhost}
DB_PORT=${DB_PORT:-5432}
export PGOPTIONS="-c client_min_messages=warning"   # NOTICE xabarlarini yashirish

if [ -t 1 ]; then G=$'\e[32m' Y=$'\e[33m' R=$'\e[31m' B=$'\e[1m' N=$'\e[0m'; else G="" Y="" R="" B="" N=""; fi
ok() { echo "  ${G}✓${N} $*"; }
die() {
  echo "  ${R}✗ $*${N}" >&2
  exit 1
}

command -v psql >/dev/null || die "psql topilmadi: sudo apt install postgresql-client"

echo "${B}PostgreSQL sozlanmoqda${N} (${DB_HOST}:${DB_PORT}, baza: ${DB_NAME}, foydalanuvchi: ${DB_USER})"

# ---------- superuser ulanishini topish ----------
SU=()
if command -v sudo >/dev/null && sudo -u postgres psql -p "$DB_PORT" -Atqc "select 1" >/dev/null 2>&1; then
  SU=(sudo -u postgres env "PGOPTIONS=$PGOPTIONS" psql -p "$DB_PORT" -v ON_ERROR_STOP=1 -Atq)
  ok "superuser: sudo -u postgres"
else
  PG_SUPERUSER=${PG_SUPERUSER:-postgres}
  if [ -z "${PG_SUPERPASS:-}" ]; then
    echo "  ${Y}sudo -u postgres ishlamadi.${N} PostgreSQL superuser ma'lumotlarini kiriting."
    read -r -p "  Superuser [${PG_SUPERUSER}]: " input
    PG_SUPERUSER=${input:-$PG_SUPERUSER}
    read -r -s -p "  ${PG_SUPERUSER} paroli: " PG_SUPERPASS
    echo
  fi
  export PGPASSWORD=$PG_SUPERPASS
  SU=(psql -h "$DB_HOST" -p "$DB_PORT" -U "$PG_SUPERUSER" -d postgres -v ON_ERROR_STOP=1 -Atq)
  "${SU[@]}" -c "select 1" >/dev/null 2>&1 || die "Superuser bilan ulanib bo'lmadi (login/parolni tekshiring)"
  ok "superuser: ${PG_SUPERUSER}"
fi

# ---------- foydalanuvchi va baza ----------
DB_PASS=$(head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n')   # URL uchun xavfsiz (hex)

if [ "$("${SU[@]}" -c "select 1 from pg_roles where rolname = '${DB_USER}'")" = "1" ]; then
  "${SU[@]}" -c "alter role \"${DB_USER}\" with login password '${DB_PASS}'" >/dev/null
  ok "foydalanuvchi mavjud edi — yangi parol o'rnatildi"
else
  "${SU[@]}" -c "create role \"${DB_USER}\" with login password '${DB_PASS}'" >/dev/null
  ok "foydalanuvchi yaratildi"
fi

if [ "$("${SU[@]}" -c "select 1 from pg_database where datname = '${DB_NAME}'")" = "1" ]; then
  "${SU[@]}" -c "alter database \"${DB_NAME}\" owner to \"${DB_USER}\"" >/dev/null
  ok "baza mavjud edi — egasi ${DB_USER} qilindi (ma'lumotlar saqlanadi)"
else
  "${SU[@]}" -c "create database \"${DB_NAME}\" owner \"${DB_USER}\" encoding 'UTF8' template template0" >/dev/null
  ok "baza yaratildi"
fi
# Migratsiya talab qiladigan kengaytma (superuser bilan, oldindan)
"${SU[@]}" -d "$DB_NAME" -c "create extension if not exists pgcrypto" >/dev/null
"${SU[@]}" -d "$DB_NAME" -c "alter schema public owner to \"${DB_USER}\"" >/dev/null 2>&1 || true
ok "pgcrypto kengaytmasi"

# ---------- .env ----------
URL="postgres://${DB_USER}:${DB_PASS}@${DB_HOST}:${DB_PORT}/${DB_NAME}"
[ -f .env ] || cp .env.example .env
if grep -q '^DATABASE_URL=' .env; then
  sed -i.bak "s|^DATABASE_URL=.*|DATABASE_URL=${URL}|" .env && rm -f .env.bak
else
  echo "DATABASE_URL=${URL}" >>.env
fi
chmod 600 .env
ok "backend/.env → DATABASE_URL yangilandi"

# ---------- tekshirish ----------
PGPASSWORD=$DB_PASS psql "postgres://${DB_USER}@${DB_HOST}:${DB_PORT}/${DB_NAME}" -Atqc "select 1" >/dev/null 2>&1 \
  || die "Yangi foydalanuvchi bilan ulanib bo'lmadi. pg_hba.conf da ${DB_HOST} uchun parolli (scram-sha-256/md5) kirish yoqilganini tekshiring."
ok "ulanish ishlayapti"
if [ -z "${FROM_START:-}" ]; then
  echo
  echo "  Tayyor. Endi: ${B}./start.sh${N}"
fi
