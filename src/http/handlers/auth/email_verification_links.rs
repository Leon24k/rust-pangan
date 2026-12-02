use laravel::auth::{EmailVerification, MustVerifyEmail};
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::http::handlers::watch_items;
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

    verification.send_link(&user).await?;

    Ok(Redirect::back().with("status", "Kami sudah mengirim tautan verifikasi yang baru."))
}
