use std::{collections::HashMap, sync::Arc};

use axum::{
    Extension, Router,
    body::Body,
    http::{Method, Request, StatusCode},
    routing::{get, post},
};
use jsonwebtoken::{DecodingKey, Validation, decode};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Mutex;
use tower::ServiceExt as _;
use http_body_util::BodyExt as _;

use super::dto;
use super::handler::{login, logout, me, register};

const SECRET: &str = "test-secret";
const TTL_MINUTES: u64 = 15;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn set_env_once() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // `unsafe` is required on edition 2024 and merely warns on 2021.
        #[allow(unused_unsafe)]
        unsafe {
            std::env::set_var("JWT_EXP_MINUTES", TTL_MINUTES.to_string());
        }
    });
}

fn state(db: PgPool) -> crate::state::App {
    use crate::urls::state::CachedLink;
    crate::state::App {
        db,
        jwt_secret: SECRET.into(),
        links_cache: Arc::new(Mutex::new(HashMap::<String, CachedLink>::new())),
    }
}

/// Public routes (no auth middleware).
fn public_app(db: PgPool) -> Router {
    set_env_once();
    Router::new()
        .route("/auth/register", post(register::it))
        .route("/auth/login", post(login::it))
        .with_state(state(db))
}

/// `/auth/me` with the user the auth middleware would normally inject.
fn me_app(user: dto::UserResponse) -> Router {
    Router::new()
        .route("/auth/me", get(me::it))
        .layer(Extension(user))
}

/// `/auth/logout` with the claims the auth middleware would normally inject.
fn logout_app(db: PgPool, claims: dto::Claims) -> Router {
    Router::new()
        .route("/auth/logout", post(logout::it))
        .layer(Extension(claims))
        .with_state(state(db))
}

async fn send(app: Router, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            req = req.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let res = app.oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    // Error bodies may not be JSON; fall back to Null rather than panic.
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn post_json(app: Router, uri: &str, body: Value) -> (StatusCode, Value) {
    send(app, Method::POST, uri, Some(body)).await
}

async fn seed_user(db: &PgPool, username: &str, password: &str) -> uuid::Uuid {
    let id = uuid::Uuid::new_v4();
    let hash = crate::util::password::hash(password.to_string()).unwrap();
    sqlx::query!(
        "INSERT INTO users (id, username, password_hash) VALUES ($1, $2, $3)",
        id,
        username,
        hash
    )
    .execute(db)
    .await
    .unwrap();
    id
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn decode_claims(token: &str) -> dto::Claims {
    decode::<dto::Claims>(
        token,
        &DecodingKey::from_secret(SECRET.as_bytes()),
        &Validation::default(),
    )
    .expect("token should be valid and signed with the test secret")
    .claims
}

fn claims_for(user_id: uuid::Uuid, exp_in_secs: u64) -> dto::Claims {
    dto::Claims {
        sub: user_id.to_string(),
        exp: (now_secs() + exp_in_secs) as usize,
        jti: uuid::Uuid::new_v4(),
    }
}

// ---------------------------------------------------------------------------
// register
// ---------------------------------------------------------------------------

mod register_tests {
    use super::*;

    #[sqlx::test(migrations = "./migrations")]
    async fn creates_account_and_returns_201(db: PgPool) {
        let (status, body) = post_json(
            public_app(db.clone()),
            "/auth/register",
            json!({ "username": "alice", "password": "hunter2" }),
        )
        .await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(body["username"], "alice");
        assert!(uuid::Uuid::parse_str(body["id"].as_str().unwrap()).is_ok());

        // Row exists and matches the returned id.
        let row = sqlx::query!(r#"SELECT id, username FROM users WHERE username = 'alice'"#)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(row.id.to_string(), body["id"].as_str().unwrap());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn never_leaks_password_or_hash(db: PgPool) {
        let (_, body) = post_json(
            public_app(db),
            "/auth/register",
            json!({ "username": "alice", "password": "hunter2" }),
        )
        .await;

        let raw = body.to_string();
        assert!(body.get("password").is_none());
        assert!(body.get("password_hash").is_none());
        assert!(!raw.contains("hunter2"));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn stores_a_hash_not_the_plaintext(db: PgPool) {
        post_json(
            public_app(db.clone()),
            "/auth/register",
            json!({ "username": "alice", "password": "hunter2" }),
        )
        .await;

        let stored = sqlx::query_scalar!(
            r#"SELECT password_hash FROM users WHERE username = 'alice'"#
        )
        .fetch_one(&db)
        .await
        .unwrap();

        assert_ne!(stored, "hunter2");
        assert!(crate::util::password::verify("hunter2", &stored));
        assert!(!crate::util::password::verify("wrong", &stored));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn duplicate_username_is_409_and_does_not_overwrite(db: PgPool) {
        let original_id = seed_user(&db, "alice", "original-pw").await;

        let (status, _) = post_json(
            public_app(db.clone()),
            "/auth/register",
            json!({ "username": "alice", "password": "attacker-pw" }),
        )
        .await;

        assert_eq!(status, StatusCode::CONFLICT);

        let n = sqlx::query_scalar!(r#"SELECT COUNT(*) AS "n!" FROM users WHERE username = 'alice'"#)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(n, 1);

        // Original password still works.
        let hash = sqlx::query_scalar!(r#"SELECT password_hash FROM users WHERE id = $1"#, original_id)
            .fetch_one(&db)
            .await
            .unwrap();
        assert!(crate::util::password::verify("original-pw", &hash));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn same_password_gets_different_hashes(db: PgPool) {
        for name in ["alice", "bob"] {
            post_json(
                public_app(db.clone()),
                "/auth/register",
                json!({ "username": name, "password": "same-password" }),
            )
            .await;
        }

        let hashes = sqlx::query_scalar!(r#"SELECT password_hash FROM users"#)
            .fetch_all(&db)
            .await
            .unwrap();
        assert_eq!(hashes.len(), 2);
        assert_ne!(hashes[0], hashes[1], "hashes must be salted");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn missing_field_is_rejected_by_extractor(db: PgPool) {
        let (status, _) = post_json(
            public_app(db),
            "/auth/register",
            json!({ "username": "alice" }),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn database_failure_is_500(db: PgPool) {
        sqlx::query("DROP TABLE users CASCADE").execute(&db).await.unwrap();

        let (status, _) = post_json(
            public_app(db),
            "/auth/register",
            json!({ "username": "alice", "password": "hunter2" }),
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }
}

// ---------------------------------------------------------------------------
// login
// ---------------------------------------------------------------------------

mod login_tests {
    use super::*;

    async fn login(db: &PgPool, username: &str, password: &str) -> (StatusCode, Value) {
        post_json(
            public_app(db.clone()),
            "/auth/login",
            json!({ "username": username, "password": password }),
        )
        .await
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn valid_credentials_return_token_and_user(db: PgPool) {
        let id = seed_user(&db, "alice", "hunter2").await;

        let (status, body) = login(&db, "alice", "hunter2").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["token_type"], "Bearer");
        assert_eq!(body["expires_in"], TTL_MINUTES * 60);
        assert_eq!(body["user"]["id"], id.to_string());
        assert_eq!(body["user"]["username"], "alice");

        let claims = decode_claims(body["access_token"].as_str().unwrap());
        assert_eq!(claims.sub, id.to_string());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn token_expiry_matches_configured_ttl(db: PgPool) {
        seed_user(&db, "alice", "hunter2").await;

        let before = now_secs();
        let (_, body) = login(&db, "alice", "hunter2").await;
        let after = now_secs();

        let exp = decode_claims(body["access_token"].as_str().unwrap()).exp as u64;
        let ttl = TTL_MINUTES * 60;
        assert!(exp >= before + ttl && exp <= after + ttl, "exp={exp}");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn each_login_gets_a_unique_jti(db: PgPool) {
        seed_user(&db, "alice", "hunter2").await;

        let (_, a) = login(&db, "alice", "hunter2").await;
        let (_, b) = login(&db, "alice", "hunter2").await;

        let ja = decode_claims(a["access_token"].as_str().unwrap()).jti;
        let jb = decode_claims(b["access_token"].as_str().unwrap()).jti;
        assert_ne!(ja, jb);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn response_never_leaks_password_hash(db: PgPool) {
        seed_user(&db, "alice", "hunter2").await;
        let (_, body) = login(&db, "alice", "hunter2").await;

        assert!(body["user"].get("password_hash").is_none());
        assert!(body.get("password_hash").is_none());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn wrong_password_is_401_without_token(db: PgPool) {
        seed_user(&db, "alice", "hunter2").await;

        let (status, body) = login(&db, "alice", "wrong").await;

        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(body.get("access_token").is_none());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn unknown_user_is_401_without_token(db: PgPool) {
        let (status, body) = login(&db, "nobody", "whatever").await;

        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(body.get("access_token").is_none());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn wrong_password_and_unknown_user_are_indistinguishable(db: PgPool) {
        seed_user(&db, "alice", "hunter2").await;

        let (s1, b1) = login(&db, "alice", "wrong").await;
        let (s2, b2) = login(&db, "nobody", "wrong").await;

        assert_eq!(s1, s2);
        assert_eq!(b1, b2, "error bodies must not reveal which part was wrong");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn username_match_is_exact(db: PgPool) {
        seed_user(&db, "alice", "hunter2").await;

        // Documents current behaviour: lookup is case-sensitive.
        // If you want case-insensitive usernames, change the query and flip this.
        let (status, _) = login(&db, "ALICE", "hunter2").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn sql_injection_in_username_is_inert(db: PgPool) {
        seed_user(&db, "alice", "hunter2").await;

        let (status, _) = login(&db, "' OR '1'='1", "hunter2").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn malformed_body_is_rejected(db: PgPool) {
        let (status, _) = post_json(
            public_app(db),
            "/auth/login",
            json!({ "username": "alice" }),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn database_failure_is_500(db: PgPool) {
        sqlx::query("DROP TABLE users CASCADE").execute(&db).await.unwrap();

        let (status, _) = login(&db, "alice", "hunter2").await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn register_then_login_round_trip(db: PgPool) {
        let (s, reg) = post_json(
            public_app(db.clone()),
            "/auth/register",
            json!({ "username": "carol", "password": "correct horse" }),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);

        let (s, body) = login(&db, "carol", "correct horse").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(body["user"]["id"], reg["id"]);
    }
}

// ---------------------------------------------------------------------------
// me
// ---------------------------------------------------------------------------

mod me_tests {
    use super::*;

    #[tokio::test]
    async fn returns_the_user_from_the_extension() {
        let id = uuid::Uuid::new_v4();
        let user = dto::UserResponse { id, username: "alice".into() };

        let (status, body) = send(me_app(user), Method::GET, "/auth/me", None).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "id": id.to_string(), "username": "alice" }));
    }

    #[tokio::test]
    async fn without_extension_the_handler_fails() {
        // If the auth middleware is missing, axum can't extract the Extension.
        // This guards against accidentally mounting /me outside the protected layer.
        let app = Router::new().route("/auth/me", get(me::it));

        let (status, _) = send(app, Method::GET, "/auth/me", None).await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }
}

// ---------------------------------------------------------------------------
// logout
// ---------------------------------------------------------------------------

mod logout_tests {
    use super::*;

    async fn is_revoked(db: &PgPool, jti: uuid::Uuid) -> bool {
        sqlx::query_scalar!(r#"SELECT COUNT(*) AS "n!" FROM revoked_tokens WHERE jti = $1"#, jti)
            .fetch_one(db)
            .await
            .unwrap()
            > 0
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn revokes_the_token_and_returns_204(db: PgPool) {
        let claims = claims_for(uuid::Uuid::new_v4(), 600);
        let jti = claims.jti;

        let (status, _) = send(
            logout_app(db.clone(), claims),
            Method::POST,
            "/auth/logout",
            None,
        )
        .await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(is_revoked(&db, jti).await);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn stores_the_token_expiry(db: PgPool) {
        let claims = claims_for(uuid::Uuid::new_v4(), 600);
        let (jti, exp) = (claims.jti, claims.exp as f64);

        send(logout_app(db.clone(), claims), Method::POST, "/auth/logout", None).await;

        let stored = sqlx::query_scalar!(
            r#"SELECT EXTRACT(EPOCH FROM expires_at)::float8 AS "e!" FROM revoked_tokens WHERE jti = $1"#,
            jti
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert!((stored - exp).abs() < 1.0, "stored={stored}, exp={exp}");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn is_idempotent(db: PgPool) {
        let claims = claims_for(uuid::Uuid::new_v4(), 600);
        let jti = claims.jti;

        for _ in 0..2 {
            let (status, _) = send(
                logout_app(db.clone(), claims.clone()),
                Method::POST,
                "/auth/logout",
                None,
            )
            .await;
            assert_eq!(status, StatusCode::NO_CONTENT);
        }

        let n = sqlx::query_scalar!(r#"SELECT COUNT(*) AS "n!" FROM revoked_tokens WHERE jti = $1"#, jti)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(n, 1, "ON CONFLICT DO NOTHING should keep a single row");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn only_revokes_the_presented_token(db: PgPool) {
        let user = uuid::Uuid::new_v4();
        let session_a = claims_for(user, 600);
        let session_b = claims_for(user, 600);
        let (jti_a, jti_b) = (session_a.jti, session_b.jti);

        send(logout_app(db.clone(), session_a), Method::POST, "/auth/logout", None).await;

        assert!(is_revoked(&db, jti_a).await);
        assert!(!is_revoked(&db, jti_b).await);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn database_failure_is_500(db: PgPool) {
        sqlx::query("DROP TABLE revoked_tokens").execute(&db).await.unwrap();

        let (status, _) = send(
            logout_app(db, claims_for(uuid::Uuid::new_v4(), 600)),
            Method::POST,
            "/auth/logout",
            None,
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }
}