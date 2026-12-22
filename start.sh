#!/usr/bin/env bash
# =====================================================================
#  IT Park o'quv markazi — butun tizimni bitta buyruq bilan ishga tushirish
#
#    ./start.sh                  # baza + API + panel + landing (+ notifier, agar sozlangan bo'lsa)
#    ./start.sh --no-landing     # landing'siz
#    ./start.sh --no-notifier    # Telegram xabarnomalarsiz
#    ./start.sh --no-tts         # dars audiosi (ovoz servisi)siz
#    ./start.sh --release        # Rust'ni release rejimida yig'ish (tezroq ishlaydi, sekinroq yig'iladi)
#    ./start.sh --help
#
#  To'xtatish: Ctrl+C (hamma jarayonlar birga to'xtaydi; PostgreSQL va Redis ishlab qoladi).
#  Loglar: ./logs/*.log
# =====================================================================
set -euo pipefail
cd "$(dirname "$0")"
ROOT=$(pwd)

API_PORT=8080
ADMIN_PORT=5173
LANDING_PORT=3000
TTS_PORT=8090
DB_PORT=5432

WITH_LANDING=1
WITH_NOTIFIER=auto
WITH_TTS=1
CARGO_PROFILE=()
for arg in "$@"; do
  case "$arg" in
    --no-landing) WITH_LANDING=0 ;;
    --no-notifier) WITH_NOTIFIER=0 ;;
    --notifier) WITH_NOTIFIER=1 ;;
    --no-tts) WITH_TTS=0 ;;
    --release) CARGO_PROFILE=(--release) ;;
    -h | --help)
      sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "Noma'lum parametr: $arg (./start.sh --help)" >&2
      exit 1
      ;;
  esac
done

# ---------- chiroyli chiqish ----------
if [ -t 1 ]; then
  B=$'\e[1m' DIM=$'\e[2m' R=$'\e[31m' G=$'\e[32m' Y=$'\e[33m' BL=$'\e[34m' M=$'\e[35m' C=$'\e[36m' N=$'\e[0m'
else
  B="" DIM="" R="" G="" Y="" BL="" M="" C="" N=""
fi
step() { echo "${B}${BL}▶${N} ${B}$*${N}"; }
ok() { echo "  ${G}✓${N} $*"; }
warn() { echo "  ${Y}!${N} $*"; }
die() {
  echo "  ${R}✗ $*${N}" >&2
  exit 1
}

port_busy() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

# .env qiymatini o'qish (eksport qilmasdan)
# Kalit .env da yo'q bo'lsa ham xato bermaydi (bo'sh qiymat): `set -e` + pipefail skriptni jimgina to'xtatmasin
env_get() { { grep -E "^$1=" backend/.env 2>/dev/null || true; } | tail -1 | cut -d= -f2- | sed -e 's/^"//' -e 's/"$//'; }

# ---------- 1. Talablar ----------
step "Talablarni tekshirish"
command -v cargo >/dev/null || die "Rust topilmadi — o'rnating: https://rustup.rs"
command -v node >/dev/null || die "Node.js topilmadi (20+ kerak)"
command -v npm >/dev/null || die "npm topilmadi"
NODE_MAJOR=$(node -p 'process.versions.node.split(".")[0]')
[ "$NODE_MAJOR" -ge 20 ] || die "Node.js 20+ kerak (hozir: $(node -v))"
ok "cargo $(cargo --version | cut -d' ' -f2), node $(node -v)"

for p in $API_PORT $ADMIN_PORT; do
  port_busy "$p" && die "Port $p band — avval o'sha dasturni to'xtating (lsof -i :$p)"
done
if [ "$WITH_LANDING" = 1 ] && port_busy $LANDING_PORT; then
  die "Port $LANDING_PORT band — to'xtating yoki ./start.sh --no-landing"
fi

# Eski versiyadan qolgan landing fayllari yangi app/[lang]/ tuzilmasi bilan to'qnashadi
for old in landing/app/page.tsx landing/app/layout.tsx landing/app/courses; do
  [ -e "$old" ] && rm -rf "$old" && echo "  eski fayl o'chirildi: $old"
done

# ---------- 2. Sozlamalar ----------
step "Sozlamalar (.env)"
if [ ! -f backend/.env ]; then
  cp backend/.env.example backend/.env
  # Har bir o'rnatish uchun alohida JWT siri
  SECRET=$(head -c 48 /dev/urandom | base64 | tr -d '\n/+=' | head -c 48)
  sed -i.bak "s|^JWT_SECRET=.*|JWT_SECRET=$SECRET|" backend/.env && rm -f backend/.env.bak
  ok "backend/.env yaratildi (JWT_SECRET avtomatik yaratildi)"
else
  ok "backend/.env mavjud"
fi
[ -f landing/.env.local ] || [ -f landing/.env ] || echo "API_URL=http://localhost:$API_PORT" >landing/.env.local

# ---------- 3. PostgreSQL (lokal, majburiy) ----------
step "PostgreSQL"
if port_busy $DB_PORT; then
  ok "localhost:$DB_PORT da ishlayapti"
else
  echo "  ${R}✗ PostgreSQL localhost:$DB_PORT da ishlamayapti.${N}" >&2
  if command -v pg_ctlcluster >/dev/null || command -v postgres >/dev/null || [ -d /etc/postgresql ]; then
    echo "  O'rnatilgan, lekin to'xtagan. Ishga tushiring:"
    echo "    sudo systemctl start postgresql"
    echo "    sudo systemctl enable postgresql   # kompyuter yonganda avtomatik"
  else
    echo "  O'rnatilmagan. Ubuntu/Debian:"
    echo "    sudo apt install -y postgresql"
    echo "    sudo systemctl enable --now postgresql"
  fi
  echo "  So'ng loyiha uchun foydalanuvchi va baza: bash backend/scripts/setup-db.sh"
  exit 1
fi

# ---------- 3b. Redis (lokal, ixtiyoriy) ----------
step "Redis"
REDIS_URL=$(env_get REDIS_URL || true)
if command -v redis-cli >/dev/null && [ "$(redis-cli -u "${REDIS_URL:-redis://127.0.0.1:6379}" ping 2>/dev/null)" = "PONG" ]; then
  ok "Redis javob beryapti (chat va login limitlari shu yerda saqlanadi)"
else
  warn "Redis topilmadi — limitlar API xotirasida ishlaydi (qayta ishga tushganda nollanadi)."
  echo "  O'rnatish: sudo apt install -y redis-server && sudo systemctl enable --now redis-server"
fi

# Login/parol to'g'riligini API'dan oldin tekshiramiz (aks holda API "password authentication failed" bilan yiqiladi)
DB_URL=$(env_get DATABASE_URL)
if command -v psql >/dev/null && [ -n "$DB_URL" ]; then
  if DB_ERR=$(psql "$DB_URL" -Atqc "select 1" 2>&1 >/dev/null); then
    ok "DATABASE_URL bilan ulanish ishlayapti"
  else
    warn "DATABASE_URL bilan ulanib bo'lmadi: $(echo "$DB_ERR" | grep -m1 -oE 'FATAL: .*|error: .*' || echo "$DB_ERR" | head -1)"
    if [ -t 0 ]; then
      read -r -p "  Loyiha uchun alohida PostgreSQL foydalanuvchisi va bazasi yaratilsinmi? [Y/n] " ans
      case "${ans:-y}" in
        [Yy]*) FROM_START=1 bash backend/scripts/setup-db.sh || die "Baza sozlanmadi" ;;
        *) die "Avval DATABASE_URL ni to'g'rilang yoki: bash backend/scripts/setup-db.sh" ;;
      esac
    else
      die "Bazani sozlang: bash backend/scripts/setup-db.sh"
    fi
  fi
fi

# ---------- 4. Bog'liqliklar ----------
step "Bog'liqliklar"
install_npm() {
  local dir=$1
  if [ ! -d "$dir/node_modules" ] || [ "$dir/package-lock.json" -nt "$dir/node_modules/.package-lock.json" ]; then
    echo "  $dir: npm install..."
    (cd "$dir" && npm install --no-audit --no-fund --loglevel=error) || die "$dir: npm install xato"
  fi
  ok "$dir"
}
install_npm admin
[ "$WITH_LANDING" = 1 ] && install_npm landing

# Ovoz servisi (tts/, Python + ffmpeg): dars matnini audioga aylantiradi. Ixtiyoriy — bo'lmasa audio yaratish o'chiq.
if [ "$WITH_TTS" = 1 ]; then
  if ! command -v python3 >/dev/null || ! command -v ffmpeg >/dev/null; then
    warn "Dars audiosi o'chiq: python3 yoki ffmpeg topilmadi (sudo apt install -y python3-venv ffmpeg)"
    WITH_TTS=0
  elif port_busy $TTS_PORT; then
    warn "Port $TTS_PORT band — dars audiosi uchun ovoz servisi ishga tushirilmaydi"
    WITH_TTS=0
  else
    if [ ! -x tts/.venv/bin/uvicorn ] || [ tts/requirements.txt -nt tts/.venv/.installed ]; then
      echo "  tts: Python bog'liqliklari o'rnatilmoqda..."
      if python3 -m venv tts/.venv >/dev/null 2>&1 && tts/.venv/bin/pip install -q -r tts/requirements.txt >/dev/null 2>&1; then
        touch tts/.venv/.installed
      else
        warn "Ovoz servisi bog'liqliklarini o'rnatib bo'lmadi (sudo apt install -y python3-venv) — dars audiosi o'chiq"
        WITH_TTS=0
      fi
    fi
    [ "$WITH_TTS" = 1 ] && ok "tts (Python, edge-tts)"
  fi
fi

# Notifier faqat TELEGRAM_ENABLED=true va TG_API_ID/TG_API_HASH berilgan bo'lsa ishga tushadi.
# Akkaunt ulanmagan bo'lsa ham ishlaydi: ulash paneldan (Sozlamalar → Telegram akkaunt).
# O'chiq bo'lsa — build ham, ishga tushirish ham yo'q, hech narsa so'ralmaydi.
case "$(env_get TELEGRAM_ENABLED)" in 1 | true | yes) TG_ENABLED=1 ;; *) TG_ENABLED=0 ;; esac
[ "$TG_ENABLED" = 0 ] && WITH_NOTIFIER=0
if [ "$WITH_NOTIFIER" = auto ]; then
  if [ -n "$(env_get TG_API_ID)" ] && [ -n "$(env_get TG_API_HASH)" ]; then
    WITH_NOTIFIER=1
  else
    WITH_NOTIFIER=0
  fi
fi

echo "  Rust yig'ilmoqda (birinchi marta bir necha daqiqa)..."
(cd backend && cargo build "${CARGO_PROFILE[@]}" -p api 2>&1 | grep -E "^(error|warning: unused)|Finished" || true)
TARGET_DIR=backend/target/$([ ${#CARGO_PROFILE[@]} -gt 0 ] && echo release || echo debug)
[ -x "$TARGET_DIR/api" ] || die "API yig'ilmadi — xatoni ko'rish: cd backend && cargo build -p api"
ok "Rust ($([ ${#CARGO_PROFILE[@]} -gt 0 ] && echo release || echo debug))"

# Notifier (TDLib). Tayyor kutubxona yangi glibc talab qiladi; eski tizimda shu kompyuterda yig'ilgani ishlatiladi
# (bash backend/scripts/build-tdlib.sh). Mos kelmasa notifier ishga tushirilmaydi: yiqilsa butun tizim to'xtab qolardi.
NOTIFIER_BLOCKED=""
if [ "$WITH_NOTIFIER" = 1 ]; then
  NOTIFIER_FLAGS=()
  LOCAL_TDLIB="$ROOT/backend/data/tdlib-build/install"
  if [ -f "$LOCAL_TDLIB/lib/libtdjson.so.1.8.61" ]; then
    export LOCAL_TDLIB_PATH="$LOCAL_TDLIB"
    NOTIFIER_FLAGS=(--no-default-features --features local-tdlib)
    ok "TDLib (shu kompyuterda yig'ilgan)"
  fi
  echo "  Notifier yig'ilmoqda..."
  (cd backend && cargo build "${CARGO_PROFILE[@]}" -p notifier "${NOTIFIER_FLAGS[@]}" 2>&1 | grep -E "^(error|warning: unused)|Finished" || true)
  if [ ! -x "$TARGET_DIR/notifier" ]; then
    NOTIFIER_BLOCKED="yig'ilmadi — xatoni ko'rish: cd backend && cargo build -p notifier"
  elif ldd "$TARGET_DIR/notifier" 2>&1 | grep -q "not found"; then
    NOTIFIER_BLOCKED="TDLib kutubxonasi bu tizimga mos emas (glibc/libc++). Yechim: bash backend/scripts/build-tdlib.sh, so'ng ./start.sh"
  fi
  if [ -n "$NOTIFIER_BLOCKED" ]; then
    WITH_NOTIFIER=0
  else
    ok "Notifier"
  fi
fi

# ---------- 5. Ishga tushirish ----------
mkdir -p logs
PIDS=()
STOPPING=0

# Jarayon va uning barcha avlodlarini (npm/node/next-server...) to'xtatadi
kill_tree() {
  local pid=$1 child
  for child in $(pgrep -P "$pid" 2>/dev/null); do kill_tree "$child"; done
  kill -TERM "$pid" 2>/dev/null || true
}

cleanup() {
  [ "$STOPPING" = 1 ] && return
  STOPPING=1
  echo
  step "To'xtatilmoqda..."
  for pid in "${PIDS[@]}"; do kill_tree "$pid"; done
  sleep 1
  # Hali ham tirik qolganlarini majburan
  for pid in "${PIDS[@]}"; do
    for child in $(pgrep -P "$pid" 2>/dev/null); do kill -KILL "$child" 2>/dev/null || true; done
  done
  wait 2>/dev/null || true
  ok "Hammasi to'xtadi. PostgreSQL va Redis tizim xizmati sifatida ishlashda davom etadi"
}
trap 'cleanup; exit 130' INT TERM
trap cleanup EXIT

# run <nom> <rang> <papka> <buyruq...> — chiqishni rangli prefiks bilan terminalga, rang kodlarisiz logs/<nom>.log ga yozadi
run() {
  local name=$1 color=$2 dir=$3
  shift 3
  : >"logs/$name.log"
  (
    cd "$dir"
    exec "$@"
  ) > >(tee >(sed -u $'s/\x1b\\[[0-9;?]*[A-Za-z]//g' >>"logs/$name.log") | sed -u "/^[[:space:]]*$/d; s/^/${color}$(printf '%-8s' "[$name]")${N} /") 2>&1 &
  PIDS+=($!)
}

wait_http() {
  local url=$1 secs=$2
  for _ in $(seq 1 "$secs"); do
    curl -fsS -o /dev/null "$url" 2>/dev/null && return 0
    sleep 1
  done
  return 1
}

step "Xizmatlar ishga tushmoqda"
run api "$C" backend "$ROOT/$TARGET_DIR/api"
wait_http "http://localhost:$API_PORT/health" 60 || die "API ishga tushmadi — logs/api.log ni ko'ring"
ok "API          http://localhost:$API_PORT"

run admin "$M" admin ./node_modules/.bin/vite --port $ADMIN_PORT --strictPort
if [ "$WITH_LANDING" = 1 ]; then
  run landing "$G" landing ./node_modules/.bin/next dev -p $LANDING_PORT
fi
if [ "$WITH_NOTIFIER" = 1 ]; then
  run notifier "$Y" backend "$ROOT/$TARGET_DIR/notifier" run
fi

if [ "$WITH_TTS" = 1 ]; then
  # Tayyor audio fayllar papkasi API va ovoz servisi uchun bir xil bo'lishi shart
  AUDIO_DIR_ENV=$(env_get AUDIO_DIR)
  AUDIO_DIR_ENV=${AUDIO_DIR_ENV:-./data/audio}
  case "$AUDIO_DIR_ENV" in /*) AUDIO_ABS=$AUDIO_DIR_ENV ;; *) AUDIO_ABS="$ROOT/backend/${AUDIO_DIR_ENV#./}" ;; esac
  run tts "$B" tts env TTS_AUDIO_DIR="$AUDIO_ABS" TTS_TOKEN="$(env_get TTS_TOKEN)" ./.venv/bin/uvicorn main:app --host 127.0.0.1 --port $TTS_PORT --log-level warning
fi

wait_http "http://localhost:$ADMIN_PORT" 60 && ok "Panel        http://localhost:$ADMIN_PORT" || warn "Panel sekin ishga tushyapti — logs/admin.log"
if [ "$WITH_LANDING" = 1 ]; then
  wait_http "http://localhost:$LANDING_PORT" 90 && ok "Landing      http://localhost:$LANDING_PORT" || warn "Landing sekin ishga tushyapti — logs/landing.log"
fi
if [ "$WITH_TTS" = 1 ]; then
  wait_http "http://127.0.0.1:$TTS_PORT/health" 30 && ok "Ovoz        http://127.0.0.1:$TTS_PORT (dars audiosi)" || warn "Ovoz servisi javob bermadi — logs/tts.log"
fi
if [ "$TG_ENABLED" = 0 ]; then
  warn "Telegram xabarnomalari o'chiq (TELEGRAM_ENABLED=false)"
elif [ "$WITH_NOTIFIER" = 1 ]; then
  ok "Notifier     Telegram akkauntni panelda ulang: Sozlamalar → Telegram akkaunt"
elif [ -n "$NOTIFIER_BLOCKED" ]; then
  warn "Notifier ishga tushmadi — $NOTIFIER_BLOCKED"
else
  warn "Notifier o'chiq — backend/.env da TG_API_ID va TG_API_HASH yo'q (my.telegram.org)"
fi

# Owner hali default parol bilanmi?
DEFAULT_LOGIN=$(env_get OWNER_LOGIN)
DEFAULT_PASS=$(env_get OWNER_PASSWORD)
if curl -fsS -o /dev/null -H 'Content-Type: application/json' \
  -d "{\"login\":\"${DEFAULT_LOGIN:-owner}\",\"password\":\"${DEFAULT_PASS:-owner12345}\"}" \
  "http://localhost:$API_PORT/api/auth/login" 2>/dev/null; then
  echo
  echo "  ${Y}${B}Birinchi kirish:${N} login ${B}${DEFAULT_LOGIN:-owner}${N}, parol ${B}${DEFAULT_PASS:-owner12345}${N}"
  echo "  ${DIM}Kirgach tizim yangi login va parol o'rnatishni so'raydi.${N}"
fi

echo
echo "  ${DIM}Loglar: ./logs/   •   To'xtatish: Ctrl+C${N}"
echo

# Biror xizmat yiqilsa — hammasini to'xtatamiz
wait -n "${PIDS[@]}" 2>/dev/null || true
[ "$STOPPING" = 1 ] || echo "${R}Xizmatlardan biri to'xtadi — loglarni ko'ring (./logs). Qolganlari ham to'xtatiladi.${N}"
