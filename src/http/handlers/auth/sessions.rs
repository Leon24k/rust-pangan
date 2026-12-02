use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::watch_items;
use crate::models::User;

/// The session key where `Authenticate` keeps the page a guest wanted, for `Redirect::intended`.
const INTENDED: &str = "url.intended";

#[laravel::query]
pub struct LoginLink {
    /// The page to return to after logging in, such as the price board a guest wanted to watch from.
    kembali: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(
        required.message("Isi alamat email Anda."),
        email.message("Alamat email ini tidak valid.")
    )]
    email: String,
    #[validate(required.message("Isi kata sandi."))]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create(session: Session, Query(link): Query<LoginLink>) -> Page {
    if let Some(page) = link.kembali.filter(|page| is_local(page)) {
        session.put(INTENDED, page);
    }

    inertia::render("auth/Login", ())
}

pub async fn store(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());

    if let Err(throttled) = rate_limit::check(&key, limit).await? {
        let seconds = throttled.retry_after().as_secs().max(1);
        invalid!(email => format!("Terlalu banyak percobaan. Coba lagi dalam {seconds} detik."));
    }

    let Some(user) = auth.validate(&login.email, &login.password).await? else {
        rate_limit::hit(&key, limit).await?;
        invalid!(email => "Email atau kata sandi salah.");
    };

    rate_limit::clear(&key).await?;
    auth.login(&user).remember(login.remember).await?;

    Ok(Redirect::intended(watch_items::index, ()))
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/"))
}

/// A path on this site, so the login link can't send users to another one...
fn is_local(page: &str) -> bool {
    page.starts_with('/') && !page.starts_with("//") && !page.contains('\\')
}
