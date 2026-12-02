//! What the bot says, without sending anything: commands it understands and the text of each
//! reply, in Telegram's HTML formatting.

use crate::actions::watchlist::WatchedPrice;
use crate::support::indonesian;

/// Telegram refuses a message over 4,096 characters. Tags count here but not there, so text
/// that fits this limit always fits Telegram's...
pub const MAX_CHARS: usize = 4096;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// `/start`, with the code from a `t.me` link when the user came from one.
    Start(Option<String>),
    Stop,
    Watchlist,
    Help,
}

/// Reads `/start abc`, `/start@HargaPanganBot abc`, `/stop`, and `/pantauan`; anything else is
/// a request for help.
pub fn command(text: &str) -> Command {
    let mut words = text.split_whitespace();
    let name = words.next().unwrap_or_default();
    let name = name.split_once('@').map_or(name, |(name, _bot)| name);

    match name {
        "/start" => Command::Start(words.next().map(str::to_owned)),
        "/stop" => Command::Stop,
        "/pantauan" => Command::Watchlist,
        _ => Command::Help,
    }
}

/// Escapes text for Telegram's HTML, inside tags and in attribute values.
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            _ => escaped.push(character),
        }
    }

    escaped
}

/// `<a href="url">text</a>`, escaping both.
pub fn link(url: &str, text: &str) -> String {
    format!("<a href=\"{}\">{}</a>", escape(url), escape(text))
}

/// `siti@example.com` → `s***@example.com`, so a reply in a shared chat doesn't give the
/// address away.
pub fn mask_email(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => {
            let first: String = local.chars().take(1).collect();
            format!("{first}***@{domain}")
        }
        None => "***".to_owned(),
    }
}

/// `header`, then as many `items` as fit within [`MAX_CHARS`] with `footer`, then a line saying
/// how many were left out.
pub fn fit(header: &str, items: &[String], footer: &str) -> String {
    let budget = MAX_CHARS.saturating_sub(header.chars().count() + footer.chars().count() + 100);
    let mut used = 0;
    let mut kept = Vec::new();

    for item in items {
        let length = item.chars().count() + 2;
        if used + length > budget {
            break;
        }
        used += length;
        kept.push(item.as_str());
    }

    let mut text = format!("{header}\n\n{}", kept.join("\n\n"));
    if kept.len() < items.len() {
        text.push_str(&format!("\n\n…dan {} lagi.", items.len() - kept.len()));
    }
    text.push_str(&format!("\n\n{footer}"));

    text
}

pub fn help(settings_url: &str) -> String {
    format!(
        "Halo! Bot ini mengirim peringatan harga pangan dan ringkasan mingguan dari Harga Pangan Watcher.\n\n\
         /pantauan - harga terbaru bahan yang Anda pantau\n\
         /stop - putuskan chat ini dari akun Anda\n\n\
         Untuk menghubungkan akun, buka {} lalu pilih <b>Hubungkan Telegram</b>.",
        link(settings_url, "Pengaturan"),
    )
}

pub fn linked(email: &str) -> String {
    format!(
        "Terhubung dengan akun <b>{}</b>. Peringatan harga dan ringkasan mingguan akan dikirim ke sini.\n\n\
         Ketik /pantauan untuk melihat harga bahan yang Anda pantau, atau /stop untuk berhenti.",
        escape(&mask_email(email)),
    )
}

pub fn invalid_link(settings_url: &str) -> String {
    format!(
        "Tautan ini tidak berlaku lagi. Tautan hanya bisa dipakai sekali dan berlaku 15 menit.\n\n\
         Buat tautan baru di {}.",
        link(settings_url, "Pengaturan"),
    )
}

pub fn unlinked(settings_url: &str) -> String {
    format!(
        "Chat ini sudah diputus dari akun Anda. Kami tidak akan mengirim pesan lagi ke sini.\n\n\
         Hubungkan lagi kapan saja dari {}.",
        link(settings_url, "Pengaturan"),
    )
}

pub fn not_linked(settings_url: &str) -> String {
    format!(
        "Chat ini belum terhubung dengan akun mana pun. Hubungkan dari {}.",
        link(settings_url, "Pengaturan"),
    )
}

/// The user's watched commodities with their latest price and change over the week, grouped
/// by city as the watchlist page shows them.
pub fn watchlist(items: &[WatchedPrice], watchlist_url: &str) -> String {
    let footer = format!(
        "Atur bahan dan peringatan di {}.\nSumber: PIHPS Nasional, Bank Indonesia.",
        link(watchlist_url, "Pantauan"),
    );

    if items.is_empty() {
        return format!("Anda belum memantau bahan apa pun.\n\n{footer}");
    }

    let mut cities: Vec<String> = Vec::new();
    let mut current: Option<i64> = None;

    for item in items {
        let line = watched_line(item);

        match cities.last_mut() {
            Some(city) if current == Some(item.region.id) => {
                city.push('\n');
                city.push_str(&line);
            }
            _ => {
                cities.push(format!("<b>{}</b>\n{line}", escape(&item.region.name)));
                current = Some(item.region.id);
            }
        }
    }

    fit("<b>Bahan yang Anda pantau</b>", &cities, &footer)
}

fn watched_line(item: &WatchedPrice) -> String {
    let name = format!("<b>{}</b>", escape(&item.commodity.name));

    let Some(latest) = &item.latest else {
        return format!("• {name}: belum ada harga");
    };

    let price = format!(
        "{}/{} ({})",
        indonesian::rupiah(latest.price_rupiah),
        escape(&item.commodity.unit),
        indonesian::date(latest.date),
    );

    match &item.weekly_change {
        Some(change) => format!("• {name}: {price}, seminggu {}", escape(&indonesian::movement(change))),
        None => format!("• {name}: {price}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_ignore_the_bot_name_and_extra_words() {
        assert_eq!(command("/start abc123"), Command::Start(Some("abc123".to_owned())));
        assert_eq!(
            command("/start@HargaPanganBot abc123"),
            Command::Start(Some("abc123".to_owned()))
        );
        assert_eq!(command("/start"), Command::Start(None));
        assert_eq!(command("/stop"), Command::Stop);
        assert_eq!(command("/pantauan sekarang"), Command::Watchlist);
        assert_eq!(command("berapa harga cabai?"), Command::Help);
    }

    #[test]
    fn escaping_covers_text_and_attributes() {
        assert_eq!(escape("Tom & <Jerry> \"x\""), "Tom &amp; &lt;Jerry&gt; &quot;x&quot;");
        assert_eq!(
            link("https://x.test/?a=1&b=2", "<grafik>"),
            "<a href=\"https://x.test/?a=1&amp;b=2\">&lt;grafik&gt;</a>"
        );
    }

    #[test]
    fn emails_show_only_their_first_letter_and_domain() {
        assert_eq!(mask_email("siti@example.com"), "s***@example.com");
        assert_eq!(mask_email("broken"), "***");
    }

    #[test]
    fn long_lists_are_cut_to_fit_one_message() {
        let items: Vec<String> = (0..100).map(|index| format!("{index}: {}", "x".repeat(100))).collect();

        let text = fit("Header", &items, "Footer");

        assert!(text.chars().count() <= MAX_CHARS);
        assert!(text.contains("…dan "));
        assert!(text.ends_with("Footer"));
    }
}
