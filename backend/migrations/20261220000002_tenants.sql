-- Admin bo'yicha ajratish (tenant): har bir admin — alohida biznes egasi.
-- tenant_id = shu ma'lumot egasi bo'lgan ADMIN'ning id'si. Admin'ning o'zida tenant_id = o'z id'si.
-- NULL — owner'ga tegishli (faqat owner ko'radi). Owner o'zi hamma tenant'ni ko'radi.
ALTER TABLE persons ADD COLUMN tenant_id UUID REFERENCES persons(id);
ALTER TABLE courses ADD COLUMN tenant_id UUID REFERENCES persons(id);
ALTER TABLE rooms   ADD COLUMN tenant_id UUID REFERENCES persons(id);
ALTER TABLE groups  ADD COLUMN tenant_id UUID REFERENCES persons(id);

-- Eski ma'lumotni to'ldirish: admin — o'zi; qolganlar — yaratgan odamning tenant'i (zanjir bo'ylab)
UPDATE persons SET tenant_id = id WHERE role = 'admin';
DO $$
BEGIN
    FOR i IN 1..4 LOOP
        UPDATE persons p SET tenant_id = c.tenant_id
          FROM persons c
         WHERE p.created_by = c.id AND p.tenant_id IS NULL AND p.role <> 'owner' AND c.tenant_id IS NOT NULL;
    END LOOP;
END $$;
UPDATE groups g SET tenant_id = t.tenant_id FROM persons t WHERE t.id = g.teacher_id;
UPDATE courses c SET tenant_id = (SELECT g.tenant_id FROM groups g WHERE g.course_id = c.id AND g.tenant_id IS NOT NULL LIMIT 1);
UPDATE rooms r SET tenant_id = (SELECT g.tenant_id FROM groups g WHERE g.room_id = r.id AND g.tenant_id IS NOT NULL LIMIT 1);

CREATE INDEX persons_tenant_idx ON persons(tenant_id) WHERE deleted_at IS NULL;
CREATE INDEX courses_tenant_idx ON courses(tenant_id);
CREATE INDEX rooms_tenant_idx   ON rooms(tenant_id);
CREATE INDEX groups_tenant_idx  ON groups(tenant_id);

-- Xona nomi endi har bir tenant ichida takrorlanmas (turli adminlarda "101-xona" bo'lishi mumkin)
ALTER TABLE rooms DROP CONSTRAINT rooms_name_key;
CREATE UNIQUE INDEX rooms_tenant_name_uniq ON rooms (COALESCE(tenant_id, '00000000-0000-0000-0000-000000000000'::uuid), name);
