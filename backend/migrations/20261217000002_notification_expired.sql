-- Telegram xabarnomalari o'chiq turganda (TELEGRAM_ENABLED=false) navbat to'planib qoladi.
-- Keyin yoqilganda eski xabarlar ota-onaga kechikib bormasligi uchun notifier ularni
-- 'expired' holatiga o'tkazadi (yubormaydi). Admin kerak bo'lsa qo'lda qayta yuborishi mumkin.
ALTER TABLE notification_jobs DROP CONSTRAINT notification_jobs_status_check;
ALTER TABLE notification_jobs ADD CONSTRAINT notification_jobs_status_check
    CHECK (status IN ('pending','processing','sent','failed','cancelled','expired'));
