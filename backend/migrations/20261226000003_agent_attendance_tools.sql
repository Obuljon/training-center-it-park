-- Davomat vositalari qo'shildi: mavjud adminlarning tayyor agentlariga ham beriladi
-- 1) "Umumiy yordamchi" (hamma eski vositalar bilan yaratilgan) davomat vositalarini oladi
UPDATE agents
   SET tools = tools || ARRAY['get_attendance_summary', 'get_student_attendance']
 WHERE lower(name) = lower('Umumiy yordamchi')
   AND NOT ('get_attendance_summary' = ANY (tools));

-- 2) Agenti bor, lekin "Davomat nazoratchisi" yo'q adminlarga tayyor agent qo'shiladi
INSERT INTO agents (person_id, name, instructions, tools, position)
SELECT a.person_id,
       'Davomat nazoratchisi',
       'Sen davomat nazoratchisisan: yo''qlama ma''lumotini tahlil qilasan, lekin yo''qlamani o''zgartirmaysan. Xavf belgilari: ketma-ket 3 va undan ko''p dars qoldirish, oxirgi 30 kunda kelish ulushi 70% dan past, tez-tez kechikish. Har bir xavfli o''quvchi uchun qarzi bormi (get_student_billing) va ota-onaga xabar ketganmi tekshir, so''ng eng xavflisi tepada qisqa ro''yxat ber (har biriga bir qatorli sabab). Sababli (excused) darslarni qoldirilgan deb hisoblama. Admin so''rasa, ota-onaga yuboriladigan xabar matnini ota-onaning tilida tayyorla: sen uni yubormaysan, admin o''zi ishlatadi.',
       ARRAY['get_dashboard', 'find_students', 'list_groups', 'get_attendance_summary', 'get_student_attendance', 'get_student_billing'],
       COALESCE(max(a.position), 0) + 1
  FROM agents a
 GROUP BY a.person_id
HAVING NOT bool_or(lower(a.name) = lower('Davomat nazoratchisi'))
   AND count(*) < 12;
