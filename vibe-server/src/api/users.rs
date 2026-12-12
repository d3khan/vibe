//! Users / profile / block / report (plan Section 5).

use crate::auth::AuthUser;
use crate::db::AppState;
use crate::utils::AppError;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub status_text: Option<String>,
    pub last_seen: Option<chrono::DateTime<chrono::Utc>>,
    pub is_premium: bool,
}

async fn me(State(state): State<AppState>, user: AuthUser) -> Result<Json<UserRow>, AppError> {
    let row = sqlx::query_as::<_, UserRow>(
        "SELECT id, username, display_name, avatar_url, status_text, last_seen, is_premium FROM users WHERE id = $1",
    )
    .bind(user.user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("user".into()))?;
    Ok(Json(row))
}

#[derive(Debug, Deserialize)]
pub struct PatchMe {
    display_name: Option<String>,
    status_text: Option<String>,
    avatar_url: Option<String>,
}

async fn patch_me(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<PatchMe>,
) -> Result<Json<UserRow>, AppError> {
    sqlx::query(
        "UPDATE users SET display_name = COALESCE($2, display_name), status_text = COALESCE($3, status_text),
         avatar_url = COALESCE($4, avatar_url), updated_at = now() WHERE id = $1",
    )
    .bind(user.user_id)
    .bind(body.display_name)
    .bind(body.status_text)
    .bind(body.avatar_url)
    .execute(&state.pool)
    .await?;
    me(State(state), user).await
}

async fn get_user(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<UserRow>, AppError> {
    sqlx::query_as::<_, UserRow>(
        "SELECT id, username, display_name, avatar_url, status_text, last_seen, is_premium FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .map(Json)
    .ok_or_else(|| AppError::NotFound("user".into()))
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    q: String,
    limit: Option<i64>,
}

async fn search(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Vec<UserRow>>, AppError> {
    let limit = q.limit.unwrap_or(20).clamp(1, 50);
    let rows = sqlx::query_as::<_, UserRow>(
        "SELECT id, username, display_name, avatar_url, status_text, last_seen, is_premium FROM users
         WHERE username ILIKE '%' || $1 || '%' OR display_name ILIKE '%' || $1 || '%'
         ORDER BY username LIMIT $2",
    )
    .bind(&q.q)
    .bind(limit)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

async fn block(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    sqlx::query(
        "INSERT INTO blocks (blocker_id, blocked_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(user.user_id)
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

async fn unblock(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    sqlx::query("DELETE FROM blocks WHERE blocker_id = $1 AND blocked_id = $2")
        .bind(user.user_id)
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
pub struct ReportBody {
    reason: String,
    details: Option<String>,
}

async fn report(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<ReportBody>,
) -> Result<(axum::http::StatusCode, Json<serde_json::Value>), AppError> {
    let report_id: Uuid = sqlx::query_scalar(
        "INSERT INTO reports (reporter_id, target_type, target_id, reason, details) VALUES ($1, 'user', $2, $3, $4) RETURNING id",
    )
    .bind(user.user_id)
    .bind(id)
    .bind(&body.reason)
    .bind(&body.details)
    .fetch_one(&state.pool)
    .await?;
    Ok((
        axum::http::StatusCode::CREATED,
        Json(serde_json::json!({ "id": report_id })),
    ))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me", get(me).patch(patch_me))
        .route("/{id}", get(get_user))
        .route("/search", get(search))
        .route("/{id}/block", post(block).delete(unblock))
        .route("/{id}/report", post(report))
}
