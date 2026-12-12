-- Wallpapers, user settings, subscriptions, gift cards, reports, blocks, push queue (plan Section 4)
CREATE TABLE wallpapers (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name            TEXT,
    source_url      TEXT,
    normalized_url  TEXT NOT NULL,
    thumb_url       TEXT,
    codec           TEXT NOT NULL,                -- 'h264', 'hevc', 'av1'
    duration_sec    REAL,
    loop_count      INT DEFAULT 0,                -- 0 = infinite
    is_default      BOOLEAN DEFAULT false,
    is_premium      BOOLEAN DEFAULT false,
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_wallpapers_user ON wallpapers(user_id);

CREATE TABLE user_settings (
    user_id         UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    theme           TEXT DEFAULT 'system',
    accent_color    TEXT,
    font_scale      REAL DEFAULT 1.0,
    animations_enabled BOOLEAN DEFAULT true,
    sounds_enabled  BOOLEAN DEFAULT true,
    wallpaper_id    UUID REFERENCES wallpapers(id),
    wallpaper_paused BOOLEAN DEFAULT false,
    feed_algorithm  TEXT DEFAULT 'chronological',
    notification_prefs JSONB DEFAULT '{}',
    privacy_prefs   JSONB DEFAULT '{}',
    custom_emoji    JSONB DEFAULT '[]',
    blocked_users   UUID[] DEFAULT '{}',
    muted_users     UUID[] DEFAULT '{}',
    muted_keywords  TEXT[] DEFAULT '{}',
    data_saver      BOOLEAN DEFAULT false,
    language        TEXT DEFAULT 'en',
    updated_at      TIMESTAMPTZ DEFAULT now()
);

CREATE TABLE subscriptions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    tier            TEXT NOT NULL,                -- 'monthly', 'yearly', 'lifetime'
    status          TEXT DEFAULT 'active',
    provider        TEXT,                         -- 'stripe', 'google_play', 'apple', 'manual'
    provider_sub_id TEXT,
    current_period_start TIMESTAMPTZ,
    current_period_end   TIMESTAMPTZ,
    cancel_at_period_end BOOLEAN DEFAULT false,
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_subscriptions_user ON subscriptions(user_id);

CREATE TABLE gift_cards (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code_hash       TEXT UNIQUE NOT NULL,         -- argon2 hash
    tier            TEXT NOT NULL,
    duration_days   INT,
    redeemed_by     UUID REFERENCES users(id),
    redeemed_at     TIMESTAMPTZ,
    created_by      UUID REFERENCES users(id),
    created_at      TIMESTAMPTZ DEFAULT now(),
    expires_at      TIMESTAMPTZ
);

CREATE TABLE reports (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    reporter_id     UUID NOT NULL REFERENCES users(id),
    target_type     TEXT NOT NULL,                -- 'user', 'post', 'message', 'group'
    target_id       UUID NOT NULL,
    reason          TEXT NOT NULL,
    details         TEXT,
    status          TEXT DEFAULT 'pending',
    moderator_id    UUID REFERENCES users(id),
    reviewed_at     TIMESTAMPTZ,
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_reports_target ON reports(target_type, target_id);
CREATE INDEX idx_reports_status ON reports(status);

CREATE TABLE blocks (
    blocker_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    blocked_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at      TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (blocker_id, blocked_id)
);

CREATE TABLE push_queue (
    id              BIGSERIAL PRIMARY KEY,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    platform        TEXT NOT NULL,                -- 'fcm', 'apns'
    payload         JSONB NOT NULL,
    priority        TEXT DEFAULT 'normal',
    attempts        INT DEFAULT 0,
    max_attempts    INT DEFAULT 3,
    next_retry      TIMESTAMPTZ DEFAULT now(),
    sent_at         TIMESTAMPTZ,
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_push_queue_retry ON push_queue(next_retry) WHERE sent_at IS NULL;
