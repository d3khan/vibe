# Phase 1 GUI + Custom JWT Auth + Spikes + Android + Desktop Redesign

## Goal
Build a working, demoable chat app with:
- Phase 1 GUI: login → chat list → chat view → send text/image/voice
- **Custom JWT auth (email/password only, no Google OAuth)** — keep existing argon2 + JWT that works
- 3 core spikes: wallpaper render, OpenMLS round-trip, client-side video upload
- Android debug APK (API 26+) for real device testing
- Desktop: horizontal split-pane, resizable, native look
- **Light/Dark theme toggle in Settings — royal blue theme (royal blue + white for light, royal blue + black for dark)**

---

## Current State (from repo)
- ✅ Workspace with `vibe-core`, `vibe-platform`, `vibe-desktop`, `vibe-web`, `vibe-android`, `vibe-server`
- ✅ Neon Postgres (project `ancient-rice-45910497`, region `eu-central-1`) — DB URL in `vibe-server/.env`
- ✅ Neon Object Storage bucket `vibe-media` — working via S3-compatible API
- ✅ `vibe-server` running on `http://localhost:8080` with **custom JWT auth (argon2 + JWT) + S3 storage** — works, keep it
- ⚠️ Slint UI: `MainWindow` + placeholder components (`ChatView`, `StoryViewer`, etc.) — warnings about unused components
- ⚠️ No theme system (light/dark) — needs implementation

---

## Decisions Required

| Decision | Recommendation |
|---|---|
| **Auth** | Keep existing custom JWT auth (argon2 + RS256 JWT in `vibe-server/src/auth/mod.rs`). Email/password only. No Google OAuth for MVP. |
| **Theme** | Royal blue primary. Light mode: royal blue + white backgrounds. Dark mode: royal blue + black backgrounds. Toggle in Settings persists to `user_settings.theme`. |
| **Spikes** | Core 3: (1) wallpaper render, (2) OpenMLS round-trip, (3) client video upload. Defer: str0m call, Opus check. |
| **Android** | Unsigned debug APK via `cargo-ndk` + Gradle. Min SDK 26. Slint with Android backend. JNI bridge for FCM token (keep existing Kotlin shim). |
| **Desktop layout** | Horizontal split-pane: persistent sidebar (chats/feed/stories/live/settings) + content area. Resizable window, native titlebar, Slint `Window` with `layout` properties. |
| **Spikes deferred** | str0m call, Opus check — can add in Phase 3. Android APK build added to Phase 1 deliverable. |

---

## Implementation Plan (ordered)

### 1. Server: Keep & Polish Custom JWT Auth
- [ ] **Keep** `vibe-server/src/auth/mod.rs` as-is (argon2 + RS256 JWT, works)
- [ ] Ensure `POST /api/v1/auth/register` and `POST /api/v1/auth/login` return `access_token` + `refresh_token`
- [ ] Keep `GET /api/v1/users/me` protected by `AuthUser` extractor
- [ ] **No Neon Better Auth provisioning needed** — skip entirely

### 2. Theme System (Light/Dark, Royal Blue)
- [ ] **vibe-core**: Add `Theme` struct to `user_settings` table (already has `theme` column)
  - Values: `"light"`, `"dark"`, `"system"` (default)
- [ ] **vibe-server**: `GET/PATCH /api/v1/settings` returns/updates `theme`
- [ ] **vibe-core**: `ThemeProvider` in `vibe-core/src/theme.rs` — loads persisted theme, emits change events
- [ ] **vibe-desktop Slint**: Global theme properties in `app.slint`
  - Light: `--primary: #4169E1` (royal blue), `--bg: #FFFFFF`, `--fg: #000000`, `--surface: #F5F5F5`
  - Dark: `--primary: #4169E1`, `--bg: #000000`, `--fg: #FFFFFF`, `--surface: #1A1A1A`
  - All components reference CSS variables via Slint's `theme` or property bindings
- [ ] **SettingsView**: Toggle `Light` / `Dark` / `System` → calls `PATCH /settings` → updates Slint theme at runtime

### 3. Phase 1 GUI Implementation (vibe-desktop)
- [ ] **Slint redesign**: `MainWindow` → horizontal `HorizontalLayout`:
  - Left: `Sidebar` (fixed width 280px, collapsible) with `NavigationItem` for Chats/Feed/Stories/Live/Settings
  - Right: `ContentArea` — `StackLayout` swapping `ChatListView`, `FeedView`, `StoriesView`, `LiveView`, `SettingsView`
  - Window: `width: 1200px`, `height: 800px`, `resizable: true`, `min-width: 800px`, native titlebar
- [ ] **LoginView**: email/password fields → calls existing `POST /auth/login` → stores JWT in `vibe-platform` secure storage → navigates to `ChatListView`
- [ ] **ChatListView**: `GET /api/v1/chats` with Bearer token → list with avatar, name, last message, unread badge
- [ ] **ChatView**: 
  - Header: chat name/avatar
  - `MessageList` (virtualized, bottom-anchored) — `GET /chats/:id/messages?limit=50`
  - `Composer`: text input + attach (image) + hold-to-record voice → `POST /chats/:id/messages`
  - Real-time: WebSocket `/api/v1/ws` for `message_new`, `typing`, `read_receipt`
- [ ] **Image upload**: pick file → `POST /media/presign` → PUT to Neon Object Storage → send message with `media_url`
- [ ] **Voice note**: `cpal` capture → `rusty_flac` encode → upload → send as `voice` message
- [ ] **SettingsView**: 
  - Theme selector: Light / Dark / System (radio buttons) → `PATCH /settings` → live theme switch
  - Other settings placeholders (notifications, wallpaper, etc.)

### 4. Core 3 Spikes
#### Spike 1: Wallpaper Render (Windows)
- [ ] `vibe-core/src/media/wallpaper.rs`: `rust_h264` decode → `wgpu` texture → Slint `Image` via custom `VideoTexture` element
- [ ] Background `WallpaperLayer` under UI, pauses when hidden (`AppLifecycle`), battery listener

#### Spike 2: OpenMLS Round-trip
- [ ] Enable `vibe-core` feature `mls` → add `openmls` + `openmls_rust_crypto` deps
- [ ] `vibe-core/src/mls/mod.rs`: implement `MlsSession::create_group()`, `encrypt()`, `decrypt()`
- [ ] Test: 2 clients create 1:1 group, encrypt "hello", decrypt, verify epoch

#### Spike 3: Client-side Video Upload
- [ ] `vibe-core/src/media/upload.rs`: pick MP4 → `containr` demux → `rust_h264`/`rust_h265`/`rav1d` decode → downscale 720p30 → watermark shader → `rusty_h264` encode → `POST /media/presign` → PUT to Neon Object Storage
- [ ] Verify: server `POST /media/verify` probes first 1MB, confirms codec/res/fps/watermark

### 5. Android Debug APK (API 26+)
- [ ] `crates/vibe-android`: Slint with `android` backend, `ndk_context`, `jni`
- [ ] `android/app/src/main/kotlin/com/vibe/app/MainActivity.kt`:
  - Load `libvibe_android.so` via `System.loadLibrary`
  - Request permissions: `INTERNET`, `CAMERA`, `RECORD_AUDIO`, `POST_NOTIFICATIONS`
  - FCM token → JNI callback to Rust → register with server
- [ ] `build.gradle.kts`: `minSdk=26`, `ndk { abiFilters = ["arm64-v8a", "armeabi-v7a"] }`, signing config from env
- [ ] Build: `cargo ndk -t arm64-v8a -t armeabi-v7a build --release -p vibe-android` → `.so` → Gradle → `app-debug.apk`

### 6. Desktop Redesign (Horizontal Split-Pane, Royal Blue Theme)
- [ ] `crates/vibe-desktop/ui/app.slint`:
  - `MainWindow` → `HorizontalLayout { Sidebar { ... } ContentArea { ... } }`
  - `Sidebar`: fixed `width: 280px`, `VerticalLayout` of `NavItem` (icon + label), highlight active
  - `ContentArea`: `StackLayout` with `current_view` index binding
  - `Window`: `width: 1200px`, `height: 800px`, `resizable: true`, `minimum-size: 800x600`
  - **Theme bindings**: all colors via Slint properties bound to `--primary`, `--bg`, `--fg`, `--surface` CSS variables that switch on theme change
- [ ] Remove unused component warnings: instantiate all views in `ContentArea`
- [ ] Add `Resizable` handle between sidebar/content if desired

---

## File Changes Summary

| File | Change |
|---|---|
| `vibe-server/src/auth/mod.rs` | **Keep** — argon2 + RS256 JWT (no changes) |
| `vibe-server/src/api/auth.rs` | Keep existing register/login/refresh/logout |
| `vibe-server/src/api/settings.rs` | Add `theme` to `PATCH /settings` |
| `vibe-core/src/theme.rs` | **New**: ThemeProvider (loads/persists theme, emits changes) |
| `vibe-core/src/media/wallpaper.rs` | **New**: wallpaper player |
| `vibe-core/src/media/upload.rs` | **New**: client video normalize+upload |
| `vibe-core/src/mls/mod.rs` | Implement with `openmls` feature |
| `crates/vibe-desktop/ui/app.slint` | **Redesign**: horizontal split-pane + royal blue theme (CSS variables for light/dark) |
| `crates/vibe-desktop/src/main.rs` | Wire theme provider, views, WebSocket, login flow |
| `crates/vibe-android/` | JNI + Kotlin shim + Gradle (minSdk=26) |
| `vibe-server/.env` | Keep existing (Neon Postgres + Object Storage) |

---

## Validation Checklist

| Test | Pass Criteria |
|---|---|
| Custom JWT auth | `POST /auth/register` + `POST /auth/login` → access/refresh tokens; `GET /users/me` works |
| Theme toggle | Settings → Light/Dark/System → instant UI color change (royal blue + white/black) |
| Chat flow | alice ↔ bob: create DM, send text, image, voice → real-time via WS |
| Wallpaper | Windows: MP4 plays behind UI, pauses when minimized |
| OpenMLS | 1:1 encrypted message decrypts on other client |
| Video upload | Pick MP4 → normalized → presigned PUT → plays in Feed |
| Android APK | `adb install app-debug.apk` → opens Slint window, FCM token logs |
| Desktop layout | Window resizable, horizontal sidebar + content, tabs switch content |

---

## Out of Scope (Deferred)
- str0m WebRTC call (Phase 3)
- Opus codec validation (Phase 3)
- Push notifications (FCM/APNs) — server has queue, client stub
- App lock / emergency contacts / recovery (Phase 1 server done, GUI later)
- Tantivy search indexer (Phase 1 server stub)
- Stripe / Premium / AI chatbot (Phase 4)
- iOS web / installers / load test / accessibility (Phase 5)

---

## Open Questions for Implementation Agent

1. **Session storage on desktop**: Where to store refresh/access tokens securely? `vibe-platform` `keys_dir()` → platform keychain (Windows DPAPI, Android Keystore, Linux secret-service).

2. **Theme persistence**: Slint doesn't have built-in theme persistence. Store `theme` in `user_settings` via `PATCH /settings` on toggle, read on startup via `GET /settings`, apply to Slint properties at runtime.

3. **Wallpaper codec licensing**: `rav1d` (AV1) is AGPL via `rav1d-safe`; use `memorysafety/rav1d` (BSD-2) or skip AV1 for wallpaper (H.264/HEVC only).

4. **Slint theme system**: Slint doesn't have native CSS variables like web. Use Slint's `property` system with global `Theme` struct, bind component colors to `Theme` properties, update all bindings on theme change via callback.

---

## Acceptance Criteria for Plan Exit
- [ ] Plan file written to `.kilo/plans/...`
- [ ] All decisions resolved or explicitly deferred
- [ ] Implementation agent can execute tasks in order without ambiguity

---

*Plan ready for implementation. Call `plan_exit` when ready to hand off.*

---

**Note**: Neon Better Auth removed per user request. Using existing custom JWT auth (argon2 + RS256) which is already working. Google OAuth deferred. Theme system (royal blue, light/dark) added as core Phase 1 GUI requirement.