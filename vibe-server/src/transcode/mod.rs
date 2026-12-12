//! Server-side transcode fallback queue (plan Section 9): for formats the client can't
//! normalize, the VPS worker re-encodes with rusty_h264 / rav1e / rusty_flac and PUTs to R2.

use crate::db::AppState;
use object_store::path::Path as ObjPath;
use object_store::ObjectStore;
use std::time::Duration;

pub async fn run_transcode_worker(state: AppState) {
    let mut ticker = tokio::time::interval(Duration::from_secs(30));
    loop {
        ticker.tick().await;
        // Rows with empty normalized_url are pending server-side normalization.
        let pending: Vec<(uuid::Uuid, Option<String>)> = match sqlx::query_as(
            "SELECT id, source_url FROM wallpapers WHERE normalized_url = '' LIMIT 10",
        )
        .fetch_all(&state.pool)
        .await
        {
            Ok(r) => r,
            Err(_) => continue,
        };
        for (id, source_url) in pending {
            let Some(key) = source_url else { continue };
            let Ok(bytes) = state.r2.get(&ObjPath::from(key)).await else {
                continue;
            };
            let Ok(bytes) = bytes.bytes().await else {
                continue;
            };
            match vibe_core::media::normalize_for_upload(&bytes) {
                Ok(normalized) => {
                    let out_key = format!("wallpapers/{}_normalized.mp4", id);
                    if state
                        .r2
                        .put(&ObjPath::from(out_key.clone()), normalized.into())
                        .await
                        .is_ok()
                    {
                        let _ = sqlx::query("UPDATE wallpapers SET normalized_url = $2, codec = 'h264' WHERE id = $1")
                            .bind(id)
                            .bind(&out_key)
                            .execute(&state.pool)
                            .await;
                        crate::ws::Hub::send_to_user(
                            &state.hub,
                            id.into(),
                            "wallpaper_ready",
                            serde_json::json!({ "id": id }),
                        );
                    }
                }
                Err(e) => {
                    // enable codec features on the server build so this actually transcodes
                    tracing::warn!(id = %id, error = %e, "server-side normalize unavailable ");
                }
            }
        }
    }
}
