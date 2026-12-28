-- Yuklangan fayllar (hozircha suratlar). Faylning o'zi saqlash qatlamida (lokal papka yoki S3/R2),
-- bu yerda faqat ma'lumoti. Kurs va o'qituvchi surati havolasi courses.image_url / persons.photo_url da.
CREATE TABLE files (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID REFERENCES persons (id),
    uploaded_by UUID NOT NULL REFERENCES persons (id),
    purpose     TEXT NOT NULL CHECK (purpose IN ('course', 'teacher')),
    storage_key TEXT NOT NULL UNIQUE,
    size        BIGINT NOT NULL CHECK (size > 0),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
