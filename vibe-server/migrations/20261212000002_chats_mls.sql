-- MLS groups + memberships (plan Section 4). 1:1 chats are 2-member groups.
CREATE TABLE mls_groups (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name            TEXT,
    avatar_url      TEXT,
    creator_id      UUID NOT NULL REFERENCES users(id),
    is_group        BOOLEAN DEFAULT false,
    created_at      TIMESTAMPTZ DEFAULT now(),
    updated_at      TIMESTAMPTZ DEFAULT now(),
    mls_group_id    BYTEA NOT NULL,
    mls_epoch       BIGINT DEFAULT 0,
    settings        JSONB DEFAULT '{}'
);

CREATE INDEX idx_mls_groups_creator ON mls_groups(creator_id);

CREATE TABLE group_members (
    group_id        UUID NOT NULL REFERENCES mls_groups(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role            TEXT DEFAULT 'member',      -- 'admin', 'member'
    joined_at       TIMESTAMPTZ DEFAULT now(),
    mls_leaf_index  BIGINT,
    PRIMARY KEY (group_id, user_id)
);
