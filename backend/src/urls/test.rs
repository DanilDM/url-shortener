use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{
    Extension, Router,
    body::Body,
    http::{Method, Request, StatusCode},
    routing::{get, post, delete},
};
use chrono::{DateTime, Duration, Utc};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use super::{
    handler::{all, delete, new, stats},
    state::CachedLink,
};
use crate::{auth::dto::UserResponse, state::App};

const SECRET: &str = "urls-test-secret";

type Cache = Arc<Mutex<HashMap<String, CachedLink>>>;

// Harness

fn app_state(db: PgPool) -> (App, Cache) {
    let cache: Cache = Arc::new(Mutex::new(HashMap::new()));
    let st = App {
        db,
        jwt_secret: SECRET.into(),
        links_cache: cache.clone(),
    };
    (st, cache)
}

fn router(st: App, user: UserResponse) -> Router {
    Router::new()
        .route("/urls/new", post(new::it))
        .route("/urls/all", get(all::it))
        .route("/urls/delete/{id}", delete(delete::it))
        .route("/urls/stats/{id}", get(stats::it))
        .with_state(st)
        .layer(Extension(user))
}

struct Ctx {
    db: PgPool,
    cache: Cache,
    state: App,
    alice: UserResponse,
    bob: UserResponse,
}

impl Ctx {
    async fn new(db: PgPool) -> Self {
        let alice = insert_user(&db, "alice").await;
        let bob = insert_user(&db, "bob").await;
        let (state, cache) = app_state(db.clone());
        Self { db, cache, state, alice, bob }
    }
    fn as_alice(&self) -> Router {
        router(self.state.clone(), self.alice.clone())
    }
    fn as_bob(&self) -> Router {
        router(self.state.clone(), self.bob.clone())
    }
    fn cache_len(&self) -> usize {
        self.cache.lock().unwrap().len()
    }
    fn cache_put(&self, code: &str, id: Uuid, unrecorded: i64, last_used: DateTime<Utc>) {
        self.cache
            .lock()
            .unwrap()
            .insert(code.to_string(), cached(id, unrecorded, last_used));
    }
}

fn cached(id: Uuid, unrecorded: i64, last_used: DateTime<Utc>) -> CachedLink {
    CachedLink {
        id,
        unrecorded_clicks: unrecorded.try_into().unwrap(),
        last_used,
        expires_at: None,
        target: "https://example.com/cached".to_string(),
    }
}

async fn send_raw(
    app: Router,
    method: Method,
    uri: &str,
    content_type: Option<&str>,
    body: &str,
) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(ct) = content_type {
        req = req.header("content-type", ct);
    }
    let res = app
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn send(app: Router, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    match body {
        Some(v) => send_raw(app, method, uri, Some("application/json"), &v.to_string()).await,
        None => send_raw(app, method, uri, None, "").await,
    }
}

async fn create(app: Router, body: Value) -> (StatusCode, Value) {
    send(app, Method::POST, "/urls/new", Some(body)).await
}

async fn list(app: Router, query: &str) -> (StatusCode, Value) {
    send(app, Method::GET, &format!("/urls/all?{query}"), None).await
}

async fn delete_link(app: Router, id: impl std::fmt::Display) -> (StatusCode, Value) {
    send(app, Method::DELETE, &format!("/urls/delete/{id}"), None).await
}

async fn click_stats(app: Router, id: impl std::fmt::Display) -> (StatusCode, Value) {
    send(app, Method::GET, &format!("/urls/stats/{id}"), None).await
}

// Seeding / inspection helpers

async fn insert_user(db: &PgPool, username: &str) -> UserResponse {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, username, password_hash) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(username)
        .bind("not-a-real-hash")
        .execute(db)
        .await
        .unwrap();
    UserResponse { id, username: username.to_string() }
}

/// A code of exactly `CODE_LEN` characters, unique per `n`.
fn code(n: u32) -> String {
    format!("{n:x<width$}", width = crate::CODE_LEN as usize)
}

struct SeedLink {
    user_id: Uuid,
    code: String,
    url: String,
    created_at: DateTime<Utc>,
    expires_at: Option<DateTime<Utc>>,
    click_count: i64,
    last_clicked_at: Option<DateTime<Utc>>,
}

impl SeedLink {
    fn new(user_id: Uuid, n: u32) -> Self {
        Self {
            user_id,
            code: code(n),
            url: format!("https://example.com/{n}"),
            created_at: Utc::now() - Duration::days(30),
            expires_at: None,
            click_count: 0,
            last_clicked_at: None,
        }
    }

    async fn insert(self, db: &PgPool) -> Uuid {
        sqlx::query_scalar::<_, Uuid>(
            r#"
            INSERT INTO short_links
                (user_id, code, original_url, created_at, expires_at, click_count, last_clicked_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id
            "#,
        )
        .bind(self.user_id)
        .bind(self.code)
        .bind(self.url)
        .bind(self.created_at)
        .bind(self.expires_at)
        .bind(self.click_count)
        .bind(self.last_clicked_at)
        .fetch_one(db)
        .await
        .unwrap()
    }
}

async fn link_count(db: &PgPool, user_id: Uuid) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM short_links WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(db)
        .await
        .unwrap()
}

async fn link_exists(db: &PgPool, id: Uuid) -> bool {
    sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM short_links WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap()
        == 1
}

async fn exec(db: &PgPool, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(db)
        .await
        .unwrap();
}

async fn break_links_table(db: &PgPool) {
    exec(db, "DROP TABLE short_links CASCADE").await;
}

async fn install_insert_hook(db: &PgPool, plpgsql_body: &str) {
    exec(db, "CREATE SEQUENCE test_attempts").await;
    exec(
        db,
        &format!(
            "CREATE FUNCTION test_insert_hook() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN {plpgsql_body} RETURN NEW; END $$"
        ),
    )
    .await;
    exec(
        db,
        "CREATE TRIGGER test_insert_hook BEFORE INSERT ON short_links
         FOR EACH ROW EXECUTE FUNCTION test_insert_hook()",
    )
    .await;
}

const CODE_COLLISION: &str = "RAISE EXCEPTION 'forced collision'
    USING ERRCODE = '23505', CONSTRAINT = 'short_links_code_unique_idx';";

fn ts(v: &Value) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(v.as_str().expect("timestamp should be a string"))
        .unwrap()
        .with_timezone(&Utc)
}

fn data(body: &Value) -> &Vec<Value> {
    body["data"].as_array().expect("`data` should be an array")
}

fn ids(body: &Value) -> Vec<String> {
    data(body).iter().map(|l| l["id"].as_str().unwrap().to_string()).collect()
}

fn find<'a>(body: &'a Value, id: Uuid) -> &'a Value {
    data(body)
        .iter()
        .find(|l| l["id"] == id.to_string())
        .unwrap_or_else(|| panic!("link {id} not in response"))
}

#[sqlx::test]
async fn new_creates_link_and_returns_201(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let before = Utc::now();

    let (status, body) = create(ctx.as_alice(), json!({ "url": "https://example.com/a/b?x=1" })).await;

    assert_eq!(status, StatusCode::CREATED);
    assert!(Uuid::parse_str(body["id"].as_str().unwrap()).is_ok());
    assert_eq!(body["original_url"], "https://example.com/a/b?x=1");
    assert_eq!(body["click_count"], 0);
    assert!(body["expires_at"].is_null());
    assert!(body["last_clicked_at"].is_null());
    assert!(!body["code"].as_str().unwrap().is_empty());
    let created = ts(&body["created_at"]);
    assert!(created > before - Duration::minutes(1) && created < Utc::now() + Duration::minutes(1));
}

#[sqlx::test]
async fn new_code_has_configured_length(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let (_, body) = create(ctx.as_alice(), json!({ "url": "https://example.com" })).await;
    assert_eq!(body["code"].as_str().unwrap().len(), crate::CODE_LEN as usize);
}

#[sqlx::test]
async fn new_normalises_bare_host_url(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let (status, body) = create(ctx.as_alice(), json!({ "url": "https://example.com" })).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["original_url"], "https://example.com/");
}

#[sqlx::test]
async fn new_persists_row_owned_by_caller(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let (_, body) = create(ctx.as_alice(), json!({ "url": "https://example.com/own" })).await;
    let id: Uuid = body["id"].as_str().unwrap().parse().unwrap();

    let (owner, url, code, clicks): (Uuid, String, String, i64) = sqlx::query_as(
        "SELECT user_id, original_url, code, click_count FROM short_links WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&ctx.db)
    .await
    .unwrap();

    assert_eq!(owner, ctx.alice.id);
    assert_eq!(url, "https://example.com/own");
    assert_eq!(code, body["code"]);
    assert_eq!(clicks, 0);
    assert_eq!(link_count(&ctx.db, ctx.bob.id).await, 0);
}

#[sqlx::test]
async fn new_accepts_omitted_and_null_expiry(db: PgPool) {
    let ctx = Ctx::new(db).await;

    let (s1, b1) = create(ctx.as_alice(), json!({ "url": "https://example.com/1" })).await;
    let (s2, b2) = create(
        ctx.as_alice(),
        json!({ "url": "https://example.com/2", "expires_at": null }),
    )
    .await;

    assert_eq!((s1, s2), (StatusCode::CREATED, StatusCode::CREATED));
    assert!(b1["expires_at"].is_null());
    assert!(b2["expires_at"].is_null());
}

#[sqlx::test]
async fn new_stores_future_expiry(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let exp = Utc::now() + Duration::hours(1);

    let (status, body) = create(
        ctx.as_alice(),
        json!({ "url": "https://example.com/exp", "expires_at": exp.to_rfc3339() }),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);
    let diff = (ts(&body["expires_at"]) - exp).num_milliseconds().abs();
    assert!(diff < 1, "expiry drifted by {diff}ms");

    let stored: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT expires_at FROM short_links WHERE id = $1")
            .bind(body["id"].as_str().unwrap().parse::<Uuid>().unwrap())
            .fetch_one(&ctx.db)
            .await
            .unwrap();
    assert!(stored.is_some());
}

#[sqlx::test]
async fn new_rejects_expiry_in_the_past(db: PgPool) {
    let ctx = Ctx::new(db).await;

    for offset in [Duration::seconds(-1), Duration::days(-1), Duration::days(-3650)] {
        let (status, body) = create(
            ctx.as_alice(),
            json!({ "url": "https://example.com/p", "expires_at": (Utc::now() + offset).to_rfc3339() }),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "offset {offset}");
        assert_eq!(body["error"], "expires_at must be in the future");
    }
    assert_eq!(link_count(&ctx.db, ctx.alice.id).await, 0);
}

#[sqlx::test]
async fn new_rejects_unparseable_urls(db: PgPool) {
    let ctx = Ctx::new(db).await;

    for url in ["", "   ", "not a url", "example.com", "http://", "https://"] {
        let (status, body) = create(ctx.as_alice(), json!({ "url": url })).await;
        assert!(status.is_client_error(), "{url:?} gave {status}");
        assert_ne!(status, StatusCode::CREATED);
        assert!(body["error"].is_string(), "{url:?} should return an error body");
    }
    assert_eq!(link_count(&ctx.db, ctx.alice.id).await, 0);
}

#[sqlx::test]
async fn new_rejects_non_http_schemes(db: PgPool) {
    let ctx = Ctx::new(db).await;

    for url in ["javascript:alert(1)", "file:///etc/passwd", "data:text/html,hi"] {
        let (status, body) = create(ctx.as_alice(), json!({ "url": url })).await;
        assert!(status.is_client_error(), "{url:?} gave {status}");
        assert!(body["error"].is_string());
    }
    assert_eq!(link_count(&ctx.db, ctx.alice.id).await, 0);
}

#[sqlx::test]
async fn new_url_validation_runs_before_expiry_check(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let (status, body) = create(
        ctx.as_alice(),
        json!({ "url": "not a url", "expires_at": (Utc::now() - Duration::days(1)).to_rfc3339() }),
    )
    .await;
    assert!(status.is_client_error());
    assert_ne!(body["error"], "expires_at must be in the future");
}

#[sqlx::test]
async fn new_same_user_same_url_twice_gets_distinct_codes(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let body = json!({ "url": "https://example.com/dup" });

    let (s1, b1) = create(ctx.as_alice(), body.clone()).await;
    let (s2, b2) = create(ctx.as_alice(), body.clone()).await;
    let (s3, b3) = create(ctx.as_alice(), body).await;

    assert_eq!((s1, s2, s3), (StatusCode::CREATED, StatusCode::CREATED, StatusCode::CREATED));
    let codes = [&b1["code"], &b2["code"], &b3["code"]];
    assert!(codes[0] != codes[1] && codes[1] != codes[2] && codes[0] != codes[2]);
    assert_ne!(b1["id"], b2["id"]);
    assert_eq!(link_count(&ctx.db, ctx.alice.id).await, 3);
}

#[sqlx::test]
async fn new_different_users_same_url_get_distinct_codes(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let body = json!({ "url": "https://example.com/shared" });

    let (s1, b1) = create(ctx.as_alice(), body.clone()).await;
    let (s2, b2) = create(ctx.as_bob(), body).await;

    assert_eq!((s1, s2), (StatusCode::CREATED, StatusCode::CREATED));
    assert_ne!(b1["code"], b2["code"]);
    assert_eq!(link_count(&ctx.db, ctx.alice.id).await, 1);
    assert_eq!(link_count(&ctx.db, ctx.bob.id).await, 1);
}

#[sqlx::test]
async fn new_retries_through_several_consecutive_collisions(db: PgPool) {
    let ctx = Ctx::new(db).await;
    install_insert_hook(
        &ctx.db,
        &format!("IF nextval('test_attempts') <= 3 THEN {CODE_COLLISION} END IF;"),
    )
    .await;

    let (status, body) = create(ctx.as_alice(), json!({ "url": "https://example.com/retry" })).await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["original_url"], "https://example.com/retry");
    assert_eq!(link_count(&ctx.db, ctx.alice.id).await, 1);
    let attempts: i64 = sqlx::query_scalar("SELECT last_value FROM test_attempts")
        .fetch_one(&ctx.db)
        .await
        .unwrap();
    assert_eq!(attempts, 4, "3 forced collisions + 1 success");
}

#[sqlx::test]
async fn new_gives_up_after_max_attempts(db: PgPool) {
    let ctx = Ctx::new(db).await;
    install_insert_hook(&ctx.db, &format!("PERFORM nextval('test_attempts'); {CODE_COLLISION}")).await;

    let (status, body) = create(ctx.as_alice(), json!({ "url": "https://example.com/never" })).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        body["error"].as_str().unwrap().contains("max salting attempts exceeded"),
        "unexpected error: {body}"
    );
    assert_eq!(link_count(&ctx.db, ctx.alice.id).await, 0);
    let attempts: i64 = sqlx::query_scalar("SELECT last_value FROM test_attempts")
        .fetch_one(&ctx.db)
        .await
        .unwrap();
    assert_eq!(attempts, 20, "must stop at MAX_ATTEMPTS (20)");
}

#[sqlx::test]
async fn new_unique_violation_on_other_constraint_is_not_retried(db: PgPool) {
    let ctx = Ctx::new(db).await;
    install_insert_hook(
        &ctx.db,
        "PERFORM nextval('test_attempts');
         RAISE EXCEPTION 'other' USING ERRCODE = '23505', CONSTRAINT = 'some_other_constraint';",
    )
    .await;

    let (status, body) = create(ctx.as_alice(), json!({ "url": "https://example.com/other" })).await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["error"], "Database failure");
    let attempts: i64 = sqlx::query_scalar("SELECT last_value FROM test_attempts")
        .fetch_one(&ctx.db)
        .await
        .unwrap();
    assert_eq!(attempts, 1, "should fail on the first attempt without retrying");
}

#[sqlx::test]
async fn new_non_unique_database_error_returns_500(db: PgPool) {
    let ctx = Ctx::new(db).await;
    install_insert_hook(&ctx.db, "RAISE EXCEPTION 'boom';").await;

    let (status, body) = create(ctx.as_alice(), json!({ "url": "https://example.com/boom" })).await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["error"], "Database failure");
}

#[sqlx::test]
async fn new_missing_table_returns_500(db: PgPool) {
    let ctx = Ctx::new(db).await;
    break_links_table(&ctx.db).await;

    let (status, body) = create(ctx.as_alice(), json!({ "url": "https://example.com" })).await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["error"], "Database failure");
}

#[sqlx::test]
async fn new_rejects_malformed_requests(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let uri = "/urls/new";
    let json_ct = Some("application/json");

    let (s, _) = send_raw(ctx.as_alice(), Method::POST, uri, json_ct, "{ not json").await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    for body in [
        "{}",
        r#"{"expires_at": null}"#,
        r#"{"url": 123}"#,
        r#"{"url": null}"#,
        r#"{"url": "https://example.com", "expires_at": "tomorrow-ish"}"#,
        r#"{"url": "https://example.com", "expires_at": 12345}"#,
        "[]",
    ] {
        let (s, _) = send_raw(ctx.as_alice(), Method::POST, uri, json_ct, body).await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "body: {body}");
    }

    let (s, _) = send_raw(ctx.as_alice(), Method::POST, uri, None, r#"{"url":"https://example.com"}"#).await;
    assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let (s, _) = send_raw(ctx.as_alice(), Method::POST, uri, Some("text/plain"), r#"{"url":"https://example.com"}"#).await;
    assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE);

    assert_eq!(link_count(&ctx.db, ctx.alice.id).await, 0);
}

#[sqlx::test]
async fn all_empty_for_user_without_links(db: PgPool) {
    let ctx = Ctx::new(db).await;

    let (status, body) = list(ctx.as_alice(), "order=Ascending").await;

    assert_eq!(status, StatusCode::OK);
    assert!(data(&body).is_empty());
    assert_eq!(body["total"], 0);
}

#[sqlx::test]
async fn all_returns_full_link_shape(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let created = Utc::now() - Duration::days(2);
    let expires = Utc::now() + Duration::days(2);
    let clicked = Utc::now() - Duration::hours(1);
    let id = SeedLink {
        created_at: created,
        expires_at: Some(expires),
        click_count: 42,
        last_clicked_at: Some(clicked),
        ..SeedLink::new(ctx.alice.id, 1)
    }
    .insert(&ctx.db)
    .await;

    let (status, body) = list(ctx.as_alice(), "order=Ascending").await;

    assert_eq!(status, StatusCode::OK);
    let link = find(&body, id);
    assert_eq!(link["code"], code(1));
    assert_eq!(link["original_url"], "https://example.com/1");
    assert_eq!(link["click_count"], 42);
    assert!((ts(&link["created_at"]) - created).num_milliseconds().abs() < 1);
    assert!((ts(&link["expires_at"]) - expires).num_milliseconds().abs() < 1);
    assert!((ts(&link["last_clicked_at"]) - clicked).num_milliseconds().abs() < 1);
}

#[sqlx::test]
async fn all_only_returns_callers_links(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let a1 = SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;
    let a2 = SeedLink::new(ctx.alice.id, 2).insert(&ctx.db).await;
    let b1 = SeedLink::new(ctx.bob.id, 3).insert(&ctx.db).await;

    let (_, alice) = list(ctx.as_alice(), "order=Ascending").await;
    let (_, bob) = list(ctx.as_bob(), "order=Ascending").await;

    assert_eq!(alice["total"], 2);
    let alice_ids = ids(&alice);
    assert!(alice_ids.contains(&a1.to_string()) && alice_ids.contains(&a2.to_string()));
    assert!(!alice_ids.contains(&b1.to_string()));
    assert_eq!(bob["total"], 1);
    assert_eq!(ids(&bob), vec![b1.to_string()]);
}

#[sqlx::test]
async fn all_orders_by_created_at(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let t0 = Utc::now() - Duration::days(10);
    // Inserted out of order on purpose.
    let mid = SeedLink { created_at: t0 + Duration::hours(1), ..SeedLink::new(ctx.alice.id, 1) }.insert(&ctx.db).await;
    let newest = SeedLink { created_at: t0 + Duration::hours(2), ..SeedLink::new(ctx.alice.id, 2) }.insert(&ctx.db).await;
    let oldest = SeedLink { created_at: t0, ..SeedLink::new(ctx.alice.id, 3) }.insert(&ctx.db).await;

    let (_, asc) = list(ctx.as_alice(), "order=Ascending").await;
    let (_, desc) = list(ctx.as_alice(), "order=Descending").await;

    let to_s = |v: &[Uuid]| v.iter().map(|u| u.to_string()).collect::<Vec<_>>();
    assert_eq!(ids(&asc), to_s(&[oldest, mid, newest]));
    assert_eq!(ids(&desc), to_s(&[newest, mid, oldest]));
}

#[sqlx::test]
async fn all_breaks_created_at_ties_by_id_ascending(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let same = Utc::now() - Duration::days(1);
    let mut expected = Vec::new();
    for n in 1..=5 {
        expected.push(
            SeedLink { created_at: same, ..SeedLink::new(ctx.alice.id, n) }
                .insert(&ctx.db)
                .await,
        );
    }
    expected.sort();
    let expected: Vec<String> = expected.iter().map(|u| u.to_string()).collect();

    let (_, asc) = list(ctx.as_alice(), "order=Ascending").await;
    let (_, desc) = list(ctx.as_alice(), "order=Descending").await;

    assert_eq!(ids(&asc), expected);
    assert_eq!(ids(&desc), expected, "id tiebreak is ASC for both directions");
}

#[sqlx::test]
async fn all_defaults_to_first_page_when_page_params_omitted(db: PgPool) {
    let ctx = Ctx::new(db).await;
    for n in 1..=3 {
        SeedLink::new(ctx.alice.id, n).insert(&ctx.db).await;
    }

    let (status, body) = list(ctx.as_alice(), "order=Ascending").await;
    let (_, explicit) = list(ctx.as_alice(), "order=Ascending&page=1").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["page"], 1);
    assert!(body["per_page"].as_u64().unwrap() >= 3);
    assert_eq!(data(&body).len(), 3);
    assert_eq!(body["total"], 3);
    assert_eq!(body["total_pages"], 1);
    assert_eq!(ids(&body), ids(&explicit));
}

#[sqlx::test]
async fn all_paginates_without_gaps_or_overlap(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let t0 = Utc::now() - Duration::days(10);
    let mut all_ids = Vec::new();
    for n in 1..=5u32 {
        all_ids.push(
            SeedLink { created_at: t0 + Duration::minutes(n as i64), ..SeedLink::new(ctx.alice.id, n) }
                .insert(&ctx.db)
                .await
                .to_string(),
        );
    }

    let (_, p1) = list(ctx.as_alice(), "order=Ascending&page=1&per_page=2").await;
    let (_, p2) = list(ctx.as_alice(), "order=Ascending&page=2&per_page=2").await;
    let (_, p3) = list(ctx.as_alice(), "order=Ascending&page=3&per_page=2").await;

    assert_eq!(ids(&p1), all_ids[0..2]);
    assert_eq!(ids(&p2), all_ids[2..4]);
    assert_eq!(ids(&p3), all_ids[4..5]);
    for (n, p) in [(1, &p1), (2, &p2), (3, &p3)] {
        assert_eq!(p["page"], n);
        assert_eq!(p["per_page"], 2);
        assert_eq!(p["total"], 5);
        assert_eq!(p["total_pages"], 3);
    }
}

#[sqlx::test]
async fn all_descending_pagination(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let t0 = Utc::now() - Duration::days(10);
    let mut all_ids = Vec::new();
    for n in 1..=3u32 {
        all_ids.push(
            SeedLink { created_at: t0 + Duration::minutes(n as i64), ..SeedLink::new(ctx.alice.id, n) }
                .insert(&ctx.db)
                .await
                .to_string(),
        );
    }
    all_ids.reverse(); 

    let (_, p1) = list(ctx.as_alice(), "order=Descending&page=1&per_page=2").await;
    let (_, p2) = list(ctx.as_alice(), "order=Descending&page=2&per_page=2").await;

    assert_eq!(ids(&p1), all_ids[0..2]);
    assert_eq!(ids(&p2), all_ids[2..3]);
}

#[sqlx::test]
async fn all_page_past_the_end_is_empty_but_reports_total(db: PgPool) {
    let ctx = Ctx::new(db).await;
    for n in 1..=3 {
        SeedLink::new(ctx.alice.id, n).insert(&ctx.db).await;
    }

    let (status, body) = list(ctx.as_alice(), "order=Ascending&page=99&per_page=2").await;

    assert_eq!(status, StatusCode::OK);
    assert!(data(&body).is_empty());
    assert_eq!(body["total"], 3);
    assert_eq!(body["total_pages"], 2);
}

#[sqlx::test]
async fn all_per_page_one_returns_single_item(db: PgPool) {
    let ctx = Ctx::new(db).await;
    for n in 1..=3 {
        SeedLink::new(ctx.alice.id, n).insert(&ctx.db).await;
    }

    let (_, body) = list(ctx.as_alice(), "order=Ascending&per_page=1").await;

    assert_eq!(data(&body).len(), 1);
    assert_eq!(body["total"], 3);
    assert_eq!(body["total_pages"], 3);
}

#[sqlx::test]
async fn all_degenerate_page_params_do_not_crash(db: PgPool) {
    let ctx = Ctx::new(db).await;
    SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;

    for qs in [
        "order=Ascending&page=0",
        "order=Ascending&per_page=0",
        "order=Ascending&page=0&per_page=0",
        "order=Ascending&per_page=1000000",
        "order=Ascending&page=18446744073709551615",
    ] {
        let (status, _) = list(ctx.as_alice(), qs).await;
        assert!(!status.is_server_error(), "{qs} gave {status}");
    }
}

#[sqlx::test]
async fn all_filters_by_active_state(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let now = Utc::now();
    let no_expiry = SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;
    let future = SeedLink { expires_at: Some(now + Duration::days(1)), ..SeedLink::new(ctx.alice.id, 2) }
        .insert(&ctx.db)
        .await;
    let expired = SeedLink { expires_at: Some(now - Duration::days(1)), ..SeedLink::new(ctx.alice.id, 3) }
        .insert(&ctx.db)
        .await;

    let (_, active) = list(ctx.as_alice(), "order=Ascending&active=true").await;
    let (_, inactive) = list(ctx.as_alice(), "order=Ascending&active=false").await;
    let (_, everything) = list(ctx.as_alice(), "order=Ascending").await;

    let mut active_ids = ids(&active);
    active_ids.sort();
    let mut expected = vec![no_expiry.to_string(), future.to_string()];
    expected.sort();
    assert_eq!(active_ids, expected);
    assert_eq!(active["total"], 2);

    assert_eq!(ids(&inactive), vec![expired.to_string()]);
    assert_eq!(inactive["total"], 1);

    assert_eq!(everything["total"], 3);
    assert_eq!(data(&everything).len(), 3);
}

#[sqlx::test]
async fn all_active_filter_applies_to_total_and_pagination(db: PgPool) {
    let ctx = Ctx::new(db).await;
    for n in 1..=3 {
        SeedLink::new(ctx.alice.id, n).insert(&ctx.db).await;
    }
    for n in 4..=5 {
        SeedLink { expires_at: Some(Utc::now() - Duration::days(1)), ..SeedLink::new(ctx.alice.id, n) }
            .insert(&ctx.db)
            .await;
    }

    let (_, body) = list(ctx.as_alice(), "order=Ascending&active=true&per_page=2").await;

    assert_eq!(body["total"], 3);
    assert_eq!(body["total_pages"], 2);
    assert_eq!(data(&body).len(), 2);
}

#[sqlx::test]
async fn all_active_filter_still_scoped_to_caller(db: PgPool) {
    let ctx = Ctx::new(db).await;
    SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;
    SeedLink::new(ctx.bob.id, 2).insert(&ctx.db).await;
    SeedLink { expires_at: Some(Utc::now() - Duration::days(1)), ..SeedLink::new(ctx.bob.id, 3) }
        .insert(&ctx.db)
        .await;

    let (_, a_active) = list(ctx.as_alice(), "order=Ascending&active=true").await;
    let (_, a_inactive) = list(ctx.as_alice(), "order=Ascending&active=false").await;

    assert_eq!(a_active["total"], 1);
    assert_eq!(a_inactive["total"], 0);
    assert!(data(&a_inactive).is_empty());
}

#[sqlx::test]
async fn all_merges_unrecorded_clicks_from_cache(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink { click_count: 5, ..SeedLink::new(ctx.alice.id, 1) }.insert(&ctx.db).await;
    let last_used = Utc::now() - Duration::seconds(30);
    ctx.cache_put(&code(1), id, 3, last_used);

    let (status, body) = list(ctx.as_alice(), "order=Ascending").await;

    assert_eq!(status, StatusCode::OK);
    let link = find(&body, id);
    assert_eq!(link["click_count"], 8);
    assert_eq!(ts(&link["last_clicked_at"]), last_used);
    // Merging must not write through to the DB or drain the cache.
    let stored: i64 = sqlx::query_scalar("SELECT click_count FROM short_links WHERE id = $1")
        .bind(id)
        .fetch_one(&ctx.db)
        .await
        .unwrap();
    assert_eq!(stored, 5);
    assert_eq!(ctx.cache_len(), 1);
}

#[sqlx::test]
async fn all_cache_overrides_stale_last_clicked_at(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let old = Utc::now() - Duration::days(5);
    let id = SeedLink { click_count: 1, last_clicked_at: Some(old), ..SeedLink::new(ctx.alice.id, 1) }
        .insert(&ctx.db)
        .await;
    let recent = Utc::now();
    ctx.cache_put(&code(1), id, 1, recent);

    let (_, body) = list(ctx.as_alice(), "order=Ascending").await;

    assert_eq!(ts(&find(&body, id)["last_clicked_at"]), recent);
}

#[sqlx::test]
async fn all_ignores_cache_entries_without_unrecorded_clicks(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let old = Utc::now() - Duration::days(5);
    let id = SeedLink { click_count: 5, last_clicked_at: Some(old), ..SeedLink::new(ctx.alice.id, 1) }
        .insert(&ctx.db)
        .await;
    ctx.cache_put(&code(1), id, 0, Utc::now());

    let (_, body) = list(ctx.as_alice(), "order=Ascending").await;

    let link = find(&body, id);
    assert_eq!(link["click_count"], 5);
    assert!((ts(&link["last_clicked_at"]) - old).num_milliseconds().abs() < 1);
}

#[sqlx::test]
async fn all_ignores_cache_entries_for_other_links(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let mine = SeedLink { click_count: 2, ..SeedLink::new(ctx.alice.id, 1) }.insert(&ctx.db).await;
    let theirs = SeedLink { click_count: 100, ..SeedLink::new(ctx.bob.id, 2) }.insert(&ctx.db).await;
    ctx.cache_put(&code(2), theirs, 50, Utc::now());
    ctx.cache_put("orphan", Uuid::new_v4(), 9, Utc::now());

    let (_, alice) = list(ctx.as_alice(), "order=Ascending").await;
    let (_, bob) = list(ctx.as_bob(), "order=Ascending").await;

    let link = find(&alice, mine);
    assert_eq!(link["click_count"], 2);
    assert!(link["last_clicked_at"].is_null());
    assert_eq!(find(&bob, theirs)["click_count"], 150);
}

#[sqlx::test]
async fn all_merges_cache_per_link_independently(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let t0 = Utc::now() - Duration::days(1);
    let a = SeedLink { created_at: t0, click_count: 10, ..SeedLink::new(ctx.alice.id, 1) }.insert(&ctx.db).await;
    let b = SeedLink { created_at: t0 + Duration::hours(1), click_count: 20, ..SeedLink::new(ctx.alice.id, 2) }
        .insert(&ctx.db)
        .await;
    let c = SeedLink { created_at: t0 + Duration::hours(2), click_count: 30, ..SeedLink::new(ctx.alice.id, 3) }
        .insert(&ctx.db)
        .await;
    ctx.cache_put(&code(1), a, 1, Utc::now());
    ctx.cache_put(&code(3), c, 7, Utc::now());

    let (_, body) = list(ctx.as_alice(), "order=Ascending").await;

    assert_eq!(find(&body, a)["click_count"], 11);
    assert_eq!(find(&body, b)["click_count"], 20);
    assert_eq!(find(&body, c)["click_count"], 37);
}

#[sqlx::test]
async fn all_rejects_invalid_query_strings(db: PgPool) {
    let ctx = Ctx::new(db).await;

    for qs in [
        "",                                   // `order` is required
        "page=1",                             // still no order
        "order=Sideways",                     // unknown variant
        "order=ascending",                    // variants are case-sensitive
        "order=Ascending&active=maybe",       // not a bool
        "order=Ascending&page=abc",           // not a number
        "order=Ascending&per_page=-1",        // negative for u64
        "order=Ascending&page=1.5",
    ] {
        let (status, _) = list(ctx.as_alice(), qs).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "query: {qs:?}");
    }
}

#[sqlx::test]
async fn all_database_failure_returns_500(db: PgPool) {
    let ctx = Ctx::new(db).await;
    break_links_table(&ctx.db).await;

    let (status, _) = list(ctx.as_alice(), "order=Ascending").await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
}

#[sqlx::test]
async fn delete_removes_own_link(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;

    let (status, body) = delete_link(ctx.as_alice(), id).await;

    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(body.is_null(), "204 must have no body");
    assert!(!link_exists(&ctx.db, id).await);
}

#[sqlx::test]
async fn delete_only_removes_the_target_link(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let target = SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;
    let sibling = SeedLink::new(ctx.alice.id, 2).insert(&ctx.db).await;
    let other_user = SeedLink::new(ctx.bob.id, 3).insert(&ctx.db).await;

    let (status, _) = delete_link(ctx.as_alice(), target).await;

    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!link_exists(&ctx.db, target).await);
    assert!(link_exists(&ctx.db, sibling).await);
    assert!(link_exists(&ctx.db, other_user).await);
}

#[sqlx::test]
async fn delete_evicts_the_links_cache_entries(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let target = SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;
    let keep = SeedLink::new(ctx.alice.id, 2).insert(&ctx.db).await;
    ctx.cache_put(&code(1), target, 4, Utc::now());
    ctx.cache_put(&code(2), keep, 1, Utc::now());

    let (status, _) = delete_link(ctx.as_alice(), target).await;

    assert_eq!(status, StatusCode::NO_CONTENT);
    let cache = ctx.cache.lock().unwrap();
    assert_eq!(cache.len(), 1);
    assert!(!cache.contains_key(&code(1)));
    assert!(cache.contains_key(&code(2)));
}

#[sqlx::test]
async fn delete_evicts_every_cache_entry_for_the_link(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let target = SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;
    ctx.cache_put("key-one", target, 1, Utc::now());
    ctx.cache_put("key-two", target, 1, Utc::now());

    let (status, _) = delete_link(ctx.as_alice(), target).await;

    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(ctx.cache_len(), 0);
}

#[sqlx::test]
async fn delete_works_when_link_not_cached(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;
    let unrelated = Uuid::new_v4();
    ctx.cache_put("unrelated", unrelated, 1, Utc::now());

    let (status, _) = delete_link(ctx.as_alice(), id).await;

    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(ctx.cache_len(), 1);
}

#[sqlx::test]
async fn delete_unknown_id_is_404(db: PgPool) {
    let ctx = Ctx::new(db).await;

    let (status, body) = delete_link(ctx.as_alice(), Uuid::new_v4()).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "Link not found");
}

#[sqlx::test]
async fn delete_other_users_link_is_404_and_changes_nothing(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let bobs = SeedLink::new(ctx.bob.id, 1).insert(&ctx.db).await;
    ctx.cache_put(&code(1), bobs, 2, Utc::now());

    let (status, body) = delete_link(ctx.as_alice(), bobs).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "Link not found");
    assert!(link_exists(&ctx.db, bobs).await);
    assert_eq!(ctx.cache_len(), 1, "cache must be untouched on 404");
}

#[sqlx::test]
async fn delete_twice_second_call_is_404(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;

    let (first, _) = delete_link(ctx.as_alice(), id).await;
    let (second, body) = delete_link(ctx.as_alice(), id).await;

    assert_eq!(first, StatusCode::NO_CONTENT);
    assert_eq!(second, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "Link not found");
}

#[sqlx::test]
async fn delete_deleted_link_disappears_from_listing_and_stats(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink { click_count: 3, ..SeedLink::new(ctx.alice.id, 1) }.insert(&ctx.db).await;

    delete_link(ctx.as_alice(), id).await;
    let (_, listing) = list(ctx.as_alice(), "order=Ascending").await;
    let (stats_status, _) = click_stats(ctx.as_alice(), id).await;

    assert_eq!(listing["total"], 0);
    assert_eq!(stats_status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn delete_rejects_malformed_id(db: PgPool) {
    let ctx = Ctx::new(db).await;

    for bad in ["not-a-uuid", "123", "00000000-0000-0000-0000-00000000000"] {
        let (status, _) = delete_link(ctx.as_alice(), bad).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "id: {bad}");
    }
}

#[sqlx::test]
async fn delete_database_failure_returns_500_and_keeps_cache(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = Uuid::new_v4();
    ctx.cache_put("c", id, 1, Utc::now());
    break_links_table(&ctx.db).await;

    let (status, body) = delete_link(ctx.as_alice(), id).await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["error"], "Database failure");
    assert_eq!(ctx.cache_len(), 1);
}

#[sqlx::test]
async fn stats_returns_click_count(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink { click_count: 7, ..SeedLink::new(ctx.alice.id, 1) }.insert(&ctx.db).await;

    let (status, body) = click_stats(ctx.as_alice(), id).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_i64(), Some(7), "body should be a bare JSON number");
}

#[sqlx::test]
async fn stats_zero_clicks(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink::new(ctx.alice.id, 1).insert(&ctx.db).await;

    let (status, body) = click_stats(ctx.as_alice(), id).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_i64(), Some(0));
}

#[sqlx::test]
async fn stats_includes_unrecorded_clicks_from_cache(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink { click_count: 7, ..SeedLink::new(ctx.alice.id, 1) }.insert(&ctx.db).await;
    ctx.cache_put(&code(1), id, 5, Utc::now());

    let (status, body) = click_stats(ctx.as_alice(), id).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_i64(), Some(12));
    assert_eq!(ctx.cache_len(), 1, "stats must not drain the cache");
}

#[sqlx::test]
async fn stats_sums_all_cache_entries_for_the_link(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink { click_count: 1, ..SeedLink::new(ctx.alice.id, 1) }.insert(&ctx.db).await;
    ctx.cache_put("k1", id, 2, Utc::now());
    ctx.cache_put("k2", id, 3, Utc::now());

    let (_, body) = click_stats(ctx.as_alice(), id).await;

    assert_eq!(body.as_i64(), Some(6));
}

#[sqlx::test]
async fn stats_ignores_cache_entries_for_other_links(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink { click_count: 4, ..SeedLink::new(ctx.alice.id, 1) }.insert(&ctx.db).await;
    let other = SeedLink { click_count: 0, ..SeedLink::new(ctx.alice.id, 2) }.insert(&ctx.db).await;
    ctx.cache_put(&code(2), other, 99, Utc::now());

    let (_, body) = click_stats(ctx.as_alice(), id).await;

    assert_eq!(body.as_i64(), Some(4));
}

#[sqlx::test]
async fn stats_cache_entry_with_zero_pending_adds_nothing(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let id = SeedLink { click_count: 4, ..SeedLink::new(ctx.alice.id, 1) }.insert(&ctx.db).await;
    ctx.cache_put(&code(1), id, 0, Utc::now());

    let (_, body) = click_stats(ctx.as_alice(), id).await;

    assert_eq!(body.as_i64(), Some(4));
}

#[sqlx::test]
async fn stats_unknown_id_is_404(db: PgPool) {
    let ctx = Ctx::new(db).await;

    let (status, body) = click_stats(ctx.as_alice(), Uuid::new_v4()).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "Link not found");
}

#[sqlx::test]
async fn stats_other_users_link_is_404(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let bobs = SeedLink { click_count: 10, ..SeedLink::new(ctx.bob.id, 1) }.insert(&ctx.db).await;
    ctx.cache_put(&code(1), bobs, 5, Utc::now());

    let (status, body) = click_stats(ctx.as_alice(), bobs).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "Link not found");
    let (owner_status, owner_body) = click_stats(ctx.as_bob(), bobs).await;
    assert_eq!(owner_status, StatusCode::OK);
    assert_eq!(owner_body.as_i64(), Some(15));
}

#[sqlx::test]
async fn stats_cache_alone_does_not_make_a_link_exist(db: PgPool) {
    // A stale cache entry for a link that is gone from the DB must still 404.
    let ctx = Ctx::new(db).await;
    let ghost = Uuid::new_v4();
    ctx.cache_put("ghost", ghost, 10, Utc::now());

    let (status, _) = click_stats(ctx.as_alice(), ghost).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn stats_rejects_malformed_id(db: PgPool) {
    let ctx = Ctx::new(db).await;

    for bad in ["not-a-uuid", "42", "zzzzzzzz-zzzz-zzzz-zzzz-zzzzzzzzzzzz"] {
        let (status, _) = click_stats(ctx.as_alice(), bad).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "id: {bad}");
    }
}

#[sqlx::test]
async fn stats_database_failure_returns_500(db: PgPool) {
    let ctx = Ctx::new(db).await;
    break_links_table(&ctx.db).await;

    let (status, body) = click_stats(ctx.as_alice(), Uuid::new_v4()).await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["error"], "Database failure");
}

#[sqlx::test]
async fn flow_create_list_stats_delete(db: PgPool) {
    let ctx = Ctx::new(db).await;

    let (s, created) = create(ctx.as_alice(), json!({ "url": "https://example.com/flow" })).await;
    assert_eq!(s, StatusCode::CREATED);
    let id: Uuid = created["id"].as_str().unwrap().parse().unwrap();

    let (_, listing) = list(ctx.as_alice(), "order=Descending").await;
    assert_eq!(ids(&listing), vec![id.to_string()]);

    ctx.cache_put(created["code"].as_str().unwrap(), id, 2, Utc::now());
    let (_, clicks) = click_stats(ctx.as_alice(), id).await;
    assert_eq!(clicks.as_i64(), Some(2));
    let (_, listing) = list(ctx.as_alice(), "order=Descending").await;
    assert_eq!(find(&listing, id)["click_count"], 2);

    let (s, _) = delete_link(ctx.as_alice(), id).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    assert_eq!(ctx.cache_len(), 0);
    let (_, listing) = list(ctx.as_alice(), "order=Descending").await;
    assert_eq!(listing["total"], 0);
}

#[sqlx::test]
async fn flow_users_cannot_see_or_touch_each_others_links(db: PgPool) {
    let ctx = Ctx::new(db).await;
    let (_, created) = create(ctx.as_alice(), json!({ "url": "https://example.com/private" })).await;
    let id: Uuid = created["id"].as_str().unwrap().parse().unwrap();

    let (_, bob_list) = list(ctx.as_bob(), "order=Ascending").await;
    let (bob_stats, _) = click_stats(ctx.as_bob(), id).await;
    let (bob_delete, _) = delete_link(ctx.as_bob(), id).await;

    assert_eq!(bob_list["total"], 0);
    assert_eq!(bob_stats, StatusCode::NOT_FOUND);
    assert_eq!(bob_delete, StatusCode::NOT_FOUND);
    assert!(link_exists(&ctx.db, id).await);
}