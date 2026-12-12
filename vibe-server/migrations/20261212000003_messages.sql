-- Messages, reactions, receipts, typing (plan Section 4)
CREATE TABLE messages (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    group_id        UUID NOT NULL REFERENCES mls_groups(id) ON DELETE CASCADE,
    sender_id       UUID NOT NULL REFERENCES users(id),
    content_type    TEXT NOT NULL,              -- 'text', 'image', 'video', 'voice', 'file', 'sticker', 'location', 'contact', 'call_log'
    content         TEXT,
    media_url       TEXT,
    media_thumb_url TEXT,
    media_meta      JSONB,
    mls_epoch       BIGINT NOT NULL,
    mls_sender_idx  BIGINT NOT NULL,
    reply_to        UUID REFERENCES messages(id),
    forwarded_from  UUID REFERENCES users(id),
    is_disappearing BOOLEAN DEFAULT false,
    expires_at      TIMESTAMPTZ,
    view_once       BOOLEAN DEFAULT false,
    viewed_by       UUID[] DEFAULT '{}',
    edited_at       TIMESTAMPTZ,
    deleted_at      TIMESTAMPTZ,
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_messages_group_epoch ON messages(group_id, mls_epoch);
CREATE INDEX idx_messages_sender ON messages(sender_id);
CREATE INDEX idx_messages_expires ON messages(expires_at) WHERE expires_at IS NOT NULL;

CREATE TABLE message_reactions (
    message_id      UUID NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    emoji           TEXT NOT NULL,
    created_at      TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (message_id, user_id, emoji)
);

CREATE TABLE read_receipts (
    message_id      UUID NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    read_at         TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (message_id, user_id)
);

CREATE TABLE typing_indicators (
    group_id        UUID NOT NULL REFERENCES mls_groups(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    started_at      TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (group_id, user_id)
);
