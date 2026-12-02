use laravel::db;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::User;

/// A one-time code that links the Telegram chat it arrives from to its user. The code itself
/// lives only in the `t.me` link the user opens; this row keeps its SHA-256.
#[model]
pub struct TelegramLinkToken {
    pub id: i64,
    pub user_id: i64,
    pub token_hash: String,
    pub expires_at: Timestamp,
    pub used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TelegramLinkToken {
    /// Issues a new code for the user, replacing any earlier one, and returns it. Telegram's
    /// `start` parameter takes up to 64 letters, digits, `_` and `-`.
    pub async fn issue(user: &User) -> laravel::Result<String> {
        let code = str::random(40);

        TelegramLinkToken::query()
            .filter(TelegramLinkToken::user_id.eq(user.id))
            .delete()
            .await?;
        create!(TelegramLinkToken {
            user_id: user.id,
            token_hash: hash(&code),
            expires_at: laravel::now() + 15.minutes(),
        })
        .await?;

        Ok(code)
    }

    /// Uses up the code if it's unused and unexpired, returning its user's id.
    pub async fn redeem(code: &str) -> laravel::Result<Option<i64>> {
        let (token_hash, now) = (hash(code), laravel::now().timestamp());

        db::query!(
            "UPDATE telegram_link_tokens SET used_at = {now}, updated_at = {now}
             WHERE token_hash = {token_hash} AND used_at IS NULL AND expires_at > {now}
             RETURNING user_id"
        )
        .update_returning_as::<i64>()
        .await
    }

    /// The user the code was issued to, used up or not.
    pub async fn owner(code: &str) -> laravel::Result<Option<i64>> {
        let token = TelegramLinkToken::query()
            .filter(TelegramLinkToken::token_hash.eq(hash(code)))
            .first()
            .await?;

        Ok(token.map(|token| token.user_id))
    }
}

fn hash(code: &str) -> String {
    hex::encode(Sha256::digest(code.as_bytes()))
}
