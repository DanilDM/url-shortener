use crate::cron::Job;

pub struct RevokedTokenCleanup;

impl Job for RevokedTokenCleanup {
    fn duration() -> std::time::Duration {
        std::time::Duration::from_secs(1800)
    }

    async fn run(state: crate::state::App) {
        if let Err(e) = sqlx::query!("DELETE FROM revoked_tokens WHERE expires_at < now()")
            .execute(&state.db)
            .await
        {
            eprintln!("revoked_tokens cleanup failed: {e}");
        }
    }
} 