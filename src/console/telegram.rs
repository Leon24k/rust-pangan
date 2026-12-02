use std::time::Duration;

use laravel::cache;
use laravel::config::Section;
use laravel::console::{Console, command};
use laravel::prelude::*;
use laravel::task;

use crate::config::telegram::TelegramBot;
use crate::http::handlers::telegram_webhooks;
use crate::jobs::HandleTelegramUpdate;
use crate::services::telegram::{TelegramClient, TelegramError};

/// Where the poller keeps the next update to ask for, so a restart doesn't answer updates twice.
const OFFSET_KEY: &str = "telegram:update-offset";
const POLL_WAIT: Duration = Duration::from_secs(50);

/// Fetch the bot's messages by long polling and queue the answers, for servers without a public
/// HTTPS webhook and for local development.
#[command("telegram:poll", long_running)]
async fn poll(console: &mut Console) -> laravel::Result<u8> {
    let client = match TelegramClient::configured() {
        Ok(client) => client,
        Err(error) => {
            console.error(error.to_string());
            return Ok(1);
        }
    };
    let shutdown = console.trap_shutdown()?;

    console.info("Waiting for Telegram messages. Stop with Ctrl+C.");

    while !shutdown.is_requested() {
        let offset: Option<i64> = cache::get(OFFSET_KEY).await?;
        let updates = task::select! {
            updates = client.get_updates(offset, POLL_WAIT) => updates,
            () = shutdown.wait() => break,
        };

        match updates {
            Ok(updates) => {
                for update in updates {
                    let next = update.update_id + 1;
                    HandleTelegramUpdate { update }.dispatch().await?;
                    cache::put(OFFSET_KEY, next, 7.days()).await?;
                }
            }
            Err(TelegramError::Api { status: 409, .. }) => {
                console
                    .error("Telegram sends this bot's updates to a webhook. Run `telegram:webhook --delete` to poll.");
                return Ok(1);
            }
            Err(TelegramError::Api { status: 401 | 404, .. }) => {
                console.error("Telegram doesn't know TELEGRAM_BOT_TOKEN. Check it with @BotFather.");
                return Ok(1);
            }
            Err(TelegramError::RateLimited { retry_after, .. }) => task::sleep(retry_after).await,
            Err(error) => {
                tracing::warn!("Couldn't fetch Telegram updates, trying again shortly: {error}");
                task::sleep(5.seconds()).await;
            }
        }
    }

    Ok(0)
}

/// Point Telegram at this app's webhook, or remove the webhook to poll instead.
#[command("telegram:webhook")]
async fn webhook(
    /// Send updates to `APP_URL/telegram/webhook` with TELEGRAM_WEBHOOK_SECRET.
    #[arg(long)]
    set: bool,
    /// Stop sending updates to the webhook, so `telegram:poll` can fetch them.
    #[arg(long)]
    delete: bool,
    bot: Section<TelegramBot>,
    console: &mut Console,
) -> laravel::Result<u8> {
    if set == delete {
        console.error("Pass either --set or --delete.");
        return Ok(2);
    }
    let client = match TelegramClient::configured() {
        Ok(client) => client,
        Err(error) => {
            console.error(error.to_string());
            return Ok(1);
        }
    };

    if delete {
        client.delete_webhook().await?;
        console.success("Removed the webhook. Run `telegram:poll` to fetch messages.");
        return Ok(0);
    }

    let Some(secret) = bot.webhook_secret() else {
        console.error("Set TELEGRAM_WEBHOOK_SECRET first, so the webhook can tell Telegram's calls apart.");
        return Ok(1);
    };
    let url = route!(telegram_webhooks::store)?;
    if !url.starts_with("https://") {
        console.error(format!("Telegram only calls HTTPS webhooks, and APP_URL gives {url}."));
        return Ok(1);
    }

    client.set_webhook(&url, secret).await?;
    console.success(format!("Telegram now sends updates to {url}."));

    Ok(0)
}
