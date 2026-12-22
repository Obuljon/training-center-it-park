#!/usr/bin/env bash
# TDLib (Telegram kutubxonasi) ni shu kompyuterda manbadan yig'adi.
#
# Qachon kerak: tayyor kutubxona (download-tdlib) yangi glibc (2.38+) va libc++ talab qiladi. Ubuntu 22.04 kabi
# eski tizimda notifier shu xato bilan ishga tushmaydi: "GLIBC_2.38 not found" / "libc++.so.1: cannot open...".
# Bu skript o'sha kutubxonani shu tizimda yig'adi, ./start.sh keyin uni o'zi topib ishlatadi.
#
#   bash backend/scripts/build-tdlib.sh            # yig'ish (20–40 daqiqa, bir marta)
#   bash backend/scripts/build-tdlib.sh --jobs 2   # parallel vazifalar soni (xotira kam bo'lsa kamaytiring)
#   bash backend/scripts/build-tdlib.sh --clean    # yig'ish papkasini o'chirib, noldan boshlash
#
# Natija: backend/data/tdlib-build/install/{lib,include} (git'ga tushmaydi). sudo kerak emas.
set -euo pipefail

# tdlib-rs 1.4.0 qo'llaydigan TDLib versiyasi (1.8.61) commit'i — boshqasi ishlamaydi
TD_COMMIT=11e254af695060d8890024dd7faa1cc2d6685ef8
TD_VERSION=1.8.61

SELF=$(realpath "$0")
cd "$(dirname "$SELF")/.."
BASE=$(pwd)/data/tdlib-build
SRC=$BASE/src
BUILD=$BASE/build
OUT=$BASE/install
LIB=$OUT/lib/libtdjson.so.$TD_VERSION

JOBS=""
while [ $# -gt 0 ]; do
  case "$1" in
    --jobs) JOBS=${2:?--jobs soni kerak}; shift ;;
    --clean) rm -rf "$BASE"; echo "Tozalandi: $BASE"; shift; continue ;;
    -h | --help) sed -n '2,13p' "$SELF" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "Noma'lum parametr: $1" >&2; exit 1 ;;
  esac
  shift
done

if [ -f "$LIB" ] && [ -d "$OUT/include" ]; then
  echo "✓ TDLib $TD_VERSION allaqachon yig'ilgan: $OUT"
  exit 0
fi

# ---------- vositalar ----------
missing=()
for c in git cmake gperf make g++; do command -v "$c" >/dev/null || missing+=("$c"); done
dpkg -s zlib1g-dev >/dev/null 2>&1 || missing+=("zlib1g-dev")
dpkg -s libssl-dev >/dev/null 2>&1 || missing+=("libssl-dev")
if [ ${#missing[@]} -gt 0 ]; then
  echo "✗ Yetishmayapti: ${missing[*]}" >&2
  echo "  O'rnating: sudo apt install -y build-essential git cmake gperf zlib1g-dev libssl-dev" >&2
  exit 1
fi

# ---------- parallel vazifalar: har biriga ~2.5 GB xotira ----------
if [ -z "$JOBS" ]; then
  mem_gb=$(awk '/MemAvailable/ {printf "%d", $2/1024/1024}' /proc/meminfo)
  JOBS=$(( mem_gb * 2 / 5 ))
  cpus=$(nproc)
  [ "$JOBS" -gt "$cpus" ] && JOBS=$cpus
  [ "$JOBS" -lt 1 ] && JOBS=1
fi
mkdir -p "$BASE"
free_gb=$(df -BG --output=avail "$BASE" | tail -1 | tr -dc 0-9)
if [ "${free_gb:-0}" -lt 6 ]; then
  echo "✗ Diskda joy yetarli emas: kamida 6 GB kerak (bor: ${free_gb} GB)" >&2
  exit 1
fi
echo "▶ TDLib $TD_VERSION yig'ilmoqda ($JOBS ta parallel vazifa). Bu 20–40 daqiqa olishi mumkin."

# ---------- manba (aynan kerakli commit) ----------
mkdir -p "$BASE"
if [ ! -d "$SRC/.git" ]; then
  git init -q "$SRC"
  git -C "$SRC" remote add origin https://github.com/tdlib/td.git
fi
if [ "$(git -C "$SRC" rev-parse -q --verify HEAD 2>/dev/null || true)" != "$TD_COMMIT" ]; then
  echo "▶ Manba yuklanmoqda (github.com/tdlib/td @ ${TD_COMMIT:0:8})"
  git -C "$SRC" fetch -q --depth 1 origin "$TD_COMMIT"
  git -C "$SRC" checkout -q FETCH_HEAD
fi

# ---------- yig'ish (to'xtab qolsa qayta ishga tushirilganda davom etadi) ----------
mkdir -p "$BUILD"
cd "$BUILD"
cmake -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX:PATH="$OUT" "$SRC" >"$BASE/cmake.log" 2>&1 \
  || { tail -20 "$BASE/cmake.log" >&2; echo "✗ cmake xato berdi (to'liq log: $BASE/cmake.log)" >&2; exit 1; }
echo "▶ Kompilyatsiya (log: $BASE/build.log)"
cmake --build . --target install -j "$JOBS" >"$BASE/build.log" 2>&1 \
  || { tail -25 "$BASE/build.log" >&2; echo "✗ Yig'ish xato berdi. Xotira yetmagan bo'lsa: bash backend/scripts/build-tdlib.sh --jobs 1" >&2; exit 1; }

[ -f "$LIB" ] || { echo "✗ Kutilgan fayl yaratilmadi: $LIB" >&2; ls "$OUT/lib" >&2; exit 1; }
echo "✓ Tayyor: $OUT"
echo "  Endi ./start.sh notifier'ni shu kutubxona bilan yig'adi va ishga tushiradi."
