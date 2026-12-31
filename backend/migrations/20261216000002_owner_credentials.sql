-- Login (username) va birinchi kirishda parolni majburiy yangilash.
-- Tizimga telefon YOKI username bilan kirish mumkin.
ALTER TABLE persons ADD COLUMN username TEXT UNIQUE;
ALTER TABLE persons ADD COLUMN must_change_password BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE persons ADD CONSTRAINT persons_username_format
    CHECK (username IS NULL OR username ~ '^[a-z0-9_.]{3,32}$');

-- Tizimda faqat BITTA faol owner bo'ladi (baza darajasida kafolat)
CREATE UNIQUE INDEX persons_single_owner ON persons ((role)) WHERE role = 'owner' AND deleted_at IS NULL;
