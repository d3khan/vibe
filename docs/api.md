# Vibe API

Machine-readable spec: `../OpenAPI.yaml` (generated from plan Section 5).

Base: `https://api.vibe.app/api/v1` (API_BASE_URL). Auth: `Authorization: Bearer <access JWT>`.

- Auth: register / login / refresh / logout / forgot-password / reset-password / verify-email / verify-phone / 2fa{enable,verify,disable}
- Users: me (GET/PATCH), /{id}, search?q=, block, report
- Chats (MLS groups): CRUD + members + messages (GET before/limit, POST) + react/read/forward
- Feed: GET /feed?algo=chrono|following|fyp&cursor= ; Posts: CRUD, like, comments, share
- Stories: POST, tray, /{id}, DELETE (24h expiry)
- Wallpapers: defaults, mine, upload (202), /{id}/status, /{id}/apply
- Premium: plans, checkout, gift, redeem, status
- Settings: GET/PATCH, app-lock, emergency-contacts, recovery/{initiate,verify}
- Calls: GET /calls/turn-credentials; signaling over WS. Live: start/end/{id}; watch over WS.
- Media: POST /media/presign {key, op} -> presigned R2 URL (15 min TTL)
- Search: GET /search?q=&type=messages|posts|users
- Webhooks: /webhooks/stripe (signature verified), /webhooks/fcm
- WS: GET /api/v1/ws?token=<access JWT> — envelope `{type, seq, payload}`; see OpenAPI.yaml for the event list.
