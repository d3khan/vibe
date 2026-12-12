//! tantivy indexer (plan Section 8): indexes messages (plaintext, post-decrypt), posts, users.
//! Incremental commits every 5s or on batch. Query path is live via SQL ILIKE in api::search.

use crate::db::AppState;

/// Background indexer worker.
/// build tantivy schema (BM25 + phrase + fuzzy), run `IndexWriter` commit loop,
/// serve GET /api/v1/search from the index instead of ILIKE.
pub async fn run_indexer(_state: AppState) {
    tracing::warn!("tantivy indexer not enabled — search uses SQL ILIKE fallback ()");
    std::future::pending::<()>().await;
}
