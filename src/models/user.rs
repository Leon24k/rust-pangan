use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, IntoCreate, create, factory, model, update};
use laravel::notification::{Receives, ReceivesMail};
use laravel::time::Timestamp;

use crate::config::telegram::TelegramBot;
use crate::notifications::Telegram;

#[model]
#[derive(Authenticatable, MustVerifyEmail)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[default]
    pub email_alerts: bool,
    #[default]
    pub weekly_digest: bool,
    #[serde(skip)]
    pub telegram_chat_id: Option<i64>,
    #[default]
    pub telegram_alerts: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl User {
    pub fn receives_email_alerts(&self) -> bool {
        self.email_alerts && self.email_verified_at.is_some()
    }

    pub fn receives_email_digest(&self) -> bool {
        self.weekly_digest && self.email_verified_at.is_some()
    }

    /// Alerts and digests both go to a linked chat while the user keeps Telegram on.
    pub fn receives_telegram(&self) -> bool {
        self.telegram_chat_id.is_some()
            && self.telegram_alerts
            && laravel::config().section::<TelegramBot>().is_enabled()
    }

    /// Unlinks the chat from whichever account it belongs to, returning whether one had it.
    pub async fn unlink_telegram_chat(chat_id: i64) -> laravel::Result<bool> {
        let unlinked = update!(User::query().filter(User::telegram_chat_id.eq(chat_id)) {
            telegram_chat_id: None::<i64>,
        })
        .await?;

        Ok(unlinked > 0)
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

impl ReceivesMail for User {
    fn mail_address(&self) -> Option<Address> {
        Some(self.into())
    }
}

impl Receives<Telegram> for User {
    fn route(&self) -> Option<i64> {
        self.telegram_chat_id
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn with_telegram(self, chat_id: i64) -> Self {
        self.state(move |user, _| user.telegram_chat_id(chat_id))
    }
}
