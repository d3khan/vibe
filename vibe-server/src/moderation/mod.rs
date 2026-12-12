//! Moderation (plan Section 8): reports, blocks enforcement, keyword auto-mod.

use crate::db::AppState;

/// Returns true if the content should be auto-flagged.
/// seed MODERATION_KEYWORDS in .env; extend with image/video hashing (PhotoDNA-style) later.
pub fn contains_blocked_keyword(state: &AppState, text: &str) -> bool {
    let lower = text.to_lowercase();
    state
        .config
        .moderation_keywords
        .iter()
        .any(|k| lower.contains(k.as_str()))
}

pub async fn is_blocked_between(state: &AppState, a: uuid::Uuid, b: uuid::Uuid) -> bool {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM blocks WHERE (blocker_id = $1 AND blocked_id = $2) OR (blocker_id = $2 AND blocked_id = $1))",
    )
    .bind(a)
    .bind(b)
    .fetch_one(&state.pool)
    .await
    .unwrap_or(false)
}
