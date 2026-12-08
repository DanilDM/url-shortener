use std::{collections::HashMap, sync::{Arc, Mutex}};

#[derive(Clone)]
pub struct App {
    pub db: sqlx::PgPool,
    pub jwt_secret: Arc<str>,
    pub links_cache: Arc<Mutex<HashMap<String, crate::urls::state::CachedLink>>>
}