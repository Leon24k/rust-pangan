use std::time::Duration;

use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::actions;
use crate::http::handlers::{settings, watch_items};
use crate::models::{TelegramLinkToken, User};
use crate::services::telegram::{TelegramClient, TelegramError, Update};
use crate::support::telegram::{self as bot, Command};

/// Answers one update that came from the webhook or the poller. Only private chats get answers,
/// so the bot stays quiet if someone adds it to a group.
pub async fn handle(update: Update) -> laravel::Result<()> {
    let Some(message) = update.message else {
        return Ok(());
    };
    let Some(text) = message.text.as_deref() else {
        return Ok(());
    };
    if message.chat.kind != "private" {
        return Ok(());
    }

    let chat_id = message.chat.id;
    let settings = route!(settings::edit)?;

    let reply = match bot::command(text) {
        Command::Start(Some(code)) => match link(chat_id, &code).await? {
            Some(user) => bot::linked(&user.email),
            None => bot::invalid_link(&settings),
        },
        Command::Start(None) | Command::Help => bot::help(&settings),
        Command::Stop => match User::unlink_telegram_chat(chat_id).await? {
            true => bot::unlinked(&settings),
            false => bot::not_linked(&settings),
        },
        Command::Watchlist => match linked_user(chat_id).await? {
            Some(user) => bot::watchlist(&actions::watchlist::priced(&user).await?, &route!(watch_items::index)?),
            None => bot::not_linked(&settings),
        },
    };

    deliver(chat_id, &reply).await
}

/// Sends one message. A chat that blocked the bot gets unlinked, so nothing is sent to it again.
/// A rate limit becomes a `TooManyAttempts` that lasts as long as Telegram's `retry_after`,
/// which makes the queue release the job for that long rather than retry on its own backoff...
pub async fn deliver(chat_id: i64, html: &str) -> laravel::Result<()> {
    let client = match TelegramClient::configured() {
        Ok(client) => client,
        Err(error) => {
            tracing::warn!(chat_id, "Dropped a Telegram message: {error}");
            return Ok(());
        }
    };

    match client.send_message(chat_id, html).await {
        Ok(()) => Ok(()),
        Err(TelegramError::Blocked { description, .. }) => {
            User::unlink_telegram_chat(chat_id).await?;
            tracing::info!(chat_id, "Unlinked a Telegram chat that refuses the bot: {description}");

            Ok(())
        }
        Err(TelegramError::RateLimited { retry_after, .. }) => Err(rate_limited(chat_id, retry_after).await?),
        Err(error) => Err(error.into()),
    }
}

/// Links the chat to the account whose code this is. A chat belongs to one account, so linking
/// it elsewhere moves it.
async fn link(chat_id: i64, code: &str) -> laravel::Result<Option<User>> {
    let linked = db::transaction(async |_| {
        let Some(user_id) = TelegramLinkToken::redeem(code).await? else {
            return Ok(None);
        };

        User::unlink_telegram_chat(chat_id).await?;
        let mut user = User::find_or_fail(user_id).await?;
        update!(user {
            telegram_chat_id: chat_id
        })
        .await?;

        Ok(Some(user))
    })
    .await?;
    if linked.is_some() {
        return Ok(linked);
    }

    // A retried update finds its own code used up, and the chat it linked still counts...
    match TelegramLinkToken::owner(code).await? {
        Some(owner) => Ok(linked_user(chat_id).await?.filter(|user| user.id == owner)),
        None => Ok(None),
    }
}

async fn linked_user(chat_id: i64) -> laravel::Result<Option<User>> {
    User::query().filter(User::telegram_chat_id.eq(chat_id)).first().await
}

async fn rate_limited(chat_id: i64, retry_after: Duration) -> laravel::Result<laravel::Error> {
    let key = format!("telegram:chat:{chat_id}");
    let limit = Limit::per(1, retry_after);

    rate_limit::clear(&key).await?;
    rate_limit::hit(&key, limit).await?;

    Ok(match rate_limit::check(&key, limit).await? {
        Err(too_many) => too_many.into(),
        Ok(_) => TelegramError::RateLimited {
            method: "sendMessage",
            retry_after,
        }
        .into(),
    })
}
