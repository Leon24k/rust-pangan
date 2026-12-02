use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::config::telegram::TelegramBot;
use crate::models::User;

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct EmailSettings {
    #[validate(required)]
    email_alerts: bool,
    #[validate(required)]
    weekly_digest: bool,
}

/// Which emails the user gets, and their Telegram chat while the bot is set up.
pub async fn edit(bot: Section<TelegramBot>, Authenticated(user): Authenticated<User>) -> Page {
    let telegram = bot.is_enabled().then(|| {
        json!({
            "linked": user.telegram_chat_id.is_some(),
            "alerts": user.telegram_alerts,
        })
    });

    inertia::render(
        "Settings/Edit",
        props! {
            "email_alerts" => user.email_alerts,
            "weekly_digest" => user.weekly_digest,
            "telegram" => telegram,
        },
    )
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<EmailSettings>,
) -> laravel::Result<Redirect> {
    update!(user { ..input }).await?;

    Ok(Redirect::back().with("status", "Pengaturan email disimpan."))
}
