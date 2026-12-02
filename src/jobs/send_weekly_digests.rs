use laravel::queue::{Queueable, job};

use crate::actions;

/// Queues this week's digest for every user who wants one.
#[derive(Queueable)]
pub struct SendWeeklyDigests;

#[job(timeout = 1.hours())]
impl SendWeeklyDigests {
    async fn handle(self) -> laravel::Result<()> {
        let queued = actions::digests::send_weekly(None).await?;

        tracing::info!(queued, "Queued the weekly digests");

        Ok(())
    }
}
