# TODO — everything that needs attention (single source of truth)

**No TODO markers exist anywhere else in the repo.** Data/secrets/decisions you gather go into
**`FILL-IN.md`** — when you have values, send that file back and the changes get applied
(.env, manifests, CI secrets, docs). The work items below are engineering tasks, tracked here.

---

## A. Fill in your data (FILL-IN.md)
- [ ] Identity & decisions: app name/package id, GitHub repo URL, Customer Care user ID, domains, legal URLs, PGP key, Lottie (mvp/phase4), analytics taxonomy, default wallpaper files, Android keystore path.
- [ ] Neon: org/project/region + both DATABASE_URLs (run `neon link` + `neon env pull`, paste into FILL-IN.md §2).
- [ ] Cloudflare R2: account id, API token, bucket (+ media CDN domain).
- [ ] JWT RS256 key pair (generate with openssl; paste PEMs or paths).
- [ ] TLS cert paths (Let's Encrypt) + DNS A records for api/web/media domains.
- [ ] FCM service-account JSON + sender id. APNs .p8/key/team ids (iOS later).
- [ ] TURN shared secret + Oracle VPS public IP/host + SSH key (as CI secret only).
- [ ] Stripe keys + webhook secret + price IDs.
- [ ] SMTP credentials.
- [ ] Flags: IOS_WEB_ACCESS (ComingSoon → Allow), BLOCK_ANDROID_WEB, MODERATION_KEYWORDS.
- [ ] GitHub Actions secrets list (FILL-IN.md §12).

## B. First run (local)
- [ ] `docker compose up -d` (Postgres + MinIO + coturn)
- [ ] `cp .env.example vibe-server/.env`, fill from FILL-IN.md
- [ ] `cd vibe-server && sqlx migrate run && cargo run`
- [ ] Smoke: register → login → GET /users/me → create chat → send message → WS `message_new`

## C. Phase 0 — spikes that must pass before Phase 1 (plan Section 13)
- [ ] Slint + rust_h264 decode → wgpu texture → WallpaperLayer behind UI (Windows)
- [ ] str0m 1:1 audio call on Windows (mic → Opus → neteq → speaker); validate `mousiki` Opus encode
- [ ] OpenMLS 1:1 encrypted round-trip — enable vibe-core feature `mls`, replace stubs in vibe-core/src/mls + vibe-server/src/mls
- [ ] `cargo ndk` build → APK runs on Android emulator (Slint window)
- [ ] Client-side video normalize: pick MP4 → demux (containr) → decode → downscale 720p30 → watermark → rusty_h264/rav1e encode → presigned PUT to R2 → server verify (vibe-server/src/media)
- [ ] CI: cargo check/test/clippy/fmt + cargo audit blocking; Neon branch per PR integration job (wire NEON_API_KEY)

## D. Phase 1 — core messaging
- [ ] Password reset / email verify / phone OTP (wire Mailer + SMS provider; handlers in vibe-server/src/auth)
- [ ] 2FA verify persistence (dedicated column), backup codes (10 single-use, hashed)
- [ ] Refresh-token rotation (store hash, revoke on reuse)
- [ ] MLS real integration end-to-end: group create/add/remove commits broadcast over WS, epoch monotonicity on decrypt, Welcome/KeyPackage multi-device sync, hourly key rotation
- [ ] Chat detail/patch/delete, member add/remove, message edit/delete/react/read/forward (501 stubs in api/chats.rs)
- [ ] Media messages: image (WebP normalize), voice note (cpal → rusty_flac), file (brotli + chunked)
- [ ] Push: FCM sender is implemented (notifications/mod.rs); APNs sender stub; push_queue worker retry loop
- [ ] App lock: PIN + biometric per platform (vibe-platform), emergency contacts CRUD, recovery flow (initiate → codes to contacts → verify via app call → new lock hash)
- [ ] tantivy search indexer (replace ILIKE fallback in api/search.rs; index messages/posts/users, 5s commits)
- [ ] Settings: full notification prefs, blocked/muted lists

## E. Phase 2 — feed & social
- [ ] Posts CRUD (multipart), likes, threaded comments, shares (repost/story/dm) — stubs in api/posts.rs
- [ ] Stories create/tray/view/delete, 24h expiry sweeper — stubs in api/stories.rs
- [ ] Follows + suggestions; feed algos: chrono/following live, FYP scoring upgrade (nightly precompute, linfa/xgboost-rs, cache table, real-time merge)
- [ ] Client FeedView/StoryTray/StoryViewer in Slint (ui/app.slint), VideoTexture player reuse, pause-on-scroll, 60fps target
- [ ] Watermark burn-in on download/share
- [ ] Moderation queue + auto keyword flag (moderation/mod.rs helpers exist)

## F. Phase 3 — calls & live
- [ ] 1:1 voice (str0m + neteq + aec3_rs) and video (camera → rusty_h264) calls; signaling already flows over WS
- [ ] Screen share per OS (MediaProjection Android, DXGI/WGC Windows, PipeWire+portal Linux)
- [ ] Group calls via oxpulse-sfu-kit (simulcast 180/360/720, fanout, max 8 initially) — vibe-server/src/calls
- [ ] Live streaming: ingest → SFU fanout → HLS record to R2 — vibe-server/src/live + api/live
- [ ] Call history (message type `call_log`); emergency call from app-lock tray
- [ ] TURN server on VPS (webrtc-turn, :3478, shared secret) — creds endpoint live in api/calls.rs

## G. Phase 4 — wallpaper & premium
- [ ] Premium wallpaper upload pipeline: presign → client normalize → server verify/fallback transcode worker → status → apply; thumbnailer
- [ ] Wallpaper picker UI with preview + battery warning sheet; battery/hidden auto-pause
- [ ] Stripe checkout sessions + webhook event handling (signature verification already in api/webhooks.rs; entitlements in premium/mod.rs)
- [ ] Gift cards generate/redeem (redeem is live), email delivery
- [ ] Premium perks: Lottie message anims, extra themes, custom Android app icon (activity-alias), ad-free
- [ ] AI chatbot (candle small model server-side or API proxy)

## H. Phase 5 — polish & ship
- [ ] iOS web ComingSoon page + flag flip test (UA + client hints + WASM maxTouchPoints)
- [ ] Android: signing, Play Console internal track; Windows MSI; Linux AppImage/.deb/.rpm; auto-update
- [ ] Web build (Leptos WASM) → Cloudflare Pages; native <video> for feed
- [ ] Load test: 1k concurrent WS, 100 calls, feed scroll (tests/integration.rs placeholders)
- [ ] Accessibility: Slint accesskit, TalkBack/VoiceOver labels
- [ ] GDPR: data export + delete endpoints, DPA with Neon/R2/Stripe
- [ ] Monitoring: prometheus+grafana or Loki; nightly pg_dump → R2; FYP recompute cron
- [ ] cargo audit clean; license check (cargo deny; rav1d AGPL tracked separately)
- [ ] Launch

## I. Standing risks to watch (plan Section 12)
- Neon free-tier 100 CU-hr/mo cap → monitor, upgrade at first traction
- Live-wallpaper battery drain → 720p30 default, auto-pause, data-saver cap
- iPad UA spoofing → maxTouchPoints + Sec-CH-UA-Form-Factor checks
- Neon cold starts after scale-to-zero → accept pre-launch
