use chrono::{DateTime, Utc};
use uuid::Uuid;

pub struct CachedLink {
    pub id: Uuid,
    pub target: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_used: DateTime<Utc>,
    pub unrecorded_clicks: usize,
}