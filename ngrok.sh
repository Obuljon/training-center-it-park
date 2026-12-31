#!/usr/bin/env bash
# =====================================================================
#  Loyihani ngrok orqali vaqtincha internetga ochish (bitta buyruq):
#
#    bash ngrok.sh
#
#  start.sh (API, panel, ovoz, notifier) + landing + Nginx "darvoza" + ngrok.
#  Tashqi manzil: /uz /ru /en → landing, qolgani → boshqaruv paneli.
#  O'zgarmas manzil: backend/.env ga `NGROK_DOMAIN=nom.ngrok-free.app` yozing
#  (domen: https://dashboard.ngrok.com/domains — bepul akkauntga bitta beriladi).
#  To'xtatish: Ctrl+C (hammasi birga to'xtaydi). Loglar: ./logs/
#
#  Bir marta kerak: ngrok o'rnatilgan va `ngrok config add-authtoken ...` qilingan bo'lishi.
#  Bu ko'rsatish uchun; doimiy ishlatish uchun — docs/deploy.md.
# =====================================================================
set -euo pipefail
cd "$(dirname "$0")"
ROOT=$(pwd)
PORT=18080
DOMAIN=${NGROK_DOMAIN:-$(sed -n 's/^NGROK_DOMAIN=//p' backend/.env 2>/dev/null | tail -1 | tr -d '"'"'"' \r')}
DOMAIN=${DOMAIN#https://}
DOMAIN=${DOMAIN%/}

die() { echo "✗ $*" >&2; exit 1; }
busy() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

NGROK=$(command -v ngrok || echo "$HOME/.local/bin/ngrok")
[ -x "$NGROK" ] || die "ngrok topilmadi"
"$NGROK" config check >/dev/null 2>&1 || die "ngrok tokeni yo'q: $NGROK config add-authtoken <TOKEN>"
command -v nginx >/dev/null || die "nginx topilmadi (sudo apt install -y nginx)"
for p in 8080 5173 3000 $PORT; do
  busy "$p" && die "Port $p band — loyiha allaqachon ishlab turgan bo'lishi mumkin, avval uni to'xtating"
done

PIDS=()
cleanup() {
  trap '' INT TERM HUP
  echo
  echo "▶ To'xtatilmoqda..."
  for pid in "${PIDS[@]}"; do kill -TERM "$pid" 2>/dev/null || true; done
  wait 2>/dev/null || true
  echo "✓ Hammasi to'xtadi"
}
trap cleanup EXIT
trap 'exit 130' INT TERM HUP

GW="$ROOT/logs/gateway"
mkdir -p "$GW"

echo "▶ Panel va landing yig'ilmoqda..."
[ -d admin/node_modules ] || (cd admin && npm ci --no-audit --no-fund)
[ -d landing/node_modules ] || (cd landing && npm ci --no-audit --no-fund)
(cd admin && npm run build) >logs/admin-build.log 2>&1 || die "panel yig'ilmadi — logs/admin-build.log"
(cd landing && npm run build) >logs/landing-build.log 2>&1 || die "landing yig'ilmadi — logs/landing-build.log"

echo "▶ API va servislar (birinchi marta bir necha daqiqa)..."
TRUST_PROXY=1 bash start.sh --no-landing </dev/null >logs/start.log 2>&1 &
START=$!
PIDS+=("$START")
until curl -fs -o /dev/null http://127.0.0.1:8080/health; do
  kill -0 "$START" 2>/dev/null || die "API ishga tushmadi — logs/start.log va logs/api.log"
  sleep 2
done

(cd landing && exec node node_modules/next/dist/bin/next start -H 127.0.0.1 -p 3000) >logs/landing.log 2>&1 &
PIDS+=($!)

cat >"$GW/nginx.conf" <<EOF
pid $GW/nginx.pid;
error_log $GW/error.log;
events {}
http {
  include /etc/nginx/mime.types;
  access_log off;
  server_tokens off;
  client_body_temp_path $GW/body;
  proxy_temp_path $GW/proxy;
  fastcgi_temp_path $GW/fastcgi;
  uwsgi_temp_path $GW/uwsgi;
  scgi_temp_path $GW/scgi;
  map \$http_upgrade \$conn { default upgrade; '' ''; }
  server {
    listen 127.0.0.1:$PORT;
    root "$ROOT/admin/dist";
    client_max_body_size 12m;
    proxy_http_version 1.1;
    proxy_set_header Host \$host;
    proxy_set_header X-Forwarded-For \$http_x_forwarded_for;
    proxy_set_header X-Forwarded-Proto https;
    proxy_set_header X-Forwarded-Host \$host;
    proxy_set_header Upgrade \$http_upgrade;
    proxy_set_header Connection \$conn;
    add_header X-Robots-Tag "noindex, nofollow" always;
    location /api/ { proxy_pass http://127.0.0.1:8080; proxy_read_timeout 3600s; }
    location ~ ^/(uz|ru|en)(/|\$) { proxy_pass http://127.0.0.1:3000; }
    location /_next/ { proxy_pass http://127.0.0.1:3000; }
    location /brand/ { proxy_pass http://127.0.0.1:3000; }
    location / { try_files \$uri \$uri/ /index.html; }
  }
}
EOF
nginx -p "$GW" -c "$GW/nginx.conf" -g 'daemon off;' 2>>"$GW/error.log" &
PIDS+=($!)
sleep 2
busy $PORT || die "Nginx ishga tushmadi — logs/gateway/error.log"

echo "▶ ngrok — manzil \"Forwarding\" qatorida. Landing: <manzil>/uz, panel: <manzil>/login"
sleep 3
if [ -n "$DOMAIN" ]; then
  "$NGROK" http --url="https://$DOMAIN" $PORT
else
  "$NGROK" http $PORT
fi
