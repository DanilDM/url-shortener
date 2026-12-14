//! E2E tests for /api/v1/urls

use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use reqwest::{redirect::Policy, Client, Method, RequestBuilder, Response, StatusCode};
use serde_json::{json, Value};
use uuid::Uuid;

const PASSWORD: &str = "Correct-Horse-Battery-9!";
/// Change to 0 if your pagination is zero-based.
const FIRST_PAGE: u64 = 1;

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

async fn create_link(token: &str, expires_at: Option<String>) -> Value {
    let res = create(token, json!({ "url": target(), "expires_at": expires_at })).await;
    assert_eq!(res.status(), StatusCode::CREATED);
    res.json().await.expect("link is not JSON")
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

async fn visit(code: &str) -> Response {
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    send(client.get(url(&format!("redirect/{code}")))).await
}

fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_else(|| panic!("no {name} in {value}"))
}

fn ids(page: &Value) -> Vec<String> {
    let data = page["data"].as_array().expect("data is not an array");
    data.iter().map(|link| field(link, "id").to_owned()).collect()
}

fn time(value: &str) -> DateTime<chrono::FixedOffset> {
    DateTime::parse_from_rfc3339(value).expect("not an RFC 3339 date")
}

// ---------- auth guard ----------

#[tokio::test]
async fn all_url_endpoints_require_a_valid_token() {
    let token = new_user().await;
    let link = create_link(&token, None).await;
    let id = field(&link, "id");

    let endpoints = [
        (Method::POST, "urls/new".to_owned()),
        (Method::GET, "urls/all?order=Ascending".to_owned()),
        (Method::GET, format!("urls/stats/{id}")),
        (Method::GET, format!("urls/delete/{id}")),
    ];

    for (method, path) in endpoints {
        for bad_token in [None, Some("not-a-token")] {
            let mut request = Client::new().request(method.clone(), url(&path));
            if method == Method::POST {
                request = request.json(&json!({ "url": target() }));
            }
            if let Some(t) = bad_token {
                request = request.bearer_auth(t);
            }
            let res = send(request).await;
            assert_eq!(res.status(), StatusCode::UNAUTHORIZED, "{path} {bad_token:?}");
            let body: Value = res.json().await.expect("error body is not JSON");
            assert!(body["error"].is_string());
        }
    }

    // Nothing was created or deleted.
    assert_eq!(ids(&list(&token, "order=Ascending").await), [id]);
}

// ---------- new ----------

#[tokio::test]
async fn new_creates_a_link_that_redirects() {
    let token = new_user().await;
    let original = target();

    let res = create(&token, json!({ "url": original })).await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let link: Value = res.json().await.unwrap();

    Uuid::parse_str(field(&link, "id")).expect("id is not a UUID");
    assert!(!field(&link, "code").is_empty());
    assert_eq!(link["original_url"], original.as_str());
    assert_eq!(link["click_count"], 0);
    assert!(link["expires_at"].is_null());
    assert!(link["last_clicked_at"].is_null());
    time(field(&link, "created_at"));

    let res = visit(field(&link, "code")).await;
    assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(res.headers()["location"], original.as_str());
}

#[tokio::test]
async fn new_stores_the_expiry() {
    let token = new_user().await;
    let expires_at = in_seconds(3600);
    let link = create_link(&token, Some(expires_at.clone())).await;
    assert_eq!(time(field(&link, "expires_at")), time(&expires_at));
}

#[tokio::test]
async fn new_generates_unique_codes_for_the_same_url() {
    let token = new_user().await;
    let body = json!({ "url": target() });
    let mut codes = std::collections::HashSet::new();

    for _ in 0..10 {
        let res = create(&token, body.clone()).await;
        assert_eq!(res.status(), StatusCode::CREATED);
        let link: Value = res.json().await.unwrap();
        assert!(codes.insert(field(&link, "code").to_owned()), "duplicate code");
    }
}

#[tokio::test]
async fn new_rejects_invalid_input() {
    let token = new_user().await;

    for body in [
        json!({ "url": "" }),
        json!({ "url": "not a url" }),
        json!({ "url": "javascript:alert(1)" }),
        json!({ "url": target(), "expires_at": in_seconds(-3600) }),
    ] {
        let res = create(&token, body.clone()).await;
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        let error: Value = res.json().await.expect("error body is not JSON");
        assert!(error["error"].is_string());
    }

    // Extractor-level failures: the exact 4xx code depends on your setup.
    for body in [json!({}), json!({ "url": 1 }), json!({ "url": target(), "expires_at": "soon" })] {
        let res = create(&token, body.clone()).await;
        assert!(res.status().is_client_error(), "{body}: {}", res.status());
    }

    assert_eq!(list(&token, "order=Ascending").await["total"], 0);
}

// ---------- all ----------

#[tokio::test]
async fn all_is_empty_for_a_new_user_and_scoped_to_the_owner() {
    let (alice, bob) = (new_user().await, new_user().await);
    create_link(&alice, None).await;

    let page = list(&bob, "order=Ascending").await;
    assert_eq!(page["total"], 0);
    assert!(ids(&page).is_empty());
}

#[tokio::test]
async fn all_orders_by_creation_time() {
    let token = new_user().await;
    let mut created = Vec::new();
    for _ in 0..3 {
        created.push(field(&create_link(&token, None).await, "id").to_owned());
    }

    assert_eq!(ids(&list(&token, "order=Ascending").await), created);
    created.reverse();
    assert_eq!(ids(&list(&token, "order=Descending").await), created);
}

#[tokio::test]
async fn all_paginates_without_gaps_or_overlaps() {
    let token = new_user().await;
    let mut created = Vec::new();
    for _ in 0..5 {
        created.push(field(&create_link(&token, None).await, "id").to_owned());
    }

    let mut seen = Vec::new();
    for (offset, expected_len) in [2, 2, 1, 0].into_iter().enumerate() {
        let number = FIRST_PAGE + offset as u64;
        let page = list(&token, &format!("order=Ascending&per_page=2&page={number}")).await;
        assert_eq!(page["page"], number);
        assert_eq!(page["per_page"], 2);
        assert_eq!(page["total"], 5);
        assert_eq!(page["total_pages"], 3);
        assert_eq!(ids(&page).len(), expected_len, "page {number}");
        seen.extend(ids(&page));
    }
    assert_eq!(seen, created);
}

#[tokio::test]
async fn all_filters_by_active() {
    let token = new_user().await;
    let active = create_link(&token, None).await;
    let expiring = create_link(&token, Some(in_seconds(2))).await;
    tokio::time::sleep(Duration::from_secs(3)).await;

    let (active_id, expired_id) = (field(&active, "id"), field(&expiring, "id"));
    assert_eq!(ids(&list(&token, "order=Ascending&active=true").await), [active_id]);
    assert_eq!(ids(&list(&token, "order=Ascending&active=false").await), [expired_id]);
    assert_eq!(ids(&list(&token, "order=Ascending").await), [active_id, expired_id]);

    assert_eq!(visit(field(&expiring, "code")).await.status(), StatusCode::GONE);
}

#[tokio::test]
async fn all_rejects_invalid_queries() {
    let token = new_user().await;

    for query in [
        "",
        "order=sideways",
        "order=Ascending&page=-1",
        "order=Ascending&per_page=abc",
        "order=Ascending&active=maybe",
    ] {
        let request = Client::new().get(url(&format!("urls/all?{query}"))).bearer_auth(&token);
        let res = send(request).await;
        assert!(res.status().is_client_error(), "{query:?}: {}", res.status());
    }

    // Must not panic or return a server error.
    let request = Client::new()
        .get(url("urls/all?order=Ascending&per_page=0"))
        .bearer_auth(&token);
    assert!(!send(request).await.status().is_server_error());
}

// ---------- stats ----------

#[tokio::test]
async fn stats_counts_redirects() {
    let token = new_user().await;
    let link = create_link(&token, None).await;
    let id = field(&link, "id");

    let res = stats(&token, id).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.json::<i64>().await.unwrap(), 0);

    for _ in 0..3 {
        let res = visit(field(&link, "code")).await;
        assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
    }

    // Poll in case clicks are recorded in a background task.
    let mut count = 0;
    for _ in 0..20 {
        count = stats(&token, id).await.json::<i64>().await.unwrap();
        if count == 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(count, 3);

    let page = list(&token, "order=Ascending").await;
    assert_eq!(page["data"][0]["click_count"], 3);
    time(field(&page["data"][0], "last_clicked_at"));
}

#[tokio::test]
async fn stats_and_delete_handle_unknown_and_malformed_ids() {
    let token = new_user().await;
    let unknown = Uuid::new_v4().to_string();

    assert_eq!(stats(&token, &unknown).await.status(), StatusCode::NOT_FOUND);
    assert_eq!(delete(&token, &unknown).await.status(), StatusCode::NOT_FOUND);
    assert!(stats(&token, "not-a-uuid").await.status().is_client_error());
    assert!(delete(&token, "not-a-uuid").await.status().is_client_error());
}

#[tokio::test]
async fn other_users_cannot_read_or_delete_a_link() {
    let (alice, bob) = (new_user().await, new_user().await);
    let link = create_link(&alice, None).await;
    let id = field(&link, "id");

    assert_eq!(stats(&bob, id).await.status(), StatusCode::NOT_FOUND);
    assert_eq!(delete(&bob, id).await.status(), StatusCode::NOT_FOUND);

    assert_eq!(ids(&list(&alice, "order=Ascending").await), [id]);
    let res = visit(field(&link, "code")).await;
    assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
}

// ---------- delete ----------

#[tokio::test]
async fn delete_removes_only_the_target_link() {
    let token = new_user().await;
    let doomed = create_link(&token, None).await;
    let kept = create_link(&token, None).await;
    let id = field(&doomed, "id");

    assert_eq!(delete(&token, id).await.status(), StatusCode::NO_CONTENT);

    let page = list(&token, "order=Ascending&active=true").await;
    assert_eq!(ids(&page), [field(&kept, "id")]);

    let status = visit(field(&doomed, "code")).await.status();
    assert!(
        status == StatusCode::NOT_FOUND || status == StatusCode::GONE,
        "deleted link still resolves: {status}"
    );
    assert_eq!(delete(&token, id).await.status(), StatusCode::NOT_FOUND);

    let res = visit(field(&kept, "code")).await;
    assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
}