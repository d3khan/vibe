-- Users, sessions (plan Section 4)
CREATE EXTENSION IF NOT EXISTS "uuid-ossp";
CREATE EXTENSION IF NOT EXISTS "pgcrypto";

CREATE TABLE users (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    username        TEXT UNIQUE NOT NULL,
    display_name    TEXT,
    avatar_url      TEXT,
    password_hash   TEXT NOT NULL,              -- argon2id
    email           TEXT UNIQUE,
    email_verified  BOOLEAN DEFAULT false,
    phone           TEXT UNIQUE,
    phone_verified  BOOLEAN DEFAULT false,
    created_at      TIMESTAMPTZ DEFAULT now(),
    updated_at      TIMESTAMPTZ DEFAULT now(),
    is_premium      BOOLEAN DEFAULT false,
    premium_expires TIMESTAMPTZ,
    last_seen       TIMESTAMPTZ,
    status_text     TEXT,
    fcm_token       TEXT,
    apns_token      TEXT,
    app_lock_enabled BOOLEAN DEFAULT false,
    app_lock_hash   TEXT,                       -- argon2 hash of PIN
    biometric_enabled BOOLEAN DEFAULT false,
    emergency_contact_1 UUID REFERENCES users(id),
    emergency_contact_2 UUID REFERENCES users(id),
    recovery_codes  JSONB DEFAULT '[]',
    mls_identity_key TEXT,
    mls_signature_key TEXT,
    mls_epoch       BIGINT DEFAULT 0
);

CREATE INDEX idx_users_username ON users(username);
CREATE INDEX idx_users_email ON users(email);
CREATE INDEX idx_users_phone ON users(phone);

CREATE TABLE sessions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    device_name     TEXT,
    device_type     TEXT,                       -- 'android', 'windows', 'linux', 'web'
    platform        TEXT,
    ip_address      INET,
    created_at      TIMESTAMPTZ DEFAULT now(),
    last_active     TIMESTAMPTZ DEFAULT now(),
    expires_at      TIMESTAMPTZ,
    revoked         BOOLEAN DEFAULT false
);

CREATE INDEX idx_sessions_user ON sessions(user_id);
