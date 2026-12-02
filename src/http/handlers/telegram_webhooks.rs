use laravel::config::Section;
use laravel::prelude::*;
use subtle::ConstantTimeEq;

use crate::config::telegram::TelegramBot;
use crate::jobs::HandleTelegramUpdate;
use crate::services::telegram::Update;

/// Takes an update Telegram pushes and queues the answer, so Telegram gets its `200` right away
/// and doesn't send the update again. Telegram proves itself with the secret it was given in
/// `setWebhook`, not with a CSRF token.
pub async fn store(bot: Section<TelegramBot>, request: Request) -> laravel::Result<StatusCode> {
    if !bot.is_enabled() {
        return Err(laravel::abort(404));
    }
    if !is_from_telegram(bot.webhook_secret(), request.header("x-telegram-bot-api-secret-token")) {
        return Err(laravel::abort(401));
    }

    match serde_json::from_slice::<Update>(request.content().map_or(&[][..], |body| body)) {
        Ok(update) => {
            HandleTelegramUpdate { update }.dispatch().await?;
        }
        Err(error) => tracing::warn!("Ignored a Telegram webhook body that isn't an update: {error}"),
    }

    Ok(StatusCode::OK)
}

/// Without a secret configured, nothing can prove it's Telegram, so every call is refused.
fn is_from_telegram(secret: Option<&str>, given: Option<&str>) -> bool {
    match (secret, given) {
        (Some(secret), Some(given)) => bool::from(secret.as_bytes().ct_eq(given.as_bytes())),
        _ => false,
    }
}
