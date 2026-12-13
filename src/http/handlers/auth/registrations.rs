use laravel::auth::{Auth, EmailVerification};
use laravel::hash::Password;
use laravel::inertia::{self, Page};
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::auth::email_verification_links;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Registration {
    #[validate(
        required.message("Isi nama Anda."),
        max_length(255).message("Nama paling panjang :max karakter.")
    )]
    name: String,
    #[transform(lowercase)]
    #[validate(
        required.message("Isi alamat email Anda."),
        email.message("Alamat email ini tidak valid."),
        max_length(255).message("Alamat email paling panjang :max karakter."),
        unique(User::email).message("Email ini sudah terdaftar. Silakan masuk.")
    )]
    email: String,
    #[validate(
        required.message("Isi kata sandi."),
        password.message("Kata sandi minimal 8 karakter."),
        confirmed.message("Kedua kata sandi tidak sama.")
    )]
    password: Password,
}

pub async fn create() -> Page {
    inertia::render("auth/Register", ())
}

pub async fn store(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<Registration>,
) -> laravel::Result<Redirect> {
    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    auth.login(&user).await?;
    email_verification_links::send_link(&user, &verification).await?;

    Ok(redirect!(email_verification_links::create))
}
