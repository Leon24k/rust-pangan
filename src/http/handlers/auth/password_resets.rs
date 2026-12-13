use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::auth::{password_reset_links, sessions};
use crate::models::User;

const EXPIRED: &str = "Tautan atur ulang itu sudah kedaluwarsa atau tidak valid. Minta tautan baru.";

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(
        required.message("Isi alamat email Anda."),
        email.message("Alamat email ini tidak valid.")
    )]
    email: String,
    #[validate(
        required.message("Isi kata sandi baru."),
        password.message("Kata sandi minimal 8 karakter."),
        confirmed.message("Kedua kata sandi tidak sama.")
    )]
    password: Password,
}

#[laravel::auth::page(reset_password)]
pub async fn create(
    passwords: Passwords<User>,
    Params(token): Params<String>,
    Query(ResetLink { email }): Query<ResetLink>,
) -> laravel::Result<Response> {
    if passwords.validate(&email, &token).await?.is_none() {
        return Ok(redirect!(password_reset_links::create)
            .with("status", EXPIRED)
            .into_response());
    }

    Ok(inertia::render("auth/ResetPassword", props! { token, email }).into_response())
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    // `reset` rejects a stale token too, but in English...
    if passwords.validate(&form.email, &form.token).await?.is_none() {
        invalid!(email => EXPIRED);
    }

    passwords.reset(&form.email, &form.token, &form.password).await?;

    Ok(redirect!(sessions::create).with("status", "Kata sandi Anda sudah diganti. Silakan masuk."))
}
