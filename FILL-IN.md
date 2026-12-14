# FILL-IN — your data goes here

Fill in every field below as you get the data. When ready, send this file back and I will
apply all of it into the project (env files, manifests, config, CI secrets list, docs).
Leave a field blank if you don't have it yet — blanks are simply skipped.
Anything still containing `<...>` in the repo counts as unfilled.

---

## 1. Identity & decisions
```yaml
app_name: Vibe
app_package_id:                 # e.g. com.vibe.app (Android applicationId, APNs bundle id, default)
github_repo_url: https://github.com/d3khan/vibe/
customer_care_user_id:          # UUID of the Customer Care account (bot or staff role) used by the app-lock emergency call
domains:
  api:                          # e.g. api.vibe.app
  web:                          # e.g. app.vibe.app
  media_cdn:                    # e.g. media.vibe.app (Cloudflare custom domain on the R2 bucket)
privacy_policy_url:
terms_url:
security_contact_email:         # e.g. security@vibe.app
security_pgp_public_key:        # paste PEM block, or a path where I should write it
lottie_stickers:                # "mvp" or "phase4"
analytics_taxonomy:             # short list of event names, or "skip"
default_wallpapers:             # list of CC0 video file names you will drop into crates/vibe-core/assets/wallpapers/
android_keystore_path:          # local path to .keystore (NEVER paste the keystore itself; I only reference the path)
```

## 2. Neon (Lakebase Postgres) — DONE (values live in gitignored vibe-server/.env, do not paste secrets here)
```yaml
neon_org_id: org-purple-block-98478395
neon_project_id: ancient-rice-45910497
neon_project_name: vibe-db
neon_region: aws-eu-central-1
DATABASE_URL: <in vibe-server/.env — pooled …-pooler…>
DATABASE_URL_UNPOOLED: <in vibe-server/.env — direct>
```

## 3. Object storage — Neon Object Storage (S3-compatible; replaces Cloudflare R2, no code change)
```yaml
R2_ENDPOINT (AWS_ENDPOINT_URL_S3): https://br-purple-snow-bgkkjwid.storage.c-9.eu-central-1.aws.neon.tech
R2_REGION (AWS_REGION): eu-central-1
R2_BUCKET: vibe-media           # provisioned on the production branch
R2_ACCOUNT_ID:                  # unused with Neon
R2_PUBLIC_BASE_URL:             # empty = presigned URLs only
R2_ACCESS_KEY_ID / R2_SECRET_ACCESS_KEY: <in vibe-server/.env only — ROTATE these, they were pasted in chat>
```

## 4. JWT signing keys (RS256) — `openssl genrsa -out jwt_private.pem 4096; openssl rsa -in jwt_private.pem -pubout -out jwt_public.pem`
```yaml
JWT_PRIVATE_KEY_PEM:            # paste the PEM block (I will write jwt_private.pem) — or give a path
JWT_PUBLIC_KEY_PEM:             # paste the public PEM block — or give a path
```

## 5. TLS / DNS
```yaml
TLS_CERT_PATH:                  # Let's Encrypt fullchain.pem path on the VPS
TLS_KEY_PATH:                   # privkey.pem path
```

## 6. FCM (Android push) — Firebase console → service account key JSON
```yaml
FCM_SERVICE_ACCOUNT_JSON:       # paste the whole JSON (I will write fcm-service-account.json, gitignored)
FCM_SENDER_ID:
```

## 7. APNs (iOS, later)
```yaml
APNS_KEY_P8:                    # paste the .p8 content (I will write the file, gitignored)
APNS_KEY_ID:
APNS_TEAM_ID:
```

## 8. TURN / Oracle VPS
```yaml
TURN_SHARED_SECRET:             # random hex (openssl rand -hex 32)
ORACLE_VPS_PUBLIC_IP:
ORACLE_VPS_HOST:                # for CI deploy job
ORACLE_SSH_PRIVATE_KEY:         # paste (used only as a GitHub Actions secret value, never written to the repo)
```

## 9. Stripe
```yaml
STRIPE_SECRET_KEY:              # sk_live_... or sk_test_...
STRIPE_WEBHOOK_SECRET:          # whsec_...
STRIPE_PRICE_MONTHLY:           # price_...
STRIPE_PRICE_YEARLY:            # price_...
```

## 10. SMTP (transactional email)
```yaml
SMTP_HOST:
SMTP_PORT: 587
SMTP_USER:
SMTP_PASSWORD:
SMTP_FROM: "Vibe <no-reply@vibe.app>"
```

## 11. Feature flags & policy
```yaml
IOS_WEB_ACCESS: ComingSoon      # flip to "Allow" when ready
BLOCK_ANDROID_WEB: "true"
MODERATION_KEYWORDS:            # comma-separated seed list
CUSTOMER_CARE:                  # "bot_user" or "staff_role"
```

## 12. CI/CD secrets to create in GitHub (repo → Settings → Secrets)
List only — values come from the sections above:
```yaml
github_secrets:
  - NEON_API_KEY
  - NEON_ORG_ID
  - ORACLE_SSH_KEY
  - ORACLE_VPS_HOST
  - ORACLE_VPS_USER
  - CF_PAGES_TOKEN            # web deploy
  - ANDROID_KEYSTORE_*        # release signing (base64 keystore + passwords)
  - WIN_SIGNING_CERT          # Windows code-signing cert (optional)
```
