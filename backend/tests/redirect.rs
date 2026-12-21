//! E2E tests for /api/v1/redirect

use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use reqwest::{redirect::Policy, Client, Method, RequestBuilder, Response, StatusCode};
use serde_json::{json, Value};
use uuid::Uuid;

const PASSWORD: &str = "Correct-Horse-Battery-9!";

fn url(path: &str) -> String {
    format!("http://127.0.0.1:3000/api/v1/{path}")
}

fn target() -> String {
    format!("https://example.com/e2e/{}", Uuid::new_v4().simple())
}

fn in_seconds(seconds: i64) -> String {
    (Utc::now() + chrono::Duration::seconds(seconds)).to_rfc3339_opts(SecondsFormat::Micros, true)
}

async fn send(request: RequestBuilder) -> Response {
    request.send().await.expect("request failed, is the server running?")
}

/// Registers a fresh user and returns their token, so each test is isolated.
async fn new_user() -> String {
    let username = format!("e2e_{}", &Uuid::new_v4().simple().to_string()[..16]);
    let credentials = json!({ "username": username, "password": PASSWORD });

    let res = send(Client::new().post(url("auth/register")).json(&credentials)).await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let res = send(Client::new().post(url("auth/login")).json(&credentials)).await;
    assert_eq!(res.status(), StatusCode::OK);

    let body: Value = res.json().await.unwrap();
    body["access_token"].as_str().expect("no access_token").to_owned()
}

async fn create(token: &str, body: Value) -> Response {
    send(Client::new().post(url("urls/new")).bearer_auth(token).json(&body)).await
}

async fn create_link_to(token: &str, original: &str, expires_at: Option<String>) -> Value {
    let res = create(token, json!({ "url": original, "expires_at": expires_at })).await;
    assert_eq!(res.status(), StatusCode::CREATED);
    res.json().await.expect("link is not JSON")
}

async fn create_link(token: &str, expires_at: Option<String>) -> Value {
    create_link_to(token, &target(), expires_at).await
}

async fn list(token: &str, query: &str) -> Value {
    let res = send(Client::new().get(url(&format!("urls/all?{query}"))).bearer_auth(token)).await;
    assert_eq!(res.status(), StatusCode::OK, "query: {query}");
    res.json().await.expect("page is not JSON")
}

async fn delete(token: &str, id: &str) -> Response {
    send(Client::new().get(url(&format!("urls/delete/{id}"))).bearer_auth(token)).await
}

async fn stats(token: &str, id: &str) -> Response {
    send(Client::new().get(url(&format!("urls/stats/{id}"))).bearer_auth(token)).await
}

/// Visits a short code without following redirects and without credentials.
async fn visit(code: &str) -> Response {
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    send(client.get(url(&format!("redirect/{code}")))).await
}

fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_else(|| panic!("no {name} in {value}"))
}

fn time(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .expect("not an RFC 3339 date")
        .with_timezone(&Utc)
}

/// A well-formed code (same length, alphanumeric) that almost certainly doesn't exist.
fn unknown_code(like: &str) -> String {
    loop {
        let candidate: String = Uuid::new_v4()
            .simple()
            .to_string()
            .chars()
            .cycle()
            .take(like.len())
            .collect();
        if candidate != like {
            return candidate;
        }
    }
}

/// The real code with its last character changed.
fn near_miss(code: &str) -> String {
    let mut chars: Vec<char> = code.chars().collect();
    let last = chars.last_mut().expect("empty code");
    *last = if *last == 'a' { 'b' } else { 'a' };
    chars.into_iter().collect()
}

async fn click_count(token: &str, id: &str) -> i64 {
    let res = stats(token, id).await;
    assert_eq!(res.status(), StatusCode::OK);
    res.json::<i64>().await.unwrap()
}

/// Polls in case clicks are recorded in a background task.
async fn wait_for_clicks(token: &str, id: &str, expected: i64) -> i64 {
    let mut count = 0;
    for _ in 0..20 {
        count = click_count(token, id).await;
        if count == expected {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    count
}

// ---------- happy path ----------

#[tokio::test]
async fn redirect_responds_with_a_temporary_redirect_to_the_original_url() {
    let token = new_user().await;
    let original = target();
    let link = create_link_to(&token, &original, None).await;

    let res = visit(field(&link, "code")).await;
    assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(res.headers()["location"], original.as_str());
}

#[tokio::test]
async fn redirect_is_public_and_ignores_credentials() {
    let token = new_user().await;
    let original = target();
    let link = create_link_to(&token, &original, None).await;
    let endpoint = url(&format!("redirect/{}", field(&link, "code")));
    let client = Client::builder().redirect(Policy::none()).build().unwrap();

    // No Authorization header at all.
    let res = send(client.get(&endpoint)).await;
    assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);

    // A garbage token must not turn a public endpoint into a 401.
    let res = send(client.get(&endpoint).bearer_auth("not-a-token")).await;
    assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(res.headers()["location"], original.as_str());
}

#[tokio::test]
async fn redirect_preserves_query_strings() {
    let token = new_user().await;
    let original = format!("{}?utm_source=e2e&q=a%20b&empty=", target());
    let link = create_link_to(&token, &original, None).await;

    let res = visit(field(&link, "code")).await;
    assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
    // Adjust if your service normalizes URLs before storing them.
    assert_eq!(res.headers()["location"], original.as_str());
}

#[tokio::test]
async fn redirect_resolves_each_code_to_its_own_target() {
    let token = new_user().await;
    let mut links = Vec::new();
    for _ in 0..3 {
        let original = target();
        let link = create_link_to(&token, &original, None).await;
        links.push((field(&link, "code").to_owned(), original));
    }

    for (code, original) in &links {
        let res = visit(code).await;
        assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT, "{code}");
        assert_eq!(res.headers()["location"], original.as_str(), "{code}");
    }
}

#[tokio::test]
async fn redirect_works_for_links_owned_by_any_user() {
    let (alice, bob) = (new_user().await, new_user().await);
    let (alice_url, bob_url) = (target(), target());
    let alice_link = create_link_to(&alice, &alice_url, None).await;
    let bob_link = create_link_to(&bob, &bob_url, None).await;

    let res = visit(field(&alice_link, "code")).await;
    assert_eq!(res.headers()["location"], alice_url.as_str());
    let res = visit(field(&bob_link, "code")).await;
    assert_eq!(res.headers()["location"], bob_url.as_str());
}

// ---------- unknown codes ----------

#[tokio::test]
async fn redirect_returns_404_for_unknown_codes() {
    let token = new_user().await;
    let link = create_link(&token, None).await;
    let code = field(&link, "code");

    // Well-formed (right length, alphanumeric) but not in the database.
    let unknown = [unknown_code(code), unknown_code(code), near_miss(code)];

    for candidate in unknown {
        let res = visit(&candidate).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "code: {candidate}");
        assert!(res.headers().get("location").is_none(), "code: {candidate}");
        let body: Value = res.json().await.expect("error body is not JSON");
        assert!(body["error"].is_string());
    }
}

#[tokio::test]
async fn redirect_returns_400_for_malformed_codes() {
    let token = new_user().await;
    let link = create_link(&token, None).await;
    let code = field(&link, "code");
    assert!(code.len() > 1);

    let malformed = [
        "x".to_owned(),
        format!("{code}x"),                     // too long
        code[..code.len() - 1].to_owned(),      // too short
        "a".repeat(512),
        format!("{}-", &code[..code.len() - 1]), // right length, not alphanumeric
        format!("{}é", &code[..code.len() - 1]), // non-ASCII letter
    ];

    for candidate in malformed {
        let res = visit(&candidate).await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST, "code: {candidate}");
        assert!(res.headers().get("location").is_none(), "code: {candidate}");
        let body: Value = res.json().await.expect("error body is not JSON");
        assert!(body["error"].is_string());
    }
}

#[tokio::test]
async fn redirect_handles_hostile_codes_without_a_server_error() {
    // The exact status (400 vs 404) depends on your router, but it must never be a 5xx or a redirect.
    for code in ["%00", "%F0%9F%A6%80", "..%2F..%2Fetc%2Fpasswd", "%27%20OR%201%3D1--", "%25"] {
        let res = visit(code).await;
        let status = res.status();
        assert!(status.is_client_error(), "{code}: {status}");
    }
}

// ---------- expiry and deletion ----------

#[tokio::test]
async fn redirect_returns_410_once_a_link_has_expired() {
    let token = new_user().await;
    let link = create_link(&token, Some(in_seconds(2))).await;
    let code = field(&link, "code");

    // Still valid.
    assert_eq!(visit(code).await.status(), StatusCode::TEMPORARY_REDIRECT);

    tokio::time::sleep(Duration::from_secs(3)).await;

    let res = visit(code).await;
    assert_eq!(res.status(), StatusCode::GONE);
    assert!(res.headers().get("location").is_none());
}

#[tokio::test]
async fn redirect_does_not_count_clicks_on_expired_links() {
    let token = new_user().await;
    let link = create_link(&token, Some(in_seconds(2))).await;
    let (id, code) = (field(&link, "id"), field(&link, "code"));

    assert_eq!(visit(code).await.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(wait_for_clicks(&token, id, 1).await, 1);

    tokio::time::sleep(Duration::from_secs(3)).await;
    for _ in 0..3 {
        assert_eq!(visit(code).await.status(), StatusCode::GONE);
    }

    // Give a background recorder time to (wrongly) bump the counter.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(click_count(&token, id).await, 1);
}

#[tokio::test]
async fn redirect_stops_working_after_the_link_is_deleted() {
    let token = new_user().await;
    let link = create_link(&token, None).await;
    let (id, code) = (field(&link, "id"), field(&link, "code"));

    assert_eq!(visit(code).await.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(delete(&token, id).await.status(), StatusCode::NO_CONTENT);

    let status = visit(code).await.status();
    assert!(
        status == StatusCode::NOT_FOUND || status == StatusCode::GONE,
        "deleted link still resolves: {status}"
    );
}

#[tokio::test]
async fn redirect_keeps_working_for_links_that_never_expire() {
    let token = new_user().await;
    let link = create_link(&token, Some(in_seconds(3600))).await;

    let res = visit(field(&link, "code")).await;
    assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
}

// ---------- click tracking ----------

#[tokio::test]
async fn redirect_records_clicks_and_the_last_click_time() {
    let token = new_user().await;
    let link = create_link(&token, None).await;
    let (id, code) = (field(&link, "id"), field(&link, "code"));
    let slack = chrono::Duration::seconds(5);

    assert!(link["last_clicked_at"].is_null());

    let before = Utc::now();
    assert_eq!(visit(code).await.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(wait_for_clicks(&token, id, 1).await, 1);
    let after = Utc::now();

    let page = list(&token, "order=Ascending").await;
    assert_eq!(page["data"][0]["click_count"], 1);
    let first = time(field(&page["data"][0], "last_clicked_at"));
    assert!(first >= before - slack && first <= after + slack, "{first} not in [{before}, {after}]");

    // A later click moves the timestamp forward.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(visit(code).await.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(wait_for_clicks(&token, id, 2).await, 2);

    let page = list(&token, "order=Ascending").await;
    assert_eq!(page["data"][0]["click_count"], 2);
    let second = time(field(&page["data"][0], "last_clicked_at"));
    assert!(second > first, "last_clicked_at did not advance: {first} -> {second}");
}

#[tokio::test]
async fn redirect_only_counts_clicks_for_the_visited_link() {
    let token = new_user().await;
    let visited = create_link(&token, None).await;
    let untouched = create_link(&token, None).await;

    for _ in 0..2 {
        assert_eq!(visit(field(&visited, "code")).await.status(), StatusCode::TEMPORARY_REDIRECT);
    }
    assert_eq!(wait_for_clicks(&token, field(&visited, "id"), 2).await, 2);

    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(click_count(&token, field(&untouched, "id")).await, 0);

    let page = list(&token, "order=Descending").await;
    assert!(page["data"][0]["last_clicked_at"].is_null());
}

#[tokio::test]
async fn redirect_does_not_count_unknown_codes_or_other_links() {
    let token = new_user().await;
    let link = create_link(&token, None).await;
    let id = field(&link, "id");

    let missing = unknown_code(field(&link, "code"));
    for _ in 0..3 {
        assert_eq!(visit(&missing).await.status(), StatusCode::NOT_FOUND);
    }

    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(click_count(&token, id).await, 0);
}

#[tokio::test]
async fn redirect_counts_concurrent_clicks_exactly() {
    let token = new_user().await;
    let link = create_link(&token, None).await;
    let (id, code) = (field(&link, "id").to_owned(), field(&link, "code").to_owned());
    const VISITS: i64 = 20;

    let handles: Vec<_> = (0..VISITS)
        .map(|_| {
            let code = code.clone();
            tokio::spawn(async move { visit(&code).await.status() })
        })
        .collect();
    for handle in handles {
        assert_eq!(handle.await.unwrap(), StatusCode::TEMPORARY_REDIRECT);
    }

    // No lost updates.
    assert_eq!(wait_for_clicks(&token, &id, VISITS).await, VISITS);
}

// ---------- methods ----------

#[tokio::test]
async fn redirect_only_answers_get() {
    let token = new_user().await;
    let link = create_link(&token, None).await;
    let code = field(&link, "code");
    let id = field(&link, "id");

    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
        let res = send(client.request(method.clone(), url(&format!("redirect/{code}")))).await;
        let status = res.status();
        assert!(status.is_client_error(), "{method}: {status}");
        assert_ne!(status, StatusCode::TEMPORARY_REDIRECT, "{method}");
    }

    // The link is untouched and no clicks were recorded.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(click_count(&token, id).await, 0);
    assert_eq!(visit(code).await.status(), StatusCode::TEMPORARY_REDIRECT);
}