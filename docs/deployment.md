# Vibe — Deployment Runbook

## 1. Neon (Lakebase Postgres)
```bash
npm i -g neonctl           # plan Section 3: `neon` CLI
neon auth
# neon link --org-id <org> --project-name vibe --region-id aws-eu-central-1 -y
#   (open question #4: pick region near the Oracle VPS)
neon checkout main --create
neon env pull              # writes DATABASE_URL + DATABASE_URL_UNPOOLED to vibe-server/.env
# migrations: cd vibe-server && sqlx migrate run   (uses DATABASE_URL_UNPOOLED)
# per-feature: neon checkout feat/x --create ; PR merges back to main
```

## 2. Cloudflare R2
- Create bucket (R2_BUCKET), API token (R2_ACCOUNT_ID / keys), public CDN domain (R2_PUBLIC_BASE_URL). Private bucket; app uses 15-min presigned URLs only.

## 3. Oracle Cloud Always Free VPS (ARM Ampere A1, 4 OCPU / 24 GB)
- Ubuntu 24.04 ARM. ORACLE_VPS_HOST / SSH key.
- Install: Rust, `webrtc-turn` (:3478, TURN_SHARED_SECRET), systemd unit for `vibe-server` (port 8080 behind TLS — Let's Encrypt certs, TLS_CERT_PATH/TLS_KEY_PATH, or nginx termination).
- Nightly `pg_dump` via DATABASE_URL_UNPOOLED -> R2 backup bucket. cron for FYP recompute + vacuum.
- Monitoring: prometheus+grafana self-hosted, or Loki free tier.

## 4. DNS / TLS
- A records: api.vibe.app + app.vibe.app + media.vibe.app (R2 CDN) -> VPS IP. ACME certs for api/app.

## 5. Secrets
All in vibe-server/.env (from .env.example) + GitHub Actions secrets for CI/deploy. NEVER commit .env, keys, keystores.

## 6. Builds (from Windows host, plan Section 10)
```bash
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cargo install cargo-ndk
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86 -t x86_64 build --release -p vibe-android
# -> crates/vibe-android/android/app (Gradle wrapper) -> APK/AAB -> Play Console internal track
cargo build --release -p vibe-desktop        # Windows EXE / MSI via cargo-packager
trunk build --release crates/vibe-web        # WASM -> Cloudflare Pages
```

## 7. Local dev
```bash
docker compose up -d        # Postgres + MinIO (R2 mock) + coturn
cp .env.example vibe-server/.env   # fill local values
cd vibe-server && sqlx migrate run && cargo run
```
