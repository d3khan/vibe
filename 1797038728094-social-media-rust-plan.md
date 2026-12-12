# Social Media App — Pure Rust Implementation Plan

**Project:** "Vibe" (working title) — Android-first social media with live video wallpaper USP
**Target:** Android (native), Windows (dev), Linux (native), macOS/iOS (web-only initially)
**Constraint:** 100% Rust code — no Python, Node, JS, HTML, CSS in source tree
**Status:** Greenfield — all decisions documented below

---

## 1. Chat Summary (Decisions Made)

| Topic | Decision | Rationale |
|---|---|---|
| **App type** | Social media (not media player) | Mature pure-Rust stack for every layer; media player has young codec crates, no HW accel, AV1 licensing issues |
| **Client framework** | **Slint** | Material 3 components = Android look; official mobile+desktop; royalty-free license; own DSL (not HTML/CSS); <300 KiB runtime |
| **Backend** | `axum` + `tokio` + `sqlx` + Postgres | Industry standard, compile-time checked queries, async throughout |
| **Database** | **Neon (Lakebase Postgres)** | Managed, branching DX, autoscaling, scale-to-zero, works with `sqlx`; free tier adequate pre-launch |
| **E2E encryption** | **OpenMLS** (RFC 9420 MLS) | 1.77M dl, active Dec 2026, handles 1:1 + groups natively, RustCrypto primitives |
| **Calls / screen share** | **str0m** (pure-Rust WebRTC, Sans-IO) | Ecosystem: `str0m-aws-lc-rs` (1.1M dl), `oxpulse-sfu-kit` (SFU w/ simulcast+fanout), `neteq` (jitter buffer), `aec3_rs` (echo cancellation) |
| **Video wallpaper decode** | `rust_h264` / `rusty_h264` (H.264), `rust_h265` / `oxideav-h265` (HEVC), `rav1d` (AV1 — verify license) | All pure Rust, SIMD, multithreaded HEVC; server normalizes uploads so client only needs modern set |
| **Containers** | `mp4` (16.7M dl), `matroska-demuxer` (379k dl), `containr` (MP4/MOV/MKV/WebM) | Pure Rust, mature |
| **Voice notes** | `cpal` capture → `rusty_flac` encode (faster than ffmpeg) | Pure Rust FLAC, no C deps |
| **Stickers** | `gif` (mature), `webp-rust` / `fabric_webp` (WebP enc+dec), optional Lottie (`lottie` + 2026 renderers) | All pure Rust |
| **Object storage** | **Cloudflare R2** (10 GB free, zero egress) via `object_store` S3 API | Free tier, no egress fees, S3-compatible |
| **Push notifications** | Server: `google-fcm1` (273k dl) + APNs over HTTP/2 via `rustls`; Android client: **Kotlin shim** (~100 lines) for FCM receive — accepted exception | Pure-Rust alternative = foreground WS service (heavy battery); this is the one platform-glue exception |
| **iOS web access** | Config flag `ComingSoon` now; flip to `Allow` later via config | One middleware rule + WASM check; iPad UA spoofing handled by `maxTouchPoints` detection |
| **Android web block** | UA + client-hints middleware + WASM runtime check | Snapchat-style enforcement |
| **Emergency contacts** | App-lock screen tray (Customer Care + up to 2 user contacts); calls via app's WebRTC stack; recovery = two single-use codes pushed to contacts | Social-recovery pattern, pure app-layer logic |
| **Transcoding** | **Client-side normalization at upload** (same Rust crates compile for Android NEON / desktop AVX2); server fallback queue on Oracle ARM | Kills server transcode farm need; free-tier friendly |
| **Free VPS** | **Oracle Cloud Always Free** Arm Ampere A1 (4 OCPU, 24 GB RAM, 200 GB block, 10 TB egress) | Only free tier that can actually transcode; ARM NEON works with our codec crates |
| **Neon free plan limits** | 100 CU-hrs/mo/project, 1 GB storage, 5 GB egress, 10 branches, scale-to-zero after 5 min (cannot disable) | Verified Dec 2026; 0.25 CU 24/7 ≈ 182 CU-hrs > 100 → mid-month suspension if truly 24/7; pre-launch with quiet nights fits (~90 CU-hrs) |

---

## 2. Architecture Overview

```
┌─────────────────────────────────────────────────────────────────┐
│                      Client (Slint)                             │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────────────┐  │
│  │ Android  │ │ Windows  │ │  Linux   │ │   Web (WASM)     │  │
│  │  (APK)   │ │  (EXE)   │ │  (ELF)   │ │  (Leptos/Yew)    │  │
│  └────┬─────┘ └────┬─────┘ └────┬─────┘ └────────┬─────────┘  │
│       │            │            │                 │            │
│       └────────────┴────────────┴─────────────────┘            │
│                        │                                        │
│              HTTPS / WSS (reqwest + rustls)                     │
└────────────────────────┼────────────────────────────────────────┘
                         │
┌────────────────────────┼────────────────────────────────────────┐
│              Server (axum on Oracle ARM)                        │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────────────┐  │
│  │  REST    │ │ WebSocket│ │   SFU    │ │  Transcode Fallback│  │
│  │  (axum)  │ │ (tokio-  │ │(oxpulse- │ │ (rusty_h264 enc,   │  │
│  │          │ │ tungstenite)│ sfu-kit)│  rav1e, rusty_flac)│  │
│  └────┬─────┘ └────┬─────┘ └────┬─────┘ └────────┬─────────┘  │
│       │            │            │                 │            │
│       └────────────┴────────────┴─────────────────┘            │
│                        │                                        │
│          Pooled Postgres (Neon -pooler)                         │
└────────────────────────┼────────────────────────────────────────┘
                         │
              ┌──────────┴──────────┐
              │  Cloudflare R2      │  (media, wallpapers, exports)
              │  (S3 API)           │
              └─────────────────────┘
```

---

## 3. Technology Stack (Pinned Versions — Update at Project Start)

| Layer | Crate | Version Source | Notes |
|---|---|---|---|
| **GUI** | `slint` | Latest stable (1.x) | Material 3 via `slint::material`; feature `software-renderer` for fallback |
| **Slint Material 3** | `slint-material` | GitHub main or published | Pre-built Material 3 components |
| **HTTP Client** | `reqwest` | Latest stable | `rustls-tls`, `json`, `multipart` features |
| **TLS** | `rustls` | Latest stable | `pemfile`, `dangerous-configuration` for dev certs |
| **Async Runtime** | `tokio` | Latest stable | `full` features |
| **Web Framework** | `axum` | Latest stable | `ws`, `multipart`, `json` |
| **WebSocket** | `tokio-tungstenite` | Latest stable | `rustls-tls` |
| **DB Driver** | `sqlx` | Latest stable | `postgres`, `runtime-tokio-rustls`, `migrate` |
| **DB Migrations** | `sqlx-cli` | Latest | Run with direct Neon URL |
| **Serialization** | `serde` + `serde_json` | Latest | `derive` feature |
| **E2E Encryption** | `openmls` | Latest stable | `rust-crypto` provider (HPKE via `hpke` crate) |
| **OpenMLS Provider** | `openmls-rust-crypto` / `sew-mls-crypto` | Latest | Permissive crypto (RustCrypto) |
| **WebRTC** | `str0m` | GitHub main (not crates.io) | Sans-IO; `str0m-aws-lc-rs` for crypto |
| **SFU** | `oxpulse-sfu-kit` | Latest | Simulcast + fanout for group calls/lives |
| **Jitter Buffer** | `neteq` | Latest | Rust port of WebRTC NetEq |
| **Echo Cancellation** | `aec3_rs` | Latest | Pure Rust AEC3 |
| **Audio Capture** | `cpal` | Latest | `jack` off; WASAPI (Win), ALSA (Linux), CoreAudio (macOS) |
| **Audio Output** | `rodio` | Latest | High-level on top of `cpal` |
| **Opus** | `mousiki` (validate encoder) / fallback `rusty_flac` | Latest | Verify `mousiki` encodes; FLAC for voice notes always works |
| **Video Decode** | `rust_h264`, `rust_h265`, `rav1d` | Latest | H.264/HEVC/AV1; `oxideav-h265` for 10-bit |
| **Video Encode** | `rusty_h264` (encoder), `rav1e` (AV1) | Latest | `rusty_h264` claims bit-exact vs ffmpeg |
| **Container Demux** | `mp4`, `matroska-demuxer`, `containr` | Latest | MP4/MOV/MKV/WebM |
| **Container Mux** | `mp4` (writer), `containr` (muxer) | | |
| **YUV→RGB** | `yuvutils-rs` | Latest | SIMD CPU fallback; GPU shader preferred |
| **Image** | `image`, `zune-jpeg`, `oxipng`, `webp-rust` | Latest | Stills + WebP enc/dec |
| **GIF** | `gif` | Latest | Encode + decode |
| **Lottie** | `lottie` (parser) + `frus-lottie`/`ravenrs-lottie` (renderer) | Latest | Optional premium msg anims |
| **Search** | `tantivy` | Latest | Full-text + BM25 |
| **Object Storage** | `object_store` | Latest | S3 backend → Cloudflare R2 |
| **FCM Server** | `google-fcm1` | Latest | Official google-apis-rs |
| **APNs** | Custom via `reqwest` + `rustls` (HTTP/2) | | No crate needed — raw HTTP/2 to api.push.apple.com |
| **TOTP/2FA** | `totp-rs`, `qrcode` | Latest | |
| **Password Hash** | `argon2` | Latest | `argon2` crate (RustCrypto) |
| **JWT** | `jsonwebtoken` | Latest | |
| **Rate Limit** | `moka` + `governor` (axum) | Latest | |
| **Caching** | `moka` | Latest | Async cache |
| **Config** | `config` + `serde` | Latest | TOML/env |
| **Logging** | `tracing` + `tracing-subscriber` | Latest | JSON in prod |
| **Error Handling** | `eyre` / `thiserror` | Latest | |
| **WASM Web Client** | `leptos` or `yew` | Latest | SSR + hydration; native `<video>` for playback |
| **WASM Bindings** | `web-sys`, `gloo` | Latest | `navigator.userAgentData`, `screen`, `maxTouchPoints` |
| **Neon CLI** | `neon` (npm) | Latest | `neon link`, `checkout`, `env pull` |
| **Build Android** | `cargo-ndk` / `xbuild` | Latest | From Windows host |
| **Packaging** | `cargo-packager` + `robius-packaging-commands` | Latest | APK / MSI / AppImage / DMG |

---

## 4. Database Schema (Postgres — Neon)

```sql
-- Core tables (run via sqlx migrations with DIRECT Neon URL)

CREATE EXTENSION IF NOT EXISTS "uuid-ossp";
CREATE EXTENSION IF NOT EXISTS "pgcrypto"; -- for gen_random_uuid()

-- Users & Auth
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
    fcm_token       TEXT,                       -- for push
    apns_token      TEXT,
    app_lock_enabled BOOLEAN DEFAULT false,
    app_lock_hash   TEXT,                       -- argon2 hash of PIN
    biometric_enabled BOOLEAN DEFAULT false,
    emergency_contact_1 UUID REFERENCES users(id),
    emergency_contact_2 UUID REFERENCES users(id),
    recovery_codes  JSONB DEFAULT '[]',         -- for emergency recovery
    mls_identity_key TEXT,                     -- OpenMLS identity (base64)
    mls_signature_key TEXT,
    mls_epoch       BIGINT DEFAULT 0
);

CREATE INDEX idx_users_username ON users(username);
CREATE INDEX idx_users_email ON users(email);
CREATE INDEX idx_users_phone ON users(phone);

-- Sessions (for web + device management)
CREATE TABLE sessions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    device_name     TEXT,
    device_type     TEXT,                       -- 'android', 'windows', 'linux', 'web'
    platform        TEXT,                       -- UA string
    ip_address      INET,
    created_at      TIMESTAMPTZ DEFAULT now(),
    last_active     TIMESTAMPTZ DEFAULT now(),
    expires_at      TIMESTAMPTZ,
    revoked         BOOLEAN DEFAULT false
);

CREATE INDEX idx_sessions_user ON sessions(user_id);
CREATE INDEX idx_sessions_token ON sessions(id); -- token = session id

-- MLS Groups (1:1 chats are 2-member groups)
CREATE TABLE mls_groups (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name            TEXT,                       -- null for 1:1
    avatar_url      TEXT,
    creator_id      UUID NOT NULL REFERENCES users(id),
    is_group        BOOLEAN DEFAULT false,
    created_at      TIMESTAMPTZ DEFAULT now(),
    updated_at      TIMESTAMPTZ DEFAULT now(),
    mls_group_id    BYTEA NOT NULL,             -- serialized MLS group state
    mls_epoch       BIGINT DEFAULT 0,
    settings        JSONB DEFAULT '{}'          -- disappearing_timer, etc.
);

CREATE INDEX idx_mls_groups_creator ON mls_groups(creator_id);

-- Group Memberships
CREATE TABLE group_members (
    group_id        UUID NOT NULL REFERENCES mls_groups(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role            TEXT DEFAULT 'member',      -- 'admin', 'member'
    joined_at       TIMESTAMPTZ DEFAULT now(),
    mls_leaf_index  BIGINT,                     -- MLS leaf index
    PRIMARY KEY (group_id, user_id)
);

-- Messages
CREATE TABLE messages (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    group_id        UUID NOT NULL REFERENCES mls_groups(id) ON DELETE CASCADE,
    sender_id       UUID NOT NULL REFERENCES users(id),
    content_type    TEXT NOT NULL,              -- 'text', 'image', 'video', 'voice', 'file', 'sticker', 'location', 'contact', 'call_log'
    content         TEXT,                       -- text body or media caption
    media_url       TEXT,                       -- R2 object key
    media_thumb_url TEXT,
    media_meta      JSONB,                      -- duration, dimensions, mime, size
    mls_epoch       BIGINT NOT NULL,            -- for ordering & replay
    mls_sender_idx  BIGINT NOT NULL,            -- MLS leaf index
    reply_to        UUID REFERENCES messages(id),
    forwarded_from  UUID REFERENCES users(id),
    is_disappearing BOOLEAN DEFAULT false,
    expires_at      TIMESTAMPTZ,
    view_once       BOOLEAN DEFAULT false,
    viewed_by       UUID[] DEFAULT '{}',        -- for view-once
    edited_at       TIMESTAMPTZ,
    deleted_at      TIMESTAMPTZ,
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_messages_group_epoch ON messages(group_id, mls_epoch);
CREATE INDEX idx_messages_sender ON messages(sender_id);
CREATE INDEX idx_messages_expires ON messages(expires_at) WHERE expires_at IS NOT NULL;

-- Message Reactions
CREATE TABLE message_reactions (
    message_id      UUID NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    emoji           TEXT NOT NULL,
    created_at      TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (message_id, user_id, emoji)
);

-- Read Receipts
CREATE TABLE read_receipts (
    message_id      UUID NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    read_at         TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (message_id, user_id)
);

-- Typing Indicators (ephemeral, could be Redis but Postgres is fine)
CREATE TABLE typing_indicators (
    group_id        UUID NOT NULL REFERENCES mls_groups(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    started_at      TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (group_id, user_id)
);

-- Feed / Posts (TikTok-style)
CREATE TABLE posts (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    author_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    caption         TEXT,
    media_url       TEXT NOT NULL,              -- R2 object key (video/image)
    media_thumb_url TEXT,
    media_meta      JSONB,                      -- duration, dims, codec
    watermark_applied BOOLEAN DEFAULT true,
    visibility      TEXT DEFAULT 'public',      -- 'public', 'followers', 'private'
    allow_comments  BOOLEAN DEFAULT true,
    allow_shares    BOOLEAN DEFAULT true,
    location        TEXT,
    created_at      TIMESTAMPTZ DEFAULT now(),
    updated_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_posts_author ON posts(author_id);
CREATE INDEX idx_posts_created ON posts(created_at DESC);
CREATE INDEX idx_posts_visibility ON posts(visibility) WHERE visibility = 'public';

-- Post Likes
CREATE TABLE post_likes (
    post_id         UUID NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at      TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (post_id, user_id)
);

-- Post Comments
CREATE TABLE post_comments (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    post_id         UUID NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    author_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    content         TEXT NOT NULL,
    parent_id       UUID REFERENCES post_comments(id), -- replies
    created_at      TIMESTAMPTZ DEFAULT now(),
    updated_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_comments_post ON post_comments(post_id);
CREATE INDEX idx_comments_parent ON post_comments(parent_id);

-- Shares / Reposts
CREATE TABLE post_shares (
    post_id         UUID NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    share_type      TEXT DEFAULT 'repost',       -- 'repost', 'story', 'dm'
    target_group_id UUID REFERENCES mls_groups(id),
    created_at      TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (post_id, user_id, share_type)
);

-- Follows
CREATE TABLE follows (
    follower_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    following_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at      TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (follower_id, following_id)
);

CREATE INDEX idx_follows_following ON follows(following_id);

-- Stories / Status (24h ephemeral)
CREATE TABLE stories (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    author_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    media_url       TEXT NOT NULL,
    media_thumb_url TEXT,
    media_meta      JSONB,
    caption         TEXT,
    viewers         UUID[] DEFAULT '{}',
    expires_at      TIMESTAMPTZ NOT NULL,
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_stories_author ON stories(author_id);
CREATE INDEX idx_stories_expires ON stories(expires_at);

-- Wallpapers (Live bg)
CREATE TABLE wallpapers (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name            TEXT,
    source_url      TEXT,                         -- original upload R2 key
    normalized_url  TEXT NOT NULL,                -- transcoded H.264/HEVC 720p30 R2 key
    thumb_url       TEXT,
    codec           TEXT NOT NULL,                -- 'h264', 'hevc', 'av1'
    duration_sec    REAL,
    loop_count      INT DEFAULT 0,                -- 0 = infinite
    is_default      BOOLEAN DEFAULT false,        -- bundled free wallpapers
    is_premium      BOOLEAN DEFAULT false,        -- user-uploaded = premium feature
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_wallpapers_user ON wallpapers(user_id);

-- User Settings (JSONB for flexibility)
CREATE TABLE user_settings (
    user_id         UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    theme           TEXT DEFAULT 'system',        -- 'light', 'dark', 'system', 'custom_<id>'
    accent_color    TEXT,
    font_scale      REAL DEFAULT 1.0,
    animations_enabled BOOLEAN DEFAULT true,
    sounds_enabled  BOOLEAN DEFAULT true,
    wallpaper_id    UUID REFERENCES wallpapers(id),
    wallpaper_paused BOOLEAN DEFAULT false,
    feed_algorithm  TEXT DEFAULT 'chronological', -- 'chronological', 'fyp', 'following'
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

-- Premium / Subscriptions
CREATE TABLE subscriptions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    tier            TEXT NOT NULL,                -- 'monthly', 'yearly', 'lifetime'
    status          TEXT DEFAULT 'active',        -- 'active', 'canceled', 'expired', 'grace'
    provider        TEXT,                         -- 'stripe', 'google_play', 'apple', 'manual'
    provider_sub_id TEXT,
    current_period_start TIMESTAMPTZ,
    current_period_end   TIMESTAMPTZ,
    cancel_at_period_end BOOLEAN DEFAULT false,
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_subscriptions_user ON subscriptions(user_id);

-- Gift Cards
CREATE TABLE gift_cards (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code_hash       TEXT UNIQUE NOT NULL,         -- argon2 hash
    tier            TEXT NOT NULL,
    duration_days   INT,
    redeemed_by     UUID REFERENCES users(id),
    redeemed_at     TIMESTAMPTZ,
    created_by      UUID REFERENCES users(id),    -- admin or purchaser
    created_at      TIMESTAMPTZ DEFAULT now(),
    expires_at      TIMESTAMPTZ
);

-- Reports / Moderation
CREATE TABLE reports (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    reporter_id     UUID NOT NULL REFERENCES users(id),
    target_type     TEXT NOT NULL,                -- 'user', 'post', 'message', 'group'
    target_id       UUID NOT NULL,
    reason          TEXT NOT NULL,
    details         TEXT,
    status          TEXT DEFAULT 'pending',       -- 'pending', 'reviewed', 'actioned', 'dismissed'
    moderator_id    UUID REFERENCES users(id),
    reviewed_at     TIMESTAMPTZ,
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_reports_target ON reports(target_type, target_id);
CREATE INDEX idx_reports_status ON reports(status);

-- Blocks
CREATE TABLE blocks (
    blocker_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    blocked_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at      TIMESTAMPTZ DEFAULT now(),
    PRIMARY KEY (blocker_id, blocked_id)
);

-- Push Notification Queue (for batching)
CREATE TABLE push_queue (
    id              BIGSERIAL PRIMARY KEY,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    platform        TEXT NOT NULL,                -- 'fcm', 'apns'
    payload         JSONB NOT NULL,
    priority        TEXT DEFAULT 'normal',        -- 'high', 'normal'
    attempts        INT DEFAULT 0,
    max_attempts    INT DEFAULT 3,
    next_retry      TIMESTAMPTZ DEFAULT now(),
    sent_at         TIMESTAMPTZ,
    created_at      TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_push_queue_retry ON push_queue(next_retry) WHERE sent_at IS NULL;
```

---

## 5. API Surface (REST + WebSocket)

### Auth
```
POST   /api/v1/auth/register          → {username, email?, phone?, password} → 201 {user, session}
POST   /api/v1/auth/login             → {identifier, password, device_name} → 200 {user, session}
POST   /api/v1/auth/refresh           → {refresh_token} → 200 {access, refresh}
POST   /api/v1/auth/logout            → {session_id} → 204
POST   /api/v1/auth/forgot-password   → {email|phone} → 200
POST   /api/v1/auth/reset-password    → {token, new_password} → 200
POST   /api/v1/auth/verify-email      → {token} → 200
POST   /api/v1/auth/verify-phone      → {code} → 200
POST   /api/v1/auth/2fa/enable        → → {secret, qr_code_svg}
POST   /api/v1/auth/2fa/verify        → {code} → 200 {backup_codes}
POST   /api/v1/auth/2fa/disable       → {code} → 200
```

### Users / Profile
```
GET    /api/v1/users/me               → 200 UserProfile
PATCH  /api/v1/users/me               → {display_name, avatar, status, settings} → 200
GET    /api/v1/users/:id              → 200 PublicProfile
GET    /api/v1/users/search           → ?q=&limit= → 200 [UserSummary]
POST   /api/v1/users/:id/block        → 204
DELETE /api/v1/users/:id/block        → 204
POST   /api/v1/users/:id/report       → {reason, details} → 201
```

### Chats (MLS Groups)
```
GET    /api/v1/chats                  → 200 [ChatSummary] (with last message, unread count)
POST   /api/v1/chats                  → {type: 'dm'|'group', members: [user_ids], name?} → 201 Chat
GET    /api/v1/chats/:id              → 200 ChatDetail
PATCH  /api/v1/chats/:id              → {name, avatar, settings} → 200
DELETE /api/v1/chats/:id              → 204 (leave or delete if owner)
POST   /api/v1/chats/:id/members      → {user_id, role} → 201
DELETE /api/v1/chats/:id/members/:uid → 204
GET    /api/v1/chats/:id/messages     → ?before=&limit=50 → 200 [Message]
POST   /api/v1/chats/:id/messages     → {content_type, content, media?, reply_to?} → 201
PATCH  /api/v1/messages/:id           → {content} → 200 (edit)
DELETE /api/v1/messages/:id           → 204 (delete for me / everyone)
POST   /api/v1/messages/:id/react     → {emoji} → 200
DELETE /api/v1/messages/:id/react     → {emoji} → 204
POST   /api/v1/messages/:id/read      → 204 (read receipt)
POST   /api/v1/messages/:id/forward   → {target_chat_ids[]} → 200
GET    /api/v1/chats/:id/typing       → WS event stream
```

### Calls (Signaling via WebSocket)
```
WS     /api/v1/calls/connect          → Upgrade; auth via token in query
    Client → Server: {type: 'offer', call_id, sdp, target_user_id}
    Server → Target: {type: 'incoming_call', call_id, from, sdp}
    Target → Server: {type: 'answer', call_id, sdp}
    Both   → Server: {type: 'ice', call_id, candidate}
    Server → Both: {type: 'ice', call_id, candidate}
    Server → Both: {type: 'call_ended', call_id, reason}
```

### Screen Share (Same WS, different media track)
```
Client adds video track with `contentHint: 'detail'` + `displaySurface: 'monitor'`
```

### Live Streams
```
POST   /api/v1/live/start             → {title, thumbnail} → 201 {stream_key, ingest_url}
POST   /api/v1/live/end               → {stream_key} → 200
GET    /api/v1/live/:id               → 200 {hls_url, viewer_count}
WS     /api/v1/live/:id/watch         → Viewer signaling (simulcast layers)
```

### Feed / Posts
```
GET    /api/v1/feed                   → ?algo=fyp|following|chrono&cursor= → 200 {posts[], next_cursor}
POST   /api/v1/posts                  → multipart {caption, media, visibility, location?} → 201
GET    /api/v1/posts/:id              → 200 PostDetail
DELETE /api/v1/posts/:id              → 204
POST   /api/v1/posts/:id/like         → 200
DELETE /api/v1/posts/:id/like         → 204
POST   /api/v1/posts/:id/comments     → {content, parent_id?} → 201
GET    /api/v1/posts/:id/comments     → ?cursor=&limit= → 200
POST   /api/v1/posts/:id/share        → {type, target_chat_id?} → 200
```

### Stories
```
POST   /api/v1/stories                → multipart {media, caption} → 201
GET    /api/v1/stories/tray           → 200 [StoryTray] (from followed users)
GET    /api/v1/stories/:id            → 200 StoryDetail (increments view)
DELETE /api/v1/stories/:id            → 204
```

### Wallpapers
```
GET    /api/v1/wallpapers/defaults    → 200 [Wallpaper] (bundled free)
GET    /api/v1/wallpapers/mine        → 200 [Wallpaper] (user uploads)
POST   /api/v1/wallpapers/upload      → multipart {video_file} → 202 {job_id} (client-side normalize preferred)
GET    /api/v1/wallpapers/:id/status  → 200 {status, normalized_url?, error?}
POST   /api/v1/wallpapers/:id/apply   → 200 (sets user_settings.wallpaper_id)
```

### Premium / Payments
```
GET    /api/v1/premium/plans          → 200 [Plan]
POST   /api/v1/premium/checkout       → {plan_id} → 201 {stripe_session_url}
POST   /api/v1/premium/gift           → {recipient_email, plan_id} → 201 {gift_code}
POST   /api/v1/premium/redeem         → {code} → 200
GET    /api/v1/premium/status         → 200 {is_premium, tier, expires}
```

### Settings
```
GET    /api/v1/settings               → 200 UserSettings
PATCH  /api/v1/settings               → {partial} → 200
POST   /api/v1/settings/app-lock      → {enabled, pin?, biometric?} → 200
POST   /api/v1/settings/emergency-contacts → {contact_1_id?, contact_2_id?} → 200
POST   /api/v1/settings/recovery/initiate → 200 {codes_sent_to: [contacts]}
POST   /api/v1/settings/recovery/verify   → {code_1, code_2} → 200 {new_app_lock_hash}
```

### Webhook (Stripe, FCM callbacks, etc.)
```
POST   /api/v1/webhooks/stripe        → Stripe signature verification
POST   /api/v1/webhooks/fcm           → FCM delivery receipts
```

---

## 6. WebSocket Protocol (Unified Gateway)

Single WebSocket connection per session (`/api/v1/ws`). All real-time events multiplexed.

**Message envelope:**
```json
{ "type": "event_name", "seq": 123, "payload": { ... } }
```

**Client → Server:**
- `ping` → server replies `pong`
- `subscribe` {topics: ["chat:uuid", "feed", "notifications"]}
- `typing_start` {chat_id}
- `typing_stop` {chat_id}
- `call_offer` / `call_answer` / `call_ice` / `call_end`
- `live_viewer_join` {stream_id}

**Server → Client:**
- `message_new` {chat_id, message}
- `message_edit` / `message_delete` / `message_react`
- `read_receipt` {chat_id, message_id, user_id}
- `typing` {chat_id, user_id, is_typing}
- `call_incoming` {call_id, from, sdp}
- `call_accepted` / `call_ice` / `call_ended`
- `post_new` {post} (for live feed)
- `story_new` {story}
- `notification` {notification}
- `presence` {user_id, status: 'online'|'offline'|'away'}
- `sync_complete` {chat_id, last_epoch} (after MLS catch-up)

---

## 7. Client Architecture (Slint)

### Crate Structure
```
vibe/
├── vibe-core/           # Platform-agnostic business logic (no Slint, no tokio)
│   ├── models/          # Shared types (User, Message, Chat, Post, etc.)
│   ├── mls/             # OpenMLS wrapper (group management, encryption)
│   ├── media/           # Wallpaper player, voice recorder, image picker
│   ├── sync/            # Offline-first sync engine (event log + conflict resolution)
│   ├── api/             # Generated from OpenAPI (or manual reqwest client)
│   └── crypto/          # Key storage, argon2, TOTP
├── vibe-platform/       # Platform abstraction trait + implementations
│   ├── notifications/   # FCM (Android), WNS (Windows), APNs stub, Web Push
│   ├── biometric/       # Android BiometricPrompt, Windows Hello, none (Linux)
│   ├── screen_capture/  # MediaProjection (Android), DXGI/WGC (Windows), PipeWire (Linux)
│   ├── audio/           # cpal config per platform
│   ├── fs/              # Sandbox paths, scoped storage (Android)
│   ├── webview/         # Internal browser (wry)
│   └── clipboard/       # Platform clipboard
├── vibe-android/        # Android entry point (Slint + JNI glue)
│   ├── MainActivity.kt  # Minimal: loads Slint, requests permissions, FCM token
│   └── jni/             # Rust ↔ Kotlin bridges
├── vibe-desktop/        # Windows/Linux entry point
│   └── main.rs          # Slint + platform impls
├── vibe-web/            # Leptos/Yew WASM build
│   └── src/             # Shared vibe-core + web-specific platform impls
└── vibe-server/         # axum backend (separate repo or workspace)
```

### Slint UI Structure
```
MainWindow
├── AppLockOverlay          # PIN/biometric + emergency tray (Customer Care + 2 contacts)
├── NavigationDrawer        # Chats, Feed, Stories, Live, Settings
├── ChatList                # Virtualized list, unread badges, swipe actions
├── ChatView
│   ├── MessageList         # Virtualized, bottom-anchored, MLS decrypt on scroll
│   ├── Composer            # Text, media picker, voice note (hold), sticker picker, GIF search
│   └── CallBar             # Voice/Video/Screen buttons
├── FeedView                # TikTok-style vertical pager
│   ├── PostCard            # Video player (wallpaper tech), like/comment/share, caption
│   └── FeedControls        # Pause/play, mute, speed, quality
├── StoryTray               # Horizontal avatar rings
├── StoryViewer             # Full-screen, tap edges, swipe dismiss
├── LiveView                # HLS player + chat overlay (WebView or Slint)
├── SettingsView
│   ├── AccountCenter       # Profile, security, 2FA, sessions
│   ├── AppLock             # Toggle, PIN change, biometric, emergency contacts
│   ├── Notifications       # Granular per-chat + global
│   ├── Wallpaper           # Live bg picker (defaults + premium uploads), preview, battery warning
│   ├── Themes              # Material 3 color schemes, custom accent, font scale
│   ├── Premium             # Tier, gift cards, msg anims, custom icon
│   └── About
├── WallpaperLayer          # Behind everything: video texture + YUV→RGB shader, pauses when hidden
└── EmergencyCallButton     # On AppLockOverlay: dials Customer Care / contact via app call stack
```

### Key Slint Components (Custom)
- `VideoTexture` — `wgpu` texture updated from decode thread; `yuvutils-rs` CPU fallback
- `VirtualList` — Slint doesn't have built-in; implement via `Repeater` + viewport culling or use `slint::ListView` with dynamic data
- `MediaComposer` — Image/video picker (Android `ACTION_PICK`, Windows `IFileOpenDialog`, Linux `xdg-desktop-portal`)
- `VoiceNoteRecorder` — `cpal` input stream → `rusty_flac` encode → upload with waveform preview
- `StickerPicker` — Grid of `gif`/`webp`/`lottie`; search via local index + server
- `EmergencyTray` — Shows on app-lock screen; buttons initiate `call_offer` via WS

---

## 8. Server Implementation Details

### Project Layout
```
vibe-server/
├── src/
│   ├── main.rs              # axum router, middleware stack, graceful shutdown
│   ├── config.rs            # Config struct + env parsing
│   ├── db.rs                # sqlx pool (pooled URL), migrations runner (direct URL)
│   ├── auth/                # JWT, argon2, TOTP, session middleware
│   ├── mls/                 # OpenMLS integration (group create, add/remove, encrypt/decrypt)
│   ├── api/                 # REST handlers (mod per domain)
│   ├── ws/                  # WebSocket hub (per-connection state, topic router)
│   ├── calls/               # str0m SFU integration (oxpulse-sfu-kit)
│   ├── media/               # Upload handling, R2 presigned URLs, client-normalize verification
│   ├── transcode/           # Fallback queue (rusty_h264 enc, rav1e, rusty_flac)
│   ├── wallpaper/           # Normalization pipeline, thumbnailer
│   ├── feed/                # FYP algorithm (ranking service)
│   ├── search/              # tantivy indexer (async, incremental)
│   ├── notifications/       # FCM/APNs sender, push_queue processor
│   ├── premium/             # Stripe webhook, gift cards, entitlements
│   ├── moderation/          # Reports, blocks, auto-mod (keyword)
│   └── utils/               # Error types, pagination, rate limiting
├── migrations/              # sqlx migration files (run with direct URL)
├── tests/                   # Integration tests (sqlx test DB via Neon branch)
└── Cargo.toml
```

### Middleware Stack (Order Matters)
1. `TraceLayer` (request ID, latency)
2. `CorsLayer` (allow web origin + localhost)
3. `CompressionLayer` (gzip/brotli)
4. `RateLimitLayer` (governor, per-IP + per-user)
5. `AuthLayer` (JWT validation → `Extension<AuthUser>`)
6. `SessionLayer` (load session, check revocation)
7. `BodyLimit` (10 MB JSON, 500 MB multipart)

### MLS Integration Points
- **Group creation** → `MlsGroup::new()` → store `mls_group_id` + epoch
- **Add member** → `group.add_members()` → commit → broadcast `GroupInfo` via WS
- **Remove member** → `group.remove_members()` → commit → broadcast
- **Message send** → `group.create_message()` → store ciphertext + epoch → broadcast via WS
- **Message receive** → `group.decrypt()` → verify epoch monotonicity → persist plaintext (for search) + ciphertext
- **Key rotation** → periodic `group.initiate_key_rotation()` (hourly or on member change)
- **State sync** → new device fetches `mls_group_id` + epoch from server → `MlsGroup::join()` with `KeyPackage` → server sends `Welcome` → decrypt history

### SFU (Group Calls / Lives)
- Use `oxpulse-sfu-kit` — handles simulcast (multiple resolutions), fanout, per-peer routing
- Ingest: client publishes 3 layers (180p/360p/720p) via str0m
- SFU selects layer per viewer based on bandwidth (REMB) and screen size
- Live streams: same SFU, one publisher → many viewers; record to R2 for replay
- TURN: `webrtc-turn` crate (pure Rust) on same VPS; credentials via REST endpoint

### Transcoding Fallback (Server-Side)
- Queue: `push_queue` table (or Redis if added later)
- Worker: `tokio` task pool, picks jobs, runs `rusty_h264` encoder (H.264) or `rav1e` (AV1) via `Command` or library calls
- Output: writes normalized MP4 to R2 via presigned PUT
- Callback: updates `wallpapers.normalized_url` or `posts.media_url`, notifies client via WS

### FYP Algorithm (Ranking Service)
- Inputs: user interactions (like, comment, share, watch_time, completion_rate), post metadata (recency, author affinity, media type), graph (follows, co-engagement)
- Model: Lightweight logistic regression or gradient boosted trees via `linfa`/`xgboost-rs` (or hand-rolled: score = Σ wᵢ·signalᵢ)
- Serving: Pre-compute scores nightly (cron via `Function Trigger` or VPS cron) → store top-N per user in `user_feed_cache` table; API merges with real-time inserts
- Cold start: Popular posts + follow graph proximity

### Search (tantivy)
- Index: messages (text), posts (caption), users (username, display_name)
- Incremental: background worker commits every 5s or on batch
- Query: BM25 + phrase + fuzzy; API: `GET /api/v1/search?q=&type=messages|posts|users&limit=`

---

## 9. Media Pipeline (Upload → Normalize → Serve)

### Client-Side Normalization (Preferred)
1. User picks video (any format supported by `matroska-demuxer` + `mp4` + `containr`)
2. Client demuxes → decodes with `rust_h264`/`rust_h265`/`rav1d`/`oxideav`
3. Downscale to 720p (max), cap 30 fps, burn watermark (shader overlay)
4. Encode with `rusty_h264` (H.264 High 4.2) or `rav1e` (AV1 — slower, premium)
4. Upload normalized MP4 + thumbnail to R2 via presigned PUT (server returns presigned URL after `POST /api/v1/media/presign`)
5. Server verifies: probes first 1 MB (`mp4` crate) → confirms codec/resolution/fps/watermark → stores metadata

### Server-Side Fallback
- For legacy formats client can't decode, or premium AV1 encode too slow on device
- Client uploads original → server queues transcode job → worker normalizes → updates record

### Wallpaper-Specific
- Default wallpapers: pre-baked in binary (via `include_bytes!` or sidecar assets) — no download
- Premium uploads: same pipeline, but stored per-user; client loops normalized file
- Client player: `VideoTexture` (wgpu) → YUV→RGB shader → renders as bottom layer under UI
- Battery safeguards: `AppLifecycle` listener pauses decode when app backgrounded or wallpaper covered; `data_saver` setting caps at 720p30; `low_battery` listener (Android `BatteryManager`, Windows `SYSTEM_POWER_STATUS`) auto-pauses

---

## 10. Infrastructure & Deployment

### Oracle Cloud Always Free (VPS)
- **Shape**: VM.Standard.A1.Flex (4 OCPU, 24 GB RAM) — ARM Ampere A1
- **OS**: Ubuntu 24.04 LTS (ARM) or Arch Linux ARM
- **Services on VPS**:
  - `vibe-server` (axum, port 80/443 via systemd)
  - `coturn` alternative: `webrtc-turn` (pure Rust TURN, port 3478)
  - `nginx` (TLS termination, static file proxy for web build) — optional; axum can do TLS via `rustls` + `tokio-rustls`
  - `cron` for FYP recompute, DB vacuum, backup script
- **Backup**: Nightly `pg_dump` (via direct Neon URL) → R2
- **Monitoring**: `prometheus` + `grafana` (self-hosted) or ship logs to Loki (free tier)

### Neon Setup
```bash
# One-time
neon auth
neon link --org-id <org> --project-name vibe --region-id aws-eu-central-1 -y
neon checkout main --create
neon env pull   # writes DATABASE_URL, DATABASE_URL_UNPOOLED to .env
```

### Neon Branching Workflow (Per Feature)
```bash
# Start feature
neon checkout feat/add-voice-notes --create
# DATABASE_URL now points to new branch with copy of main data
# Run migrations: sqlx migrate run (uses DATABASE_URL_UNPOOLED)
# Develop, test against real data
# When done: PR → CI runs migrations on branch → merge → neon checkout main && neon env pull
```

### CI/CD (GitHub Actions)
- **On push**: `cargo check`, `cargo test`, `cargo clippy`, `cargo fmt --check`
- **On PR**: spin up Neon branch (`neon checkout pr-123 --create`), run integration tests against it
- **On merge to main**: Build release binaries (Windows MSI, Linux AppImage, Android APK via `cargo-ndk`), sign, upload to GitHub Releases
- **Web deploy**: Build WASM (`cargo leptos build --release`), deploy to Cloudflare Pages / Vercel / Netlify

### Android Build (from Windows)
```bash
# Prereqs: Android SDK (cmdline-tools), NDK r26+, Java 17
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cargo install cargo-ndk
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86 -t x86_64 build --release -p vibe-android
# Output: target/aarch64-linux-android/release/libvibe_android.so
# Package with Gradle (minimal wrapper) → APK/AAB
```

---

## 11. Security Checklist

- [ ] All passwords: `argon2id` (memory=64MB, time=3, parallelism=4)
- [ ] JWT: RS256, 15-min access, 30-day refresh (rotating), `kid` in header
- [ ] TLS: `rustls` only; certs via Let's Encrypt (ACME) or self-signed for dev
- [ ] SQL: `sqlx` compile-time checked queries — no raw SQL strings
- [ ] MLS: OpenMLS with `sew-mls-crypto` (permissive) or `openmls-rust-crypto`; identity keys in secure enclave (Android Keystore, Windows DPAPI, Linux `secret-service`)
- [ ] FCM/APNs: tokens stored encrypted at rest (chacha20poly1305 + user-derived key)
- [ ] R2: Private bucket; presigned URLs (15-min TTL) for upload/download
- [ ] Rate limits: Auth endpoints 5/min/IP; API 100/min/user; WS 50 msg/sec
- [ ] CORS: Allow `https://app.vibe.app`, `http://localhost:*`, `capacitor://localhost` (Android WebView)
- [ ] CSP: `default-src 'self'; script-src 'self'; connect-src 'self' wss://api.vibe.app https://fcm.googleapis.com; img-src 'self' data: https://*.r2.cloudflarestorage.com; media-src 'self' https://*.r2.cloudflarestorage.com;`
- [ ] HSTS, X-Frame-Options, Referrer-Policy headers
- [ ] Dependency audit: `cargo audit` in CI; `cargo deny` for licenses (no GPL/AGPL except `rav1d-safe` if used — track separately)

---

## 12. Risk Register & Mitigations

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| `mousiki` Opus encoder incomplete | Medium | Calls/voice notes need Opus | Validate in Week 1; fallback: FLAC for VNs, G.711 for calls (trivial to implement) |
| `rav1d` license (AGPL via `rav1d-safe`) | Low | AV1 wallpaper blocked | Use `memorysafety/rav1d` (BSD-2) or `slain-av1` if stabilized; server transcodes AV1→HEVC for client |
| Neon Free 100 CU-hrs cap mid-month | High at traction | API suspended (HTTP 402) | Monitor usage; upgrade to Launch (~$2-12/mo) at first sign; or move prod to self-hosted Postgres on Oracle |
| iPad UA spoofing bypasses web block | Medium | iPad users access web version | WASM-side `maxTouchPoints > 1 && platform == 'MacIntel'` check + server `Sec-CH-UA-Form-Factor` |
| Battery drain from live wallpaper | High | Uninstalls, bad reviews | Default 720p30, pause when hidden, battery listener auto-pause, data-saver cap, warning sheet |
| Screen capture on Wayland (Linux) | Medium | Screen share broken | Implement PipeWire + `xdg-desktop-portal` path; test on GNOME/KDE |
| FCM Kotlin shim maintenance | Low | Android push breaks | Keep shim minimal (~100 lines); pin `com.google.firebase:firebase-messaging` version |
| Neon cold starts (~300-700ms) | High (idle periods) | First message latency | Accept pre-launch; keepalive not worth CU-hour budget; upgrade to Launch disables scale-to-zero |
| Slint Material 3 customization effort | Medium | UI doesn't feel "Android" | Allocate 2 weeks for theme system; use `slint-material` as base, extend via `slint!` macros |
| Group call SFU scaling | Low initially | Quality drops >10 participants | `oxpulse-sfu-kit` supports simulcast; monitor; migrate to dedicated media servers later |

---

## 13. Implementation Phases (Milestones)

### Phase 0 — Foundations (Week 1-2)
- [ ] Workspace setup: `cargo new --workspace vibe`
- [ ] Slint `MainWindow` + Material 3 theme + navigation drawer
- [ ] Platform abstraction trait + Windows/Android stubs
- [ ] Neon project + branching workflow + first migration (`users` table)
- [ ] axum server skeleton + pooled/direct DB pools + JWT auth + argon2
- [ ] CI pipeline: check, test, clippy, fmt, Neon branch per PR
- [ ] **Spikes (must pass before Phase 1):**
  - Slint + `rust_h264` decode → wgpu texture → renders as wallpaper behind UI (Windows)
  - `str0m` 1:1 audio call on Windows (mic → Opus → str0m → neteq → speaker)
  - OpenMLS 1:1 encrypted message round-trip (create group, encrypt, decrypt)
  - `mousiki` Opus encode test (verify it produces valid Opus packets)
  - Android `cargo-ndk` build → APK → runs on emulator (shows Slint window)
  - Client-side video normalize: pick MP4 → decode → downscale → `rusty_h264` encode → upload to R2 presigned URL

### Phase 1 — Core Messaging (Week 3-5)
- [ ] User auth: register, login, JWT, refresh, logout, 2FA (TOTP + QR)
- [ ] MLS group creation (DM = 2-member group), add/remove members
- [ ] Message send/receive: text, edit, delete, reply, forward
- [ ] Read receipts, typing indicators (WS)
- [ ] Push notifications (FCM server + Kotlin shim + APNs)
- [ ] App lock: PIN + biometric (Windows Hello / Android BiometricPrompt) + emergency tray (Customer Care button only)
- [ ] Emergency contacts CRUD + recovery flow (initiate → codes sent → verify via call → unlock)
- [ ] Media messages: image (client normalize → WebP), voice note (FLAC), file (brotli + chunked)
- [ ] Search (tantivy) on messages
- [ ] Settings: theme, notifications, wallpaper (defaults only), app lock, emergency contacts

### Phase 2 — Feed & Social (Week 6-8)
- [ ] Posts: create (video/image), caption, visibility, location
- [ ] Feed API: chronological + following + FYP (ranking service stub)
- [ ] Feed client: vertical pager, video player (reuse wallpaper `VideoTexture`), pause/play/mute/speed
- [ ] Likes, comments (threaded), shares (repost, DM, story)
- [ ] Stories: create (24h), tray, viewer, swipe navigation
- [ ] Follows / followers / suggestions
- [ ] FYP ranking: nightly job + cache table + real-time merge
- [ ] Watermark burn-in on download/share (server transcode fallback)
- [ ] Reporting + blocking + moderation queue

### Phase 3 — Calls & Live (Week 9-11)
- [ ] 1:1 voice call (str0m + neteq + aec3_rs)
- [ ] 1:1 video call (camera capture + `rusty_h264` encode)
- [ ] Screen share (DXGI Windows / MediaProjection Android)
- [ ] Group calls via `oxpulse-sfu-kit` (simulcast, max 8 initially)
- [ ] Live streaming: ingest → SFU fanout → HLS recording (post-live replay)
- [ ] Call history in chat (message type `call_log`)
- [ ] Emergency call from app-lock tray (Customer Care + contacts)

### Phase 4 — Wallpaper & Premium (Week 12-14)
- [ ] Premium wallpaper upload → client normalize → server verify
- [ ] Wallpaper picker: defaults (bundled) + user uploads, preview, apply
- [ ] Battery warning sheet (shown once, dismissible, links to settings)
- [ ] Premium tier: Stripe checkout, webhook, entitlements
- [ ] Gift cards: generate, redeem, gift via email
- [ ] Premium perks: msg anims (Lottie), extra themes, custom app icon (Android activity-alias JNI), no ads
- [ ] AI chatbot: `candle` server-side (small model) or API proxy

### Phase 5 — Polish & Ship (Week 15-16)
- [ ] iOS web "Coming Soon" page + config flag flip test
- [ ] Android build: signing, Play Console internal test track
- [ ] Windows: MSI installer, auto-update (custom or `cargo-update` style)
- [ ] Linux: AppImage + `.deb` + `.rpm`
- [ ] Web: Leptos SSR + hydration, native `<video>` for feed
- [ ] Load test: 1k concurrent WS, 100 calls, feed scroll
- [ ] Accessibility: Slint `accesskit` integration, TalkBack/VoiceOver labels
- [ ] Docs: API (OpenAPI), architecture, deployment runbook
- [ ] Launch 🚀

---

## 14. Validation / Acceptance Criteria (Per Phase)

| Phase | Must Pass |
|---|---|
| 0 | All 6 spikes green; `cargo test` passes; Neon branch workflow works; Android APK runs on emulator |
| 1 | E2E encrypted chat between 2 Android emulators + Windows; messages persist; read receipts sync; app lock blocks UI; emergency call connects to Customer Care (test number); media uploads play |
| 2 | Feed scrolls 60fps on mid Android; video pauses on scroll away; likes/comments real-time; stories 24h expiry works; FYP returns ranked posts |
| 3 | 1:1 video call 5 min no glitch (Windows↔Android); screen share shows desktop; group call 4 people audible; live stream ingest→viewer works |
| 4 | Premium upload plays as wallpaper; Stripe checkout completes; gift card redeems; AI chatbot replies |
| 5 | APK installs on physical Android; MSI installs on clean Windows; web loads on Safari/Chrome/Firefox; zero `cargo audit` findings |

---

## 15. Open Questions (Resolve Before Phase 0 Ends)

1. **App name / package ID** — decide for `com.vibe.app` (Android) + bundle ID (iOS later)
2. **Customer Care identity** — dedicated bot user? Staff accounts with special role?
3. **Stripe account** — need live keys for Phase 4; test mode works for dev
4. **Neon region** — pick `aws-eu-central-1` (Frankfurt) or `aws-us-east-1` based on Oracle VPS region
5. **Default wallpaper assets** — source 3-5 loops (CC0 or create); target 720p30 H.264, <5 MB each
6. **Lottie stickers** — include in MVP or Phase 4? (Parser exists; renderer choice: `frus-lottie` vs custom)
7. **Analytics / telemetry** — custom events via WS to server (no Google Analytics); decide event taxonomy
8. **Legal / Privacy** — GDPR export/delete endpoints needed pre-launch; DPA for Neon/R2/Stripe

---

## 16. File Deliverables for Implementing Agent

This plan is the single source of truth. The implementing agent should create:
- `vibe/` workspace with crates per Section 7
- `vibe-server/` per Section 8
- `migrations/*.sql` matching Section 4
- `OpenAPI.yaml` generated from Section 5 handlers
- `docker-compose.yml` for local dev (Postgres + MinIO for R2 mock + TURN)
- `.github/workflows/ci.yml` + `deploy.yml`
- `docs/architecture.md` (this plan condensed)
- `docs/api.md` (from OpenAPI)
- `docs/deployment.md` (Oracle VPS + Neon + R2 + DNS)

---

## 17. Contact / Escalation

- **Architecture questions**: Refer to this plan; if ambiguity remains, open a GitHub Discussion in the repo
- **Blockers**: Slack `#vibe-engineering` (or Discord) — tag `@lead`
- **Security issues**: Email `security@vibe.app` (PGP key in repo)

---

*Plan generated from research chat 2026-12-12. All crate versions are "latest stable at project start" — pin exact versions in `Cargo.toml` on Day 1.*