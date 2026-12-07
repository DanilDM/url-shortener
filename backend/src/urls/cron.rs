use std::collections::HashMap;

use uuid::Uuid;

use crate::cron::Job;

pub struct LinksCacheCleanup;

impl Job for LinksCacheCleanup {
    fn duration() -> std::time::Duration {
        std::time::Duration::from_secs(300)
    }

    async fn run(state: crate::state::App) {
        let pending: Vec<(Uuid, i64)> = { // this scope is so that i am sure we drop the blocking lock before db await
            let mut map = state.links_cache.lock().unwrap();
            map.values_mut()
                .filter(|l| l.unrecorded_clicks > 0)
                .map(|l| (l.id, std::mem::replace(&mut l.unrecorded_clicks, 0) as i64))
                .collect()
        };

        if !pending.is_empty() {
            let (ids, counts): (Vec<Uuid>, Vec<i64>) = pending.iter().cloned().unzip();

            let res = sqlx::query!(
                r#"
                    UPDATE short_links
                    SET click_count = click_count + v.n
                    FROM UNNEST($1::uuid[], $2::bigint[]) AS v(id, n)
                    WHERE short_links.id = v.id
                "#,
                &ids,
                &counts
            )
            .execute(&state.db)
            .await;

            if let Err(e) = res {
                eprintln!("link click flush failed: {e}");

                // put the counts back so nothing is lost
                let by_id: HashMap<Uuid, i64> = pending.into_iter().collect();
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