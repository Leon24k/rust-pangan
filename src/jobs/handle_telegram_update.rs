use laravel::queue::{Queueable, job};

use crate::actions;
use crate::services::telegram::Update;

/// Answers one message the bot received, off the webhook's request.
#[derive(Queueable)]
pub struct HandleTelegramUpdate {
    pub update: Update,
}

#[job(name = "telegram.update", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl HandleTelegramUpdate {
    async fn handle(self) -> laravel::Result<()> {
        actions::telegram::handle(self.update).await
    }
}
