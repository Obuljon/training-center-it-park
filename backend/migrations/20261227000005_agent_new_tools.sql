-- Mavjud tayyor agentlarga yangi vazifalar (arizalar, qarz eslatmasi, davomat ishlari) qo'shiladi.
UPDATE agents SET tools = tools || ARRAY['send_debt_reminders']
 WHERE name IN ('Umumiy yordamchi', 'Moliya') AND NOT tools @> ARRAY['send_debt_reminders'];
UPDATE agents SET tools = tools || ARRAY['update_lead', 'convert_lead']
 WHERE name IN ('Umumiy yordamchi', 'Qabul') AND NOT tools @> ARRAY['update_lead'];
UPDATE agents SET tools = tools || ARRAY['list_cases', 'send_case_message']
 WHERE name IN ('Umumiy yordamchi', 'Davomat nazoratchisi') AND NOT tools @> ARRAY['list_cases'];
