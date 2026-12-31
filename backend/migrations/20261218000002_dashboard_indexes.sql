-- Dashboard: xato xabarnomalar sonini tez sanash (pending uchun indeks allaqachon bor)
CREATE INDEX notification_jobs_failed_idx ON notification_jobs (created_at) WHERE status = 'failed';
-- Lidlar menejer bo'yicha (dashboard: "menga biriktirilgan yangi lidlar")
CREATE INDEX leads_assigned_idx ON leads (assigned_manager_id) WHERE status = 'new';
