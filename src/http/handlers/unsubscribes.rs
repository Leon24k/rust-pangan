use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::url::RouteParam;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// The emails a user can stop from a link in one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EmailList {
    #[serde(rename = "peringatan")]
    Alerts,
    #[serde(rename = "ringkasan")]
    Digest,
}

impl RouteParam for EmailList {
    fn to_route_param(&self) -> String {
        match self {
            Self::Alerts => "peringatan",
            Self::Digest => "ringkasan",
        }
        .to_owned()
    }
}

#[derive(Deserialize)]
pub struct UnsubscribeParams {
    list: EmailList,
}

/// Asks before turning the emails off, because mail scanners open every link in an email.
pub async fn create(Params(params): Params<UnsubscribeParams>, request: Request) -> Page {
    inertia::render(
        "Unsubscribes/Create",
        props! { "list" => params.list, "action" => request.uri().to_string() },
    )
}

/// Turns one kind of email off. The signature is the only proof needed, so the confirm button and
/// a mail app's RFC 8058 one-click POST both work without logging in or a CSRF token.
pub async fn store(mut user: User, Params(params): Params<UnsubscribeParams>) -> laravel::Result<Page> {
    match params.list {
        EmailList::Alerts => update!(user { email_alerts: false }).await?,
        EmailList::Digest => update!(user { weekly_digest: false }).await?,
    }

    Ok(inertia::render("Unsubscribes/Show", props! { "list" => params.list }))
}
