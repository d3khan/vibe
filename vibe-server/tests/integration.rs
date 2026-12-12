//! Integration tests run against a Neon branch per PR (plan Sections 10/14, CI job `integration-pr`).
//! each test spins with DATABASE_URL pointed at the PR branch; `sqlx migrate run` first.

#[tokio::test]
#[ignore = "needs DATABASE_URL on a Neon branch (CI provides it)"]
async fn register_login_roundtrip() {}

#[tokio::test]
#[ignore = "needs DATABASE_URL on a Neon branch (CI provides it)"]
async fn chat_message_roundtrip() {}

#[tokio::test]
#[ignore = "needs 1k concurrent WS (plan Phase 5 load test)"]
async fn load_1k_ws() {}
