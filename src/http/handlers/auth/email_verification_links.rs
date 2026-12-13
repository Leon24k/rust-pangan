use laravel::auth::{EmailVerification, MustVerifyEmail};
use laravel::inertia::{self, props};
use laravel::mail;
use laravel::prelude::*;

use crate::http::handlers::watch_items;
use crate::mail::VerifyEmailAddress;
use crate::models::User;

/// Asks a new user to open the link in their inbox before they can keep a watchlist.
#[laravel::auth::page(verification_notice)]
pub async fn create(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(watch_items::index, ()).into_response();
    }

    inertia::render("auth/VerifyEmail", props! { "email" => &user.email }).into_response()
}

pub async fn store(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(watch_items::index, ()));
    }

    send_link(&user, &verification).await?;

    Ok(Redirect::back().with("status", "Kami sudah mengirim tautan verifikasi yang baru."))
}

/// Queues the verification email with a fresh signed link.
pub async fn send_link(user: &User, verification: &EmailVerification<User>) -> laravel::Result<()> {
    let url = verification.url(user)?;

    mail::to(user)
        .queue(VerifyEmailAddress {
            name: user.name.clone(),
            url,
        })
        .await
}
