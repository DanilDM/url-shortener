//! E2E tests for /api/v1/auth/*.
use reqwest::{header::AUTHORIZATION, Client, Method, Response, StatusCode};
use serde_json::{json, Value};
use uuid::Uuid;

const PASSWORD: &str = "Correct-Horse-Battery-9!";

fn url(path: &str) -> String {
    format!("http://127.0.0.1:3000/api/v1/auth/{path}")
}

fn unique_username() -> String {
    format!("e2e_{}", &Uuid::new_v4().simple().to_string()[..16])
}

async fn post_credentials(path: &str, username: &str, password: &str) -> Response {
    Client::new()
        .post(url(path))
        .json(&json!({ "username": username, "password": password }))
        .send()
        .await
        .expect("request failed, is the server running?")
}

// Calls a protected endpoint with an optional raw Authorization header.
async fn call(method: Method, path: &str, authorization: Option<&str>) -> Response {
    let mut request = Client::new().request(method, url(path));
    if let Some(value) = authorization {
        request = request.header(AUTHORIZATION, value);
    }
    request.send().await.expect("request failed")
}

async fn me(token: &str) -> Response {
    call(Method::GET, "me", Some(&format!("Bearer {token}"))).await
}

async fn logout(token: &str) -> Response {
    call(Method::POST, "logout", Some(&format!("Bearer {token}"))).await
}

async fn register(username: &str) -> Value {
    let res = post_credentials("register", username, PASSWORD).await;
    assert_eq!(res.status(), StatusCode::CREATED);
    res.json().await.expect("register body is not JSON")
}

async fn login(username: &str) -> String {
    let res = post_credentials("login", username, PASSWORD).await;
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.expect("login body is not JSON");
    body["access_token"].as_str().expect("no access_token").to_owned()
}

async fn assert_error(res: Response, status: StatusCode) -> Value {
    assert_eq!(res.status(), status);
    let body: Value = res.json().await.expect("error body is not JSON");
    assert!(body["error"].is_string(), "not an ErrorResponse: {body}");
    body
}

// UserResponse must contain only id and username, never a password or hash.
fn assert_user(user: &Value, username: &str) {
    let object = user.as_object().expect("user is not an object");
    assert_eq!(object.len(), 2, "unexpected fields in {user}");
    assert_eq!(user["username"], username);
    Uuid::parse_str(user["id"].as_str().expect("no id")).expect("id is not a UUID");
}

// ---------- register ----------

#[tokio::test]
async fn register_creates_user() {
    let username = unique_username();
    let user = register(&username).await;
    assert_user(&user, &username);
}

#[tokio::test]
async fn register_duplicate_username_conflicts() {
    let username = unique_username();
    register(&username).await;

    let res = post_credentials("register", &username, "Another-Password-7!").await;
    assert_error(res, StatusCode::CONFLICT).await;

    // The original password must not have been overwritten.
    login(&username).await;
}

#[tokio::test]
async fn register_concurrent_duplicates_create_only_one_user() {
    let username = unique_username();
    let tasks: Vec<_> = (0..8)
        .map(|_| {
            let username = username.clone();
            tokio::spawn(async move {
                post_credentials("register", &username, PASSWORD).await.status()
            })
        })
        .collect();

    let mut statuses = Vec::new();
    for task in tasks {
        statuses.push(task.await.unwrap());
    }

    let created = statuses.iter().filter(|s| **s == StatusCode::CREATED).count();
    let conflicts = statuses.iter().filter(|s| **s == StatusCode::CONFLICT).count();
    assert_eq!((created, conflicts), (1, 7), "statuses: {statuses:?}");
}

#[tokio::test]
async fn register_and_login_reject_malformed_bodies() {
    for path in ["register", "login"] {
        for body in [
            "",
            "{",
            "{}",
            r#"{"username":"someone"}"#,
            r#"{"password":"something"}"#,
            r#"{"username":1,"password":true}"#,
        ] {
            let res = Client::new()
                .post(url(path))
                .header("content-type", "application/json")
                .body(body)
                .send()
                .await
                .expect("request failed");
            // The spec doesn't document the exact code (axum uses 400 or 422).
            assert!(res.status().is_client_error(), "{path} {body:?}: {}", res.status());
        }
    }
}

// ---------- login ----------

#[tokio::test]
async fn login_returns_token_and_user() {
    let username = unique_username();
    let registered = register(&username).await;

    let res = post_credentials("login", &username, PASSWORD).await;
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();

    assert!(!body["access_token"].as_str().expect("no access_token").is_empty());
    let token_type = body["token_type"].as_str().expect("no token_type");
    assert!(token_type.eq_ignore_ascii_case("bearer"), "token_type: {token_type}");
    assert!(body["expires_in"].as_u64().expect("no expires_in") > 0);
    assert_user(&body["user"], &username);
    assert_eq!(body["user"]["id"], registered["id"]);
}

#[tokio::test]
async fn login_failures_do_not_reveal_whether_user_exists() {
    let username = unique_username();
    register(&username).await;

    let wrong_password = post_credentials("login", &username, "wrong-password").await;
    let unknown_user = post_credentials("login", &unique_username(), PASSWORD).await;

    let a = assert_error(wrong_password, StatusCode::UNAUTHORIZED).await;
    let b = assert_error(unknown_user, StatusCode::UNAUTHORIZED).await;
    assert_eq!(a, b);
}

// ---------- me ----------

#[tokio::test]
async fn me_returns_the_token_owner() {
    let (alice, bob) = (unique_username(), unique_username());
    let alice_user = register(&alice).await;
    let bob_user = register(&bob).await;

    for (name, expected) in [(&alice, alice_user), (&bob, bob_user)] {
        let res = me(&login(name).await).await;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.json::<Value>().await.unwrap(), expected);
    }
}

// ---------- logout ----------

#[tokio::test]
async fn logout_revokes_the_token() {
    let username = unique_username();
    register(&username).await;
    let token = login(&username).await;

    assert_eq!(logout(&token).await.status(), StatusCode::NO_CONTENT);
    assert_error(me(&token).await, StatusCode::UNAUTHORIZED).await;
    assert_error(logout(&token).await, StatusCode::UNAUTHORIZED).await;

    // The account itself still works.
    let fresh = login(&username).await;
    assert_eq!(me(&fresh).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn logout_leaves_other_sessions_active() {
    let username = unique_username();
    register(&username).await;
    let first = login(&username).await;
    // JWTs issued within the same second can be byte-identical.
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let second = login(&username).await;

    assert_eq!(logout(&first).await.status(), StatusCode::NO_CONTENT);
    assert_eq!(me(&second).await.status(), StatusCode::OK);
}

// ---------- protected endpoints ----------

#[tokio::test]
async fn protected_endpoints_reject_bad_credentials() {
    let username = unique_username();
    register(&username).await;
    let token = login(&username).await;

    // Change the first character of the signature (or of an opaque token).
    let mut tampered = token.clone();
    let i = tampered.rfind('.').map_or(0, |dot| dot + 1);
    let replacement = if &tampered[i..=i] == "A" { "B" } else { "A" };
    tampered.replace_range(i..=i, replacement);

    let headers = [
        None,
        Some(String::new()),
        Some("Bearer".to_owned()),
        Some("Bearer not-a-token".to_owned()),
        Some(format!("Basic {token}")),
        Some(token.clone()),
        Some(format!("Bearer {tampered}")),
    ];

    for header in &headers {
        for (method, path) in [(Method::GET, "me"), (Method::POST, "logout")] {
            let res = call(method, path, header.as_deref()).await;
            assert_eq!(res.status(), StatusCode::UNAUTHORIZED, "{path} with {header:?}");
            assert_error(res, StatusCode::UNAUTHORIZED).await;
        }
    }

    // None of the rejected logout attempts affected the real session.
    assert_eq!(me(&token).await.status(), StatusCode::OK);
}