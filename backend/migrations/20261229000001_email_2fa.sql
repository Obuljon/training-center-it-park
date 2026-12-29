-- Emailga kelgan kod bilan ikki bosqichli kirish.
-- two_factor_email to'ldirilgan bo'lsa — himoya yoqilgan (manzil kod bilan tasdiqlangan).
ALTER TABLE persons ADD COLUMN two_factor_email TEXT;

-- Yuborilgan kodlar. Kodning o'zi saqlanmaydi, faqat kalitli xeshi.
CREATE TABLE email_codes (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    person_id     UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    purpose       TEXT NOT NULL CHECK (purpose IN ('login', 'current', 'bind')),
    email         TEXT NOT NULL,
    code_hash     BYTEA NOT NULL,
    attempts      INT NOT NULL DEFAULT 0,
    -- parol tiklansa (token_version oshsa) eski kirish kodi ishlamaydi
    token_version INT NOT NULL,
    sent_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at    TIMESTAMPTZ NOT NULL
);
CREATE INDEX email_codes_person ON email_codes (person_id, purpose);

-- Bir martalik zaxira kodlar
CREATE TABLE backup_codes (
    person_id UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    code_hash BYTEA NOT NULL,
    used_at   TIMESTAMPTZ,
    PRIMARY KEY (person_id, code_hash)
);
