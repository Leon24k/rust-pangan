use laravel::auth::Passwords;
use laravel::inertia::{self, Page};
use laravel::mail;
use laravel::prelude::*;

use crate::http::handlers::auth::password_resets;
use crate::mail::ResetPasswordLink;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(
        required.message("Isi alamat email Anda."),
        email.message("Alamat email ini tidak valid.")
    )]
    email: String,
}

pub async fn create() -> Page {
    inertia::render("auth/ForgotPassword", ())
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ForgotPassword>) -> laravel::Result<Redirect> {
    passwords
        .send_reset_link_with(&form.email, async |user, token| {
            let url = route!(password_resets::create, token = &token, email = &form.email)?;

            mail::to(&user)
                .queue(ResetPasswordLink {
                    name: user.name.clone(),
                    url,
                })
                .await
        })
        .await?;

    Ok(Redirect::back().with(
        "status",
        "Jika email itu terdaftar, kami sudah mengirim tautan untuk mengatur ulang kata sandi.",
    ))
}
