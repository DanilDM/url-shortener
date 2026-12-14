use std::collections::HashMap;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::cron::Job;

pub struct LinksCacheCleanup;

impl Job for LinksCacheCleanup {
    fn duration() -> std::time::Duration {
        std::time::Duration::from_secs(300)
    }

    async fn run(state: crate::state::App) {
        let pending: Vec<(Uuid, i64, DateTime<Utc>)> = { // this scope is so that i am sure we drop the blocking lock before db await
            let mut map = state.links_cache.lock().unwrap();
            map.values_mut()
                .filter(|l| l.unrecorded_clicks > 0)
                .map(|l| (l.id, std::mem::replace(&mut l.unrecorded_clicks, 0) as i64, l.last_used))
                .collect()
        };

        if !pending.is_empty() {
            let ids: Vec<Uuid> = pending.iter().map(|(id, _, _)| *id).collect();

            let counts: Vec<i64> = pending.iter().map(|(_, count, _)| *count).collect();

            let last_useds: Vec<DateTime<Utc>> =
                pending.iter().map(|(_, _, last_used)| *last_used).collect();

            let res = sqlx::query!(
                r#"
                    UPDATE short_links
                    SET click_count = click_count + v.n,
                        last_clicked_at = GREATEST(last_clicked_at, v.t)
                    FROM UNNEST($1::uuid[], $2::bigint[], $3::timestamptz[]) AS v(id, n, t)
                    WHERE short_links.id = v.id
                "#,
                &ids,
                &counts,
                &last_useds,
            )
            .execute(&state.db)
            .await;

            if let Err(e) = res {
                eprintln!("link click flush failed: {e}");

                // put the counts back so nothing is lost
                let by_id: HashMap<Uuid, i64> = pending.into_iter().map(|(id, count, _last_used)| (id, count)).collect();
                let mut map = state.links_cache.lock().unwrap();
                for link in map.values_mut() {
                    if let Some(n) = by_id.get(&link.id) {
                        link.unrecorded_clicks += *n as usize;
                    }
                }
                return;
            }
        }

        let cutoff = chrono::Utc::now() - chrono::Duration::minutes(30);
        state
            .links_cache
            .lock()
            .unwrap()
            .retain(|_, l| l.last_used >= cutoff || l.unrecorded_clicks > 0);
    }
} 