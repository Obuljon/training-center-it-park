-- 3 til (uz / ru / en): ota-onaga xabar uning tilida (matn + ovoz) yuboriladi
ALTER TABLE parent_contacts ADD COLUMN language TEXT NOT NULL DEFAULT 'uz' CHECK (language IN ('uz','ru','en'));
ALTER TABLE notification_jobs ADD COLUMN language TEXT NOT NULL DEFAULT 'uz' CHECK (language IN ('uz','ru','en'));
-- Xodimning panel tili (keyingi kirishda tiklanadi)
ALTER TABLE persons ADD COLUMN language TEXT NOT NULL DEFAULT 'uz' CHECK (language IN ('uz','ru','en'));
