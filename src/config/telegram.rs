use laravel::config::Section;

/// The Telegram bot that sends alerts and digests to linked chats. Telegram stays off, with no
/// settings button and no messages, until both the token and the username are set.
///
/// No `Debug`, so the token can't end up in a log line...
#[derive(Clone, Section)]
pub struct TelegramBot {
    /// The token @BotFather gave the bot.
    #[env("TELEGRAM_BOT_TOKEN")]
    pub bot_token: Option<String>,

    /// The bot's username without the `@`, for `t.me` links.
    #[env("TELEGRAM_BOT_USERNAME")]
    pub bot_username: Option<String>,

    /// What Telegram must send in `X-Telegram-Bot-Api-Secret-Token` on every webhook call.
    #[env("TELEGRAM_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,
}

impl TelegramBot {
    pub fn is_enabled(&self) -> bool {
        self.token().is_some() && self.username().is_some()
    }

    pub fn token(&self) -> Option<&str> {
        present(self.bot_token.as_deref())
    }

    pub fn username(&self) -> Option<&str> {
        present(self.bot_username.as_deref()).map(|username| username.trim_start_matches('@'))
    }

    /// The `t.me` link that opens the bot and sends it `/start <code>`.
    pub fn start_link(&self, code: &str) -> Option<String> {
        Some(format!("https://t.me/{}?start={code}", self.username()?))
    }

    pub fn webhook_secret(&self) -> Option<&str> {
        present(self.webhook_secret.as_deref())
    }
}

fn present(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}
