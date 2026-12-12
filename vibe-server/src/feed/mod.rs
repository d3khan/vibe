//! FYP ranking (plan Section 8). Hand-rolled score now; linfa/xgboost-rs model,
//! nightly precompute into user_feed_cache, merge with real-time inserts.

use crate::api::feed::PostRow;
use crate::db::AppState;
use crate::utils::AppError;

pub async fn fyp(
    state: &AppState,
    user_id: uuid::Uuid,
    limit: i64,
) -> Result<Vec<PostRow>, AppError> {
    // score = recency decay + author affinity (likes on author's posts) + engagement on post
    let rows = sqlx::query_as::<_, PostRow>(
        "SELECT p.* FROM posts p
         LEFT JOIN post_likes pl ON pl.post_id = p.id
         LEFT JOIN follows f ON f.following_id = p.author_id AND f.follower_id = $1
         WHERE p.visibility = 'public'
         GROUP BY p.id
         ORDER BY
           (CASE WHEN f.follower_id IS NOT NULL THEN 2.0 ELSE 0.0 END)
           + (COUNT(pl.post_id)::float8 * 0.1)
           + (EXTRACT(EPOCH FROM (now() - p.created_at)) / 3600.0) * -0.01
           DESC
         LIMIT $2",
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}
