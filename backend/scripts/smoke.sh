#!/bin/bash
# API ishlab turganda: bo'sh bazada owner→admin→manager→teacher, kurs, o'quvchi+ota-ona, guruh start, yo'qlama va xabar navbatini tekshiradi.
# Talab: curl, jq, psql. Qayta (faqat chat/limitlar): SMOKE_ONLY=chat bash scripts/smoke.sh
# Bo'sh bazada default owner (OWNER_LOGIN=owner / OWNER_PASSWORD=owner12345) bilan ishga tushirilgan API.
set -e
B=${API:-http://localhost:8080}/api
j() { curl -s -H "Content-Type: application/json" -H "Authorization: Bearer $T" "$@"; }
# Captcha: rasmni o'qib bo'lmaydi, shuning uchun TEST skripti javobni bazadan oladi (faqat lokal sinov uchun).
DB_URL=${SMOKE_DB_URL:-$(grep -E '^DATABASE_URL=' "$(dirname "$0")/../.env" | cut -d= -f2-)}
cap() {
  local id ans
  id=$(curl -s $B/captcha | jq -r .id)
  ans=$(psql "$DB_URL" -Atqc "select answer from captchas where id = '$id'")
  echo "\"captcha_id\":\"$id\",\"captcha\":\"$ans\""
}
TMPJ=$(mktemp); trap 'rm -f "$TMPJ"' EXIT
login() { curl -s $B/auth/login -H "Content-Type: application/json" -d "{\"login\":\"$1\",\"password\":\"$2\",$(cap)}" | jq -r .token; }
# Vaqtinchalik parol bilan birinchi kirish: parolni almashtiradi, yangi token qaytaradi
first_login() {
  local tok
  tok=$(login "$1" "$2")
  curl -s $B/auth/credentials -H "Content-Type: application/json" -H "Authorization: Bearer $tok" \
    -d "{$(cap),\"current_password\":\"$2\",\"new_password\":\"$3\"}" | jq -r .token
}
code_of() { curl -s -o /dev/null -w '%{http_code}' -H "Content-Type: application/json" -H "Authorization: Bearer $T" "$@"; }
afail() { echo "  XATO: $*"; exit 1; }
ADMIN_PW=Admin2026doimiy; MAN_PW=Menejer2026doimiy; TEACH_PW=Ustoz2026doimiy
# SMOKE_ONLY=chat — faqat chatbot/limit qismi (birinchi to'liq ishga tushirishdan keyin, masalan Redis'siz qayta tekshirish)
if [ "${SMOKE_ONLY:-}" = chat ]; then
T=$(login +998901000002 $MAN_PW)
else
echo "captcha'siz login (kutilgan: captcha):"; curl -s $B/auth/login -H "Content-Type: application/json" -d '{"login":"owner","password":"owner12345"}' | jq -r .error
echo "noto'g'ri captcha (kutilgan: captcha):"; CID=$(curl -s $B/captcha | jq -r .id); curl -s $B/auth/login -H "Content-Type: application/json" -d "{\"login\":\"owner\",\"password\":\"owner12345\",\"captcha_id\":\"$CID\",\"captcha\":\"xxxxx\"}" | jq -r .message
echo "o'sha captcha qayta (bir martalik, kutilgan: eskirgan):"; ANS=$(psql "$DB_URL" -Atqc "select answer from captchas where id = '$CID'"); echo "  bazada qoldimi: '${ANS}'"
T=$(login owner owner12345)
echo "default owner -> boshqa endpoint (kutilgan password_change_required):"; j $B/dashboard | jq -r .error
T=$(j -X POST $B/auth/credentials -d "{$(cap),\"current_password\":\"owner12345\",\"new_login\":\"obiljon\",\"new_password\":\"Yangi2026parol\",\"full_name\":\"Obiljon Rahimov\",\"phone\":\"+998901112233\"}" | jq -r .token)
echo "owner login/parol yangilandi, token: ${T:0:20}..."
A=$(j -X POST $B/persons -d '{"full_name":"Admin Aka","phone":"901000001","username":"admin.aka","role":"admin","password":"admin1234"}' | jq -r .id); echo admin=$A
echo "owner -> menejer (kutilgan 403: menejerni faqat admin yaratadi):"; code=$(code_of -X POST $B/persons -d '{"full_name":"Owner Menejer","phone":"901000008","username":"owner.men","role":"manager","password":"manager123"}'); [ "$code" = 403 ] || afail "$code"; echo "  $code"
T=$(login admin.aka admin1234)
echo "vaqtinchalik parol bilan admin -> dashboard (kutilgan password_change_required):"; j $B/dashboard | jq -r .error
T=$(first_login admin.aka admin1234 $ADMIN_PW)
echo "admin -> admin (kutilgan 403):"; j -X POST $B/persons -d '{"full_name":"Ikkinchi Admin","role":"admin"}' ; echo
M=$(j -X POST $B/persons -d '{"full_name":"Manager Opa","phone":"901000002","username":"manager.opa","role":"manager","password":"manager123"}' | jq -r .id); echo manager=$M
TE=$(j -X POST $B/persons -d '{"full_name":"Ustoz Bek","phone":"901000003","role":"teacher","password":"teacher123","show_on_landing":true,"bio":"5 yillik React tajriba"}' | jq -r .id); echo teacher=$TE
T=$(first_login +998901000002 manager123 $MAN_PW)
echo "menejer -> o'qituvchi yaratish (kutilgan 403: o'qituvchini faqat admin qo'shadi):"; code=$(code_of -X POST $B/persons -d '{"full_name":"Menejer Ustoz","phone":"901000007","role":"teacher","password":"teacher123"}'); [ "$code" = 403 ] || afail "$code"; echo "  $code"
C=$(j -X POST $B/courses -d '{"name":"Frontend (React)","price":800000,"total_lessons":6,"is_published":true,"short_desc":"Noldan React","modules":[{"title":"HTML/CSS","topics":["Flexbox","Grid"]},{"title":"React","topics":["Hooks"]}]}' | jq -r .id); echo course=$C
R=$(j -X POST $B/rooms -d '{"name":"101-xona","capacity":12}' | jq -r .id)
TODAY=$(TZ=Asia/Tashkent date +%F); DOW=$(TZ=Asia/Tashkent date +%u)
j -X POST $B/holidays -d "{\"date\":\"$(TZ=Asia/Tashkent date -d '+2 day' +%F)\",\"name\":\"Test bayram\"}" >/dev/null
S=$(j -X POST $B/students -d '{"full_name":"Karimov Aziz","phone":"+998 93 555 44 33","parents":[{"full_name":"Karimova Dilnoza","relation":"mother","phone":"+998 90 777 66 55","telegram_username":"@Dilnoza_K","notify_text":true,"notify_voice":true}]}')
echo "$S" | jq -c '{id, full_name, parents: [.parents[] | {full_name, phone, telegram_username}]}'
SID=$(echo "$S" | jq -r .id)
echo "noto'g'ri username:"; j -X POST $B/students -d '{"full_name":"Test","parents":[{"full_name":"Ota","phone":"901234567","telegram_username":"a b"}]}'; echo
G=$(j -X POST $B/groups -d "{\"course_id\":\"$C\",\"name\":\"FE-1\",\"teacher_id\":\"$TE\",\"room_id\":\"$R\",\"start_date\":\"$TODAY\",\"week_days\":[1,2,3,4,5,6,7],\"start_time\":\"00:00\",\"end_time\":\"23:30\"}" | jq -r .id); echo group=$G
j -X POST $B/groups/$G/students -d "{\"student_ids\":[\"$SID\"]}"; echo
echo start:; j -X POST $B/groups/$G/start | jq -c .
echo lessons:; j $B/groups/$G/lessons | jq -c '[.[] | {lesson_no, date}]'
G2=$(j -X POST $B/groups -d "{\"course_id\":\"$C\",\"name\":\"FE-2\",\"teacher_id\":\"$TE\",\"start_date\":\"$TODAY\",\"week_days\":[1,2,3,4,5,6,7],\"start_time\":\"10:00\",\"end_time\":\"11:00\"}" | jq -r .id)
echo "to'qnashuv (kutilgan 409):"; j -X POST $B/groups/$G2/start | jq -c .
T=$(first_login +998901000003 teacher123 $TEACH_PW)
echo "teacher today:"; L=$(j $B/lessons/today | jq -r '.[0].id'); j $B/lessons/today | jq -c '.[] | {group_name, lesson_no, marked}'
j $B/lessons/$L/attendance | jq -c '{editable, rows}'
echo "mark absent:"; j -X PUT $B/lessons/$L/attendance -d "{\"items\":[{\"student_id\":\"$SID\",\"status\":\"absent\"}]}" | jq -c .
echo "teacher dashboard:"; j $B/dashboard | jq -c '{kind, today_lessons: [.today_lessons[] | {group_name, attendance_taken}], overdue: .overdue.total, at_risk: (.at_risk | length)}'
T=$(login +998901000002 $MAN_PW)
echo "menejer yo'qlama qilishga urinadi (kutilgan 403: faqat o'qituvchi):"; code=$(code_of -X PUT $B/lessons/$L/attendance -d "{\"items\":[{\"student_id\":\"$SID\",\"status\":\"present\"}]}"); [ "$code" = 403 ] || afail "$code"; echo "  $code"
echo notifications:; j $B/notifications | jq -r '.[] | "\(.status) | \(.telegram_username) | \(.text)"'
echo "public:"; curl -s $B/public/courses | jq -c '.[] | {slug, next_start}'; curl -s $B/public/courses/frontend-react | jq -c '{name: .course.name, modules: (.modules|length), groups: [.groups[] | {name, seats_left, teacher_name}]}'
curl -s $B/public/teachers | jq -c .
curl -s -X POST $B/public/leads -H "Content-Type: application/json" -d "{\"full_name\":\"Ali Valiyev\",\"phone\":\"97 111 22 33\",\"course_id\":\"$C\",$(cap)}" | jq -c .
echo leads:; j $B/leads | jq -c '.[] | {full_name, phone, course_name, status}'
echo dashboard:; j $B/dashboard | jq -c '{kind, today_lessons: (.today_lessons | length), new_leads: .new_leads.total, starting: (.starting_groups | length), at_risk: (.at_risk | length)}'

# ---------- adminlarni boshqarish: owner → admin yaratish → admin kiradi va parolni almashtiradi → tahrir → nofaol → o'chirish ----------
T=$(login obiljon Yangi2026parol); OWNER_T=$T
A2=$(j -X POST $B/persons -d '{"full_name":"Ikkinchi Admin","phone":"+998 90 100 00 09","username":"admin.ikki","role":"admin","password":"Vaqtin2026","language":"ru"}' | jq -r .id)
[ "$A2" != null ] || afail "admin yaratilmadi"; echo "admin2=$A2"
echo "takror login (kutilgan 409):"; code=$(code_of -X POST $B/persons -d '{"full_name":"Takror","phone":"901000019","username":"admin.ikki","role":"admin","password":"Vaqtin2026"}'); [ "$code" = 409 ] || afail "$code"; echo "  $code"
echo "ro'yxat + qidiruv:"; j "$B/persons?role=admin&q=ikki" | jq -c '{total, items: [.items[] | {username, must_change_password, last_login_at}]}'
A2T=$(first_login admin.ikki Vaqtin2026 Ikkinchi2026)
[ -n "$A2T" ] && [ "$A2T" != null ] || afail "admin2 kira olmadi"
T=$A2T; echo "admin2 dashboard: $(j $B/dashboard | jq -r .kind)"
echo "admin -> admin tahrir (kutilgan 403):"; code=$(code_of -X PATCH $B/persons/$A -d '{"full_name":"X"}'); [ "$code" = 403 ] || afail "$code"; echo "  $code"
echo "admin -> admin ro'yxati (kutilgan 403):"; code=$(code_of "$B/persons?role=admin"); [ "$code" = 403 ] || afail "$code"; echo "  $code"
T=$OWNER_T
echo "owner tahrirlaydi:"; j -X PATCH $B/persons/$A2 -d '{"full_name":"Ikkinchi Admin Aka","language":"en"}' | jq -c '{full_name, language}'
echo "parolni tiklash:"; TMP_PW=$(j -X POST $B/persons/$A2/reset-password | jq -r .temporary_password); echo "  uzunligi: ${#TMP_PW}"
T=$A2T; code=$(code_of $B/dashboard); [ "$code" = 401 ] || afail "eski token ishlayapti: $code"; echo "  eski token: $code"
A2T=$(first_login admin.ikki "$TMP_PW" Uchinchi2026); T=$A2T; echo "  yangi parol bilan: $(j $B/dashboard | jq -r .kind)"
T=$OWNER_T
echo "nofaol qilish:"; j -X PATCH $B/persons/$A2 -d '{"status":"inactive"}' | jq -r .status
T=$A2T; code=$(code_of $B/dashboard); [ "$code" = 401 ] || afail "nofaol admin tokeni ishlayapti: $code"; echo "  token: $code"
[ "$(login admin.ikki Uchinchi2026)" = null ] || afail "nofaol admin kirdi"; echo "  login: rad etildi"
T=$OWNER_T
echo "faollashtirish:"; j -X PATCH $B/persons/$A2 -d '{"status":"active"}' | jq -r .status
echo "audit:"; j $B/persons/$A2/audit | jq -c '[.[] | .action] | unique'
j $B/persons/$A2/audit | grep -q "Uchinchi2026\|Ikkinchi2026\|$TMP_PW" && afail "auditda parol bor"; echo "  auditda parol yo'q"
echo "o'chirish:"; code=$(code_of -X DELETE $B/persons/$A2); echo "  $code"
[ "$(login admin.ikki Uchinchi2026)" = null ] || afail "o'chirilgan admin kirdi"; echo "  o'chirilgan admin kira olmaydi"
echo "  ro'yxatda: $(j "$B/persons?role=admin&q=ikki" | jq .total)"
echo "o'zini o'chirish (kutilgan 400):"; OWNER_ID=$(j $B/auth/me | jq -r .id); code=$(code_of -X DELETE $B/persons/$OWNER_ID); [ "$code" = 400 ] || afail "$code"; echo "  $code"
echo "menejerni guruhlarisiz o'chirish (kutilgan 409):"; code=$(code_of -X DELETE $B/persons/$M); [ "$code" = 409 ] || afail "$code"; echo "  $code"
echo "ADMIN CRUD OK"

fi

# ---------- chatbot + limitlar (Redis bo'lsa Redis'da, bo'lmasa API xotirasida — natija bir xil bo'lishi kerak) ----------
echo "limitlar qayerda: $(j $B/chat/overview | jq -r .limits_backend) (redis-cli ping: $(redis-cli ping 2>/dev/null || echo yo\'q))"
fail() { echo "  XATO: $*"; exit 1; }
uuid() { cat /proc/sys/kernel/random/uuid; }
chat() { curl -s -o "$TMPJ" -w '%{http_code}' $B/public/chat -H "Content-Type: application/json" -d "$1"; }
CS=$(uuid)
echo "chat: tez savol (FaqProvider):"
code=$(chat "{\"session_id\":\"$CS\",\"lang\":\"uz\",\"messages\":[{\"role\":\"user\",\"content\":\"Qaysi kurslar bor?\"}]}")
[ "$code" = 200 ] || fail "chat $code: $(cat "$TMPJ")"
jq -c '{provider, reply: .reply[0:80], suggestions: (.suggestions|length)}' "$TMPJ"
grep -q "Frontend (React)" "$TMPJ" || fail "javobda kurs yo'q"
echo "chat: ariza niyati (kutilgan intent=lead):"
chat "{\"session_id\":\"$CS\",\"lang\":\"ru\",\"messages\":[{\"role\":\"user\",\"content\":\"Хочу записаться\"}]}" >/dev/null
jq -r .intent "$TMPJ" | grep -qx lead || fail "intent: $(cat "$TMPJ")"; echo "  lead"
echo "chat: 1001 belgi (kutilgan 400):"
LONG=$(printf 'a%.0s' $(seq 1 1001))
code=$(chat "{\"session_id\":\"$CS\",\"messages\":[{\"role\":\"user\",\"content\":\"$LONG\"}]}"); [ "$code" = 400 ] || fail "$code"; jq -r .message "$TMPJ"
echo "chat ichidan ariza (captcha bilan, source=chatbot):"
curl -s $B/public/leads -H "Content-Type: application/json" -d "{\"full_name\":\"Chat Mehmon\",\"phone\":\"+998 97 111 22 33\",\"source\":\"chatbot\",\"chat_session_id\":\"$CS\",$(cap)}" | jq -c .
LEAD_SRC=$(psql "$DB_URL" -Atqc "select l.source from chat_sessions s join leads l on l.id = s.lead_id where s.id = '$CS'")
[ "$LEAD_SRC" = chatbot ] || fail "suhbat ariza bilan bog'lanmadi"; echo "  suhbat → ariza bog'landi"
echo "telefon bazada yashirinmi:"
chat "{\"session_id\":\"$CS\",\"messages\":[{\"role\":\"user\",\"content\":\"raqamim +998 90 123 45 67\"}]}" >/dev/null
psql "$DB_URL" -Atqc "select content from chat_messages where session_id = '$CS' and role = 'user' order by id desc limit 1"
echo "chat rate limit (kutilgan: 429 rate_limited):"
CS2=$(uuid); got=""
for _ in $(seq 1 15); do
  code=$(chat "{\"session_id\":\"$CS2\",\"messages\":[{\"role\":\"user\",\"content\":\"salom\"}]}")
  if [ "$code" = 429 ]; then got=$(jq -r .error "$TMPJ"); break; fi
done
[ "$got" = rate_limited ] || fail "429 kelmadi"; echo "  $got: $(jq -r .message "$TMPJ")"
echo "login limiti (IP + login, 5 daqiqada 10; kutilgan 11-urinishda rate_limited):"
FAKE="smoke_$(date +%s%N)"; last=""
for _ in $(seq 1 11); do
  last=$(curl -s $B/auth/login -H "Content-Type: application/json" -d "{\"login\":\"$FAKE\",\"password\":\"x\"}" | jq -r .error)
done
[ "$last" = rate_limited ] || fail "login limiti ishlamadi: $last"; echo "  $last"
echo "SMOKE OK"
