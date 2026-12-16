-- IT Park o'quv markazi — boshlang'ich sxema
-- Barcha vaqtlar: TIMESTAMPTZ (UTC), dars sanasi/vaqti esa markaz mahalliy vaqtida (Asia/Tashkent).

CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- ============ ODAMLAR ============
-- Hamma (owner, admin, manager, teacher, student) — bitta jadvalda, faqat role farq qiladi.
CREATE TABLE persons (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    full_name       TEXT NOT NULL,
    phone           TEXT UNIQUE,
    password_hash   TEXT,                 -- NULL bo'lsa tizimga kira olmaydi
    role            TEXT NOT NULL CHECK (role IN ('owner','admin','manager','teacher','student')),
    status          TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','inactive')),
    birth_date      DATE,
    photo_url       TEXT,
    bio             TEXT,
    show_on_landing BOOLEAN NOT NULL DEFAULT FALSE,   -- o'qituvchini landingda ko'rsatish
    created_by      UUID REFERENCES persons(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at      TIMESTAMPTZ
);
CREATE INDEX persons_role_idx ON persons(role) WHERE deleted_at IS NULL;

-- ============ OTA-ONA NAZORATI ============
CREATE TABLE parent_contacts (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    student_id        UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    full_name         TEXT NOT NULL,
    relation          TEXT NOT NULL DEFAULT 'parent' CHECK (relation IN ('father','mother','guardian','parent')),
    phone             TEXT NOT NULL,
    telegram_username TEXT,               -- @siz saqlanadi
    telegram_user_id  BIGINT,             -- notifier birinchi marta topganda to'ldiradi
    notify_text       BOOLEAN NOT NULL DEFAULT TRUE,
    notify_voice      BOOLEAN NOT NULL DEFAULT TRUE,
    is_active         BOOLEAN NOT NULL DEFAULT TRUE,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX parent_contacts_student_idx ON parent_contacts(student_id);

-- ============ KURSLAR ============
CREATE TABLE courses (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug           TEXT NOT NULL UNIQUE,
    name           TEXT NOT NULL,
    short_desc     TEXT NOT NULL DEFAULT '',
    description    TEXT NOT NULL DEFAULT '',
    level          TEXT NOT NULL DEFAULT 'beginner' CHECK (level IN ('beginner','intermediate','advanced')),
    price          BIGINT NOT NULL DEFAULT 0,      -- so'm, oylik
    total_lessons  INT NOT NULL CHECK (total_lessons > 0),
    image_url      TEXT,
    is_published   BOOLEAN NOT NULL DEFAULT FALSE,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE course_modules (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    course_id  UUID NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
    position   INT NOT NULL,
    title      TEXT NOT NULL,
    topics     TEXT[] NOT NULL DEFAULT '{}'
);

CREATE TABLE rooms (
    id        UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name      TEXT NOT NULL UNIQUE,
    capacity  INT NOT NULL DEFAULT 15
);

CREATE TABLE holidays (
    date  DATE PRIMARY KEY,
    name  TEXT NOT NULL
);

-- ============ GURUHLAR (kursning aniq oqimi) ============
CREATE TABLE groups (
    id                      UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    course_id               UUID NOT NULL REFERENCES courses(id),
    name                    TEXT NOT NULL,
    teacher_id              UUID NOT NULL REFERENCES persons(id),
    room_id                 UUID REFERENCES rooms(id),
    start_date              DATE NOT NULL,
    week_days               SMALLINT[] NOT NULL,          -- 1=Dushanba ... 7=Yakshanba
    start_time              TIME NOT NULL,
    end_time                TIME NOT NULL CHECK (end_time > start_time),
    total_lessons           INT NOT NULL CHECK (total_lessons > 0),
    capacity                INT NOT NULL DEFAULT 15,
    status                  TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','active','finished','cancelled')),
    is_open_for_enrollment  BOOLEAN NOT NULL DEFAULT TRUE,
    created_by              UUID REFERENCES persons(id),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE enrollments (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    group_id    UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    student_id  UUID NOT NULL REFERENCES persons(id),
    joined_at   DATE NOT NULL DEFAULT CURRENT_DATE,
    status      TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','frozen','left','finished')),
    UNIQUE (group_id, student_id)
);

CREATE TABLE lessons (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    group_id    UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    lesson_no   INT NOT NULL,
    date        DATE NOT NULL,
    start_time  TIME NOT NULL,
    end_time    TIME NOT NULL,
    teacher_id  UUID NOT NULL REFERENCES persons(id),
    room_id     UUID REFERENCES rooms(id),
    status      TEXT NOT NULL DEFAULT 'scheduled' CHECK (status IN ('scheduled','completed','cancelled')),
    UNIQUE (group_id, lesson_no)
);
CREATE INDEX lessons_date_idx ON lessons(date);
CREATE INDEX lessons_teacher_date_idx ON lessons(teacher_id, date);

CREATE TABLE attendance (
    lesson_id   UUID NOT NULL REFERENCES lessons(id) ON DELETE CASCADE,
    student_id  UUID NOT NULL REFERENCES persons(id),
    status      TEXT NOT NULL CHECK (status IN ('present','absent','late','excused')),
    marked_by   UUID NOT NULL REFERENCES persons(id),
    marked_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (lesson_id, student_id)
);

-- ============ LIDLAR (landingdan kelgan arizalar) ============
CREATE TABLE leads (
    id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    full_name            TEXT NOT NULL,
    phone                TEXT NOT NULL,
    course_id            UUID REFERENCES courses(id),
    group_id             UUID REFERENCES groups(id),
    source               TEXT NOT NULL DEFAULT 'landing',
    status               TEXT NOT NULL DEFAULT 'new' CHECK (status IN ('new','contacted','trial','enrolled','rejected')),
    note                 TEXT,
    assigned_manager_id  UUID REFERENCES persons(id),
    student_id           UUID REFERENCES persons(id),
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ============ XABARNOMALAR NAVBATI (outbox) ============
-- API yozadi, notifier worker o'qib Telegram'ga yuboradi.
CREATE TABLE notification_jobs (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kind               TEXT NOT NULL DEFAULT 'absence',
    student_id         UUID NOT NULL REFERENCES persons(id),
    parent_contact_id  UUID NOT NULL REFERENCES parent_contacts(id) ON DELETE CASCADE,
    lesson_id          UUID REFERENCES lessons(id) ON DELETE CASCADE,
    send_text          BOOLEAN NOT NULL,
    send_voice         BOOLEAN NOT NULL,
    text               TEXT NOT NULL,          -- matn ham, ovoz (TTS) ham shundan olinadi
    status             TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','processing','sent','failed','cancelled')),
    attempts           INT NOT NULL DEFAULT 0,
    last_error         TEXT,
    send_after         TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    sent_at            TIMESTAMPTZ,
    UNIQUE (parent_contact_id, lesson_id)
);
CREATE INDEX notification_jobs_pending_idx ON notification_jobs(send_after) WHERE status = 'pending';

-- ============ AUDIT ============
CREATE TABLE audit_log (
    id          BIGSERIAL PRIMARY KEY,
    actor_id    UUID REFERENCES persons(id),
    action      TEXT NOT NULL,
    entity      TEXT NOT NULL,
    entity_id   TEXT,
    payload     JSONB,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
