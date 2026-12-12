//! Feed (plan Section 5): chronological + following implemented; FYP via crate::feed (Phase 2).

use crate::auth::AuthUser;
use crate::db::AppState;
use crate::utils::{AppError, Page};
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

#[derive(Serialize, sqlx::FromRow)]
pub struct PostRow {
    pub id: uuid::Uuid,
    pub author_id: uuid::Uuid,
    pub caption: Option<String>,
    pub media_url: String,
    pub media_thumb_url: Option<String>,
    pub media_meta: Option<serde_json::Value>,
    pub visibility: String,
    pub location: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
pub struct FeedQuery {
    algo: Option<String>, // chrono | following | fyp
    cursor: Option<String>,
    limit: Option<i64>,
}

async fn feed(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<FeedQuery>,
) -> Result<Json<Page<PostRow>>, AppError> {
    let algo = q.algo.unwrap_or_else(|| "chrono".into());
    let limit = q.limit.unwrap_or(20).clamp(1, 50);
    let rows =
        match algo.as_str() {
            "following" => {
                sqlx::query_as::<_, PostRow>(
                    "SELECT p.* FROM posts p JOIN follows f ON f.following_id = p.author_id
             WHERE f.follower_id = $1 AND p.visibility IN ('public','followers')
             ORDER BY p.created_at DESC LIMIT $2",
                )
                .bind(user.user_id)
                .bind(limit)
                .fetch_all(&state.pool)
                .await?
            }
            "fyp" => crate::feed::fyp(&state, user.user_id, limit).await?,
            _ => sqlx::query_as::<_, PostRow>(
                "SELECT * FROM posts WHERE visibility = 'public' ORDER BY created_at DESC LIMIT $1",
            )
            .bind(limit)
            .fetch_all(&state.pool)
            .await?,
        };
    let next_cursor = rows.last().map(|r| r.id.to_string());
    Ok(Json(Page {
        items: rows,
        next_cursor,
    }))
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(feed))
}
