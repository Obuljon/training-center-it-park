-- Xodimlarni boshqarish: tokenlarni bekor qilish, oxirgi kirish, o'chirilganlarni hisobga olmaydigan
-- unique cheklovlar, guruh menejeri va dashboard uchun indekslar.

-- 1) Token'ni bekor qilish: parol tiklansa / nofaol / o'chirilsa token_version oshadi,
--    eski JWT (`ver` boshqacha) endi qabul qilinmaydi.
ALTER TABLE persons ADD COLUMN token_version INT NOT NULL DEFAULT 0;
ALTER TABLE persons ADD COLUMN last_login_at TIMESTAMPTZ;

-- 2) Login va telefon faqat o'chirilmaganlar orasida unique (o'chirilgan odamning raqami qayta ishlatilishi mumkin)
ALTER TABLE persons DROP CONSTRAINT persons_phone_key;
ALTER TABLE persons DROP CONSTRAINT persons_username_key;
CREATE UNIQUE INDEX persons_phone_active_uniq ON persons (phone) WHERE deleted_at IS NULL AND phone IS NOT NULL;
CREATE UNIQUE INDEX persons_username_active_uniq ON persons (lower(username)) WHERE deleted_at IS NULL AND username IS NOT NULL;
CREATE INDEX persons_created_by_idx ON persons (created_by) WHERE deleted_at IS NULL;

-- 3) Guruhning mas'ul menejeri (owner/admin/manager). Mavjud guruhlar — kim yaratgan bo'lsa o'sha,
--    yaratuvchi noma'lum yoki o'chirilgan bo'lsa — owner.
ALTER TABLE groups ADD COLUMN manager_id UUID REFERENCES persons(id);
UPDATE groups g SET manager_id = COALESCE(
    (SELECT p.id FROM persons p WHERE p.id = g.created_by AND p.deleted_at IS NULL AND p.role IN ('owner','admin','manager')),
    (SELECT p.id FROM persons p WHERE p.role = 'owner' AND p.deleted_at IS NULL LIMIT 1),
    g.created_by
);
ALTER TABLE groups ALTER COLUMN manager_id SET NOT NULL;
CREATE INDEX groups_manager_idx ON groups (manager_id, status);
CREATE INDEX groups_teacher_idx ON groups (teacher_id, status);

-- 4) Dashboard so'rovlari uchun
CREATE INDEX enrollments_student_idx ON enrollments (student_id) WHERE status = 'active';
CREATE INDEX leads_status_created_idx ON leads (status, created_at DESC);
CREATE INDEX leads_created_idx ON leads (created_at);
CREATE INDEX attendance_student_idx ON attendance (student_id);
CREATE INDEX audit_log_entity_idx ON audit_log (entity, entity_id, created_at DESC);
CREATE INDEX audit_log_actor_idx ON audit_log (actor_id, created_at DESC);
