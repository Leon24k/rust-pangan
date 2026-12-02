use std::time::Duration;

use laravel::http::client::{self, Response};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::telegram::TelegramBot;

const API_URL: &str = "https://api.telegram.org";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// The few Bot API methods the bot uses. The token sits in every request's path, where the HTTP
/// client's own error messages would print it, so failures come back as [`TelegramError`]s that
/// never include the URL...
pub struct TelegramClient {
    token: String,
}

#[derive(Debug, thiserror::Error)]
pub enum TelegramError {
    #[error("Telegram isn't set up: set TELEGRAM_BOT_TOKEN and TELEGRAM_BOT_USERNAME")]
    NotConfigured,
    /// The user blocked the bot or deleted their account, so the chat can't get messages anymore.
    #[error("Telegram refused `{method}` for the chat: {description}")]
    Blocked { method: &'static str, description: String },
    #[error("Telegram rate limited `{method}` for {} seconds", retry_after.as_secs())]
    RateLimited {
        method: &'static str,
        retry_after: Duration,
    },
    #[error("Telegram answered `{method}` with {status}: {description}")]
    Api {
        method: &'static str,
        status: u16,
        description: String,
    },
    #[error("couldn't reach Telegram for `{method}`: {reason}")]
    Unreachable { method: &'static str, reason: String },
}

/// One incoming update, keeping only what the bot reads.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Update {
    pub update_id: i64,
    pub message: Option<IncomingMessage>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IncomingMessage {
    pub chat: Chat,
    pub text: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chat {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Deserialize)]
struct Envelope<T> {
    ok: bool,
    result: Option<T>,
    description: Option<String>,
    parameters: Option<ErrorParameters>,
}

#[derive(Deserialize)]
struct ErrorParameters {
    retry_after: Option<u64>,
}

impl TelegramClient {
    pub fn configured() -> Result<Self, TelegramError> {
        let config = laravel::config();
        let config = config.section::<TelegramBot>();

        match (config.is_enabled(), config.token()) {
            (true, Some(token)) => Ok(Self {
                token: token.to_owned(),
            }),
            _ => Err(TelegramError::NotConfigured),
        }
    }

    /// Sends `html` with Telegram's HTML formatting, so its text must already be escaped.
    pub async fn send_message(&self, chat_id: i64, html: &str) -> Result<(), TelegramError> {
        let body = json!({
            "chat_id": chat_id,
            "text": html,
            "parse_mode": "HTML",
            "link_preview_options": { "is_disabled": true },
        });

        self.call::<Value>("sendMessage", body, REQUEST_TIMEOUT).await?;

        Ok(())
    }

    /// Waits up to `wait` for updates after `offset`. Asking with an offset also tells Telegram
    /// that every earlier update was handled.
    pub async fn get_updates(&self, offset: Option<i64>, wait: Duration) -> Result<Vec<Update>, TelegramError> {
        let mut body = json!({
            "timeout": wait.as_secs(),
            "allowed_updates": ["message"],
        });
        if let Some(offset) = offset {
            body["offset"] = offset.into();
        }

        self.call("getUpdates", body, wait + REQUEST_TIMEOUT).await
    }

    pub async fn set_webhook(&self, url: &str, secret: &str) -> Result<(), TelegramError> {
        let body = json!({
            "url": url,
            "secret_token": secret,
            "allowed_updates": ["message"],
        });

        self.call::<bool>("setWebhook", body, REQUEST_TIMEOUT).await?;

        Ok(())
    }

    pub async fn delete_webhook(&self) -> Result<(), TelegramError> {
        self.call::<bool>("deleteWebhook", json!({}), REQUEST_TIMEOUT).await?;

        Ok(())
    }

    async fn call<T: DeserializeOwned>(
        &self,
        method: &'static str,
        body: Value,
        timeout: Duration,
    ) -> Result<T, TelegramError> {
        let response = client::post(format!("{API_URL}/bot{}/{method}", self.token))
            .json(body)
            .timeout(timeout)
            .await
            .map_err(|error| TelegramError::Unreachable {
                method,
                reason: self.redact(&error.to_string()),
            })?;

        self.result(method, &response)
    }

    fn result<T: DeserializeOwned>(&self, method: &'static str, response: &Response) -> Result<T, TelegramError> {
        let status = response.status().as_u16();
        let envelope = response.json::<Envelope<T>>().ok();

        if let Some(Envelope {
            ok: true,
            result: Some(result),
            ..
        }) = envelope
        {
            return Ok(result);
        }

        let (description, retry_after) = match envelope {
            Some(envelope) => (
                envelope.description.unwrap_or_default(),
                envelope.parameters.and_then(|parameters| parameters.retry_after),
            ),
            None => (format!("an unreadable reply: {}", self.redact(&response.text())), None),
        };

        Err(match status {
            403 => TelegramError::Blocked { method, description },
            429 => TelegramError::RateLimited {
                method,
                retry_after: Duration::from_secs(retry_after.unwrap_or(1).max(1)),
            },
            _ => TelegramError::Api {
                method,
                status,
                description,
            },
        })
    }

    fn redact(&self, text: &str) -> String {
        text.replace(&self.token, "[token]")
    }
}
