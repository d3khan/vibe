//! Search (plan Section 5/8). SQL ILIKE fallback is live now; tantivy BM25 indexer is phase work (see TODO.md).

use crate::auth::AuthUser;
use crate::db::AppState;
use crate::utils::AppError;
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    q: String,
    #[serde(rename = "type")]
    kind: Option<String>, // messages | posts | users
    limit: Option<i64>,
}

async fn search(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<SearchQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let limit = q.limit.unwrap_or(20).clamp(1, 50);
    let kind = q.kind.unwrap_or_else(|| "posts".into());
    // replace with tantivy BM25 + fuzzy (plan Section 8: index messages/posts/users, commit every 5s)
    match kind.as_str() {
        "users" => {
            let rows = sqlx::query_scalar::<_, String>(
                "SELECT username FROM users WHERE username ILIKE '%' || $1 || '%' LIMIT $2",
            )
            .bind(&q.q)
            .bind(limit)
            .fetch_all(&state.pool)
            .await?;
            Ok(Json(serde_json::json!({ "users": rows })))
        }
        _ => {
            let rows = sqlx::query_scalar::<_, uuid::Uuid>(
                "SELECT id FROM posts WHERE visibility = 'public' AND caption ILIKE '%' || $1 || '%' LIMIT $2",
            )
            .bind(&q.q)
            .bind(limit)
            .fetch_all(&state.pool)
            .await?;
            Ok(Json(serde_json::json!({ "posts": rows })))
        }
    }
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(search))
}
