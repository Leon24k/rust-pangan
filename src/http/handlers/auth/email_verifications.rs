use laravel::auth::{EmailVerification, InvalidVerificationLink};
use laravel::prelude::*;
use laravel::url::InvalidSignature;

use crate::http::handlers::auth::email_verification_links;
use crate::http::handlers::watch_items;
use crate::models::User;

/// Opens the signed link from the verification email, which arrives as a `GET`.
#[laravel::auth::page(verify_email)]
pub async fn store(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if let Err(error) = verification.verify().await {
        if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() {
            return Ok(redirect!(email_verification_links::create).with(
                "status",
                "Tautan verifikasi itu sudah kedaluwarsa atau tidak valid. Minta tautan baru di bawah.",
            ));
        }

        return Err(error);
    }

    Ok(Redirect::intended(watch_items::index, ()).with("status", "Email Anda sudah terverifikasi."))
}
