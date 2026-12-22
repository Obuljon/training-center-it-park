-- To'lovlar: har o'quvchi × guruh uchun oylik summa, hisoblangan davrlar (charges) va qabul qilingan to'lovlar.
-- Qoldiq (qarz/avans) saqlanmaydi: u hisoblar va to'lovlardan har safar hisoblab chiqariladi.

-- Oylik summa (butun so'm) va birinchi davr boshlanadigan sana. NULL / 0 — to'lov hisoblanmaydi.
ALTER TABLE enrollments ADD COLUMN monthly_fee BIGINT CHECK (monthly_fee IS NULL OR monthly_fee >= 0);
ALTER TABLE enrollments ADD COLUMN billing_start DATE;

-- Har 30 kunlik davr boshlanganda yoziladigan hisob. Summa shu paytda qotiriladi (narx keyin o'zgarsa, eski davrga ta'sir qilmaydi).
CREATE TABLE charges (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    enrollment_id UUID NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    student_id    UUID NOT NULL REFERENCES persons(id),
    period_no     INT  NOT NULL CHECK (period_no >= 0),
    period_start  DATE NOT NULL,
    amount        BIGINT NOT NULL CHECK (amount > 0),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (enrollment_id, period_no)
);
CREATE INDEX charges_student_idx ON charges (student_id, period_start);

-- Qabul qilingan to'lovlar. O'zgartirilmaydi va o'chirilmaydi: xato bo'lsa sabab bilan bekor qilinadi (voided_*).
CREATE TABLE payments (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    student_id  UUID NOT NULL REFERENCES persons(id),
    amount      BIGINT NOT NULL CHECK (amount > 0),
    paid_at     DATE NOT NULL DEFAULT CURRENT_DATE,
    method      TEXT NOT NULL CHECK (method IN ('cash', 'card', 'transfer')),
    note        TEXT,
    created_by  UUID NOT NULL REFERENCES persons(id),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    voided_at   TIMESTAMPTZ,
    voided_by   UUID REFERENCES persons(id),
    void_reason TEXT,
    CHECK ((voided_at IS NULL) = (voided_by IS NULL) AND (voided_at IS NULL) = (void_reason IS NULL))
);
CREATE INDEX payments_student_idx ON payments (student_id, paid_at DESC);
