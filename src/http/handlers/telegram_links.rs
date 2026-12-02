use laravel::config::Section;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::config::telegram::TelegramBot;
use crate::models::{TelegramLinkToken, User};

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct TelegramSettings {
    #[validate(required)]
    telegram_alerts: bool,
}

/// Issues a one-time link that opens the bot. The bot links the chat it's opened in once it
/// receives `/start <code>`, so the code is shown once, as flash data.
pub async fn store(bot: Section<TelegramBot>, Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    if !bot.is_enabled() {
        return Err(laravel::abort(404));
    }

    let code = TelegramLinkToken::issue(&user).await?;
    let link = bot.start_link(&code).or_abort(404)?;

    inertia::flash("telegram_link", link)?;

    Ok(Redirect::back())
}

pub async fn update(
    bot: Section<TelegramBot>,
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<TelegramSettings>,
) -> laravel::Result<Redirect> {
    if !bot.is_enabled() {
        return Err(laravel::abort(404));
    }

    update!(user { ..input }).await?;

    Ok(Redirect::back().with("status", "Pengaturan Telegram disimpan."))
}

/// Unlinks the user's chat; the bot stops sending to it.
pub async fn destroy(Authenticated(mut user): Authenticated<User>) -> laravel::Result<Redirect> {
    update!(user {
        telegram_chat_id: None::<i64>,
    })
    .await?;

    Ok(Redirect::back().with("status", "Telegram sudah diputus."))
}
