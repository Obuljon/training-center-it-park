#!/bin/bash
# API ishlab turganda: bo'sh bazada owner→admin→manager→teacher, kurs, o'quvchi+ota-ona, guruh start, yo'qlama va xabar navbatini tekshiradi.
# Talab: curl, jq. Bo'sh bazada default owner (OWNER_LOGIN=owner / OWNER_PASSWORD=owner12345) bilan ishga tushirilgan API.
set -e
B=http://localhost:8080/api
j() { curl -s -H "Content-Type: application/json" -H "Authorization: Bearer $T" "$@"; }
# Captcha: rasmni o'qib bo'lmaydi, shuning uchun TEST skripti javobni bazadan oladi (faqat lokal sinov uchun).
DB_URL=$(grep -E '^DATABASE_URL=' "$(dirname "$0")/../.env" | cut -d= -f2-)
cap() {
  local id ans
  id=$(curl -s $B/captcha | jq -r .id)
  ans=$(psql "$DB_URL" -Atqc "select answer from captchas where id = '$id'")
  echo "\"captcha_id\":\"$id\",\"captcha\":\"$ans\""
}
login() { curl -s $B/auth/login -H "Content-Type: application/json" -d "{\"login\":\"$1\",\"password\":\"$2\",$(cap)}" | jq -r .token; }
echo "captcha'siz login (kutilgan: captcha):"; curl -s $B/auth/login -H "Content-Type: application/json" -d '{"login":"owner","password":"owner12345"}' | jq -r .error
echo "noto'g'ri captcha (kutilgan: captcha):"; CID=$(curl -s $B/captcha | jq -r .id); curl -s $B/auth/login -H "Content-Type: application/json" -d "{\"login\":\"owner\",\"password\":\"owner12345\",\"captcha_id\":\"$CID\",\"captcha\":\"xxxxx\"}" | jq -r .message
echo "o'sha captcha qayta (bir martalik, kutilgan: eskirgan):"; ANS=$(psql "$DB_URL" -Atqc "select answer from captchas where id = '$CID'"); echo "  bazada qoldimi: '${ANS}'"
T=$(login owner owner12345)
echo "default owner -> boshqa endpoint (kutilgan password_change_required):"; j $B/stats | jq -r .error
T=$(j -X POST $B/auth/credentials -d "{$(cap),\"current_password\":\"owner12345\",\"new_login\":\"obiljon\",\"new_password\":\"Yangi2026parol\",\"full_name\":\"Obiljon Rahimov\",\"phone\":\"+998901112233\"}" | jq -r .token)
echo "owner login/parol yangilandi, token: ${T:0:20}..."
A=$(j -X POST $B/persons -d '{"full_name":"Admin Aka","phone":"901000001","role":"admin","password":"admin123"}' | jq -r .id); echo admin=$A
T=$(login +998901000001 admin123)
echo "admin -> admin (kutilgan 403):"; j -X POST $B/persons -d '{"full_name":"Ikkinchi Admin","role":"admin"}' ; echo
M=$(j -X POST $B/persons -d '{"full_name":"Manager Opa","phone":"901000002","role":"manager","password":"manager123"}' | jq -r .id); echo manager=$M
T=$(login +998901000002 manager123)
TE=$(j -X POST $B/persons -d '{"full_name":"Ustoz Bek","phone":"901000003","role":"teacher","password":"teacher123","show_on_landing":true,"bio":"5 yillik React tajriba"}' | jq -r .id); echo teacher=$TE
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
T=$(login +998901000003 teacher123)
echo "teacher today:"; L=$(j $B/lessons/today | jq -r '.[0].id'); j $B/lessons/today | jq -c '.[] | {group_name, lesson_no, marked}'
j $B/lessons/$L/attendance | jq -c '{editable, rows}'
echo "mark absent:"; j -X PUT $B/lessons/$L/attendance -d "{\"items\":[{\"student_id\":\"$SID\",\"status\":\"absent\"}]}" | jq -c .
echo "teacher -> stats (kutilgan 403):"; j $B/stats | jq -c .
T=$(login +998901000002 manager123)
echo notifications:; j $B/notifications | jq -r '.[] | "\(.status) | \(.telegram_username) | \(.text)"'
echo "public:"; curl -s $B/public/courses | jq -c '.[] | {slug, next_start}'; curl -s $B/public/courses/frontend-react | jq -c '{name: .course.name, modules: (.modules|length), groups: [.groups[] | {name, seats_left, teacher_name}]}'
curl -s $B/public/teachers | jq -c .
curl -s -X POST $B/public/leads -H "Content-Type: application/json" -d "{\"full_name\":\"Ali Valiyev\",\"phone\":\"97 111 22 33\",\"course_id\":\"$C\",$(cap)}" | jq -c .
echo leads:; j $B/leads | jq -c '.[] | {full_name, phone, course_name, status}'
echo stats:; j $B/stats | jq -c 'del(.attendance_trend)'
