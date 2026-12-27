#!/usr/bin/env bash
# Serverda yig'ish va qayta ishga tushirish (birinchi o'rnatish va har yangilanish).
#   cd /opt/training-center && git pull && bash deploy/deploy.sh
# `trainingcenter` foydalanuvchisi nomidan bajariladi; servislarni qayta yuklash uchun sudo so'raydi.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)

[ -f backend/.env ] || { echo "backend/.env yo'q — docs/deploy.md ga qarang" >&2; exit 1; }
[ -f landing/.env.local ] || { echo "landing/.env.local yo'q — docs/deploy.md ga qarang" >&2; exit 1; }
if grep -qE '^OWNER_PASSWORD="?owner12345"?$|^JWT_SECRET=almashtiring' backend/.env; then
  echo "backend/.env da default OWNER_PASSWORD yoki JWT_SECRET turibdi — almashtiring" >&2
  exit 1
fi

tg=$(grep -E '^TELEGRAM_ENABLED=' backend/.env | tail -1 | cut -d= -f2- | tr -d '"' || true)

echo "▶ API"
(cd backend && cargo build --release -p api)
if [[ "$tg" =~ ^(1|true|yes)$ ]]; then
  echo "▶ Notifier"
  flags=()
  if [ -f backend/data/tdlib-build/install/lib/libtdjson.so.1.8.61 ]; then
    export LOCAL_TDLIB_PATH="$ROOT/backend/data/tdlib-build/install"
    flags=(--no-default-features --features local-tdlib)
  fi
  (cd backend && cargo build --release -p notifier "${flags[@]}")
fi

echo "▶ Ovoz servisi"
[ -x tts/.venv/bin/pip ] || python3 -m venv tts/.venv
tts/.venv/bin/pip install -q -r tts/requirements.txt
mkdir -p backend/data/audio tts/.cache

echo "▶ Panel"
(cd admin && npm ci --no-audit --no-fund && npm run build)
echo "▶ Landing"
(cd landing && npm ci --no-audit --no-fund && npm run build)

echo "▶ Servislar"
units=(tc-api tc-tts tc-landing)
[[ "$tg" =~ ^(1|true|yes)$ ]] && units+=(tc-notifier)
sudo systemctl restart "${units[@]}"
sleep 3
systemctl --no-pager --lines=0 status "${units[@]}" | grep -E "●|Active:"
curl -fsS http://127.0.0.1:8080/health && echo " — API ishlayapti"
