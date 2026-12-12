# Vibe — Architecture (condensed from 1797038728094-social-media-rust-plan.md)

```
Client (Slint, 100% Rust; one ~100-line Kotlin FCM shim on Android)
  vibe-core (models, api client, crypto, mls, media, sync — no Slint/tokio)
  vibe-platform (traits: notifications, biometric, capture, audio, fs, clipboard)
  vibe-desktop (Windows/Linux)   vibe-android (APK via cargo-ndk)   vibe-web (Leptos WASM)
        | HTTPS / WSS (reqwest + rustls)
Server (axum + tokio + sqlx) on Oracle Cloud Always Free ARM VPS
  REST + unified WS gateway (/api/v1/ws) + SFU (oxpulse-sfu-kit) + transcode fallback
        |
  Neon Lakebase Postgres (-pooler for app, direct for migrations)   Cloudflare R2 (S3 API)
```

Key decisions (plan Section 1): Slint UI, axum backend, Neon DB, OpenMLS E2E, str0m WebRTC,
pure-Rust codecs, R2 storage, client-side media normalization, Oracle free VPS for fallback transcode.

See the plan file for the full decision table, schema, API, phases, and risk register.
This repo is the implementation scaffold of that plan; `` marks every spot that
needs your input (listed in TODO.md).
