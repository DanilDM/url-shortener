pub fn run_all(state: crate::state::App) {
    crate::auth::cron::RevokedTokenCleanup::spawn(state.clone());
    crate::urls::cron::LinksCacheCleanup::spawn(state.clone());
}

pub trait Job {
    fn spawn(state: crate::state::App) {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Self::duration());
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

            loop {
                interval.tick().await;
                Self::run(state.clone()).await;
            }
        });
    }

    fn duration() -> std::time::Duration;
    fn run(state: crate::state::App) -> impl Future<Output = ()> + Send;
}