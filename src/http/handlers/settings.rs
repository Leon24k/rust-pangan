use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct EmailSettings {
    #[validate(required)]
    email_alerts: bool,
    #[validate(required)]
    weekly_digest: bool,
}

/// Which emails the user gets.
pub async fn edit(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render(
        "Settings/Edit",
        props! { "email_alerts" => user.email_alerts, "weekly_digest" => user.weekly_digest },
    )
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<EmailSettings>,
) -> laravel::Result<Redirect> {
    update!(user { ..input }).await?;

    Ok(Redirect::back().with("status", "Pengaturan email disimpan."))
}
