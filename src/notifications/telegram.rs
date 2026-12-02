use laravel::notification;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::actions;
use crate::http::handlers::{prices, regions, watch_items};
use crate::notifications::{CityDigest, CommodityChange, PriceAlert, WeeklyDigest};
use crate::support::indonesian;
use crate::support::telegram::{escape, fit, link};

/// Sends notifications to a user's linked chat, which is the route: a Telegram chat id.
#[derive(Clone, Copy)]
pub struct Telegram;

/// A message in Telegram's HTML formatting, already escaped.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TelegramMessage {
    pub html: String,
}

#[notification::channel(name = "telegram")]
impl Telegram {
    async fn send(chat_id: i64, message: TelegramMessage) -> laravel::Result<()> {
        actions::telegram::deliver(chat_id, &message.html).await
    }
}

const SOURCE: &str =
    "Sumber: PIHPS Nasional, Bank Indonesia. Harga rata-rata eceran, bisa berbeda dengan harga pemasok Anda.";
const STOP: &str = "Tidak ingin pesan ini lagi? Ketik /stop.";

/// The chat side of a [`PriceAlert`], with the same moves and links as the email.
pub(super) fn price_alert(alert: &PriceAlert) -> laravel::Result<TelegramMessage> {
    let region = &alert.region;
    let header = format!(
        "<b>Harga bergerak di {}</b>\n{}, data {}",
        escape(&region.name),
        escape(&alert.market_type.to_string()),
        indonesian::date(alert.date),
    );

    let mut moves = Vec::new();
    for price_move in &alert.moves {
        let chart = route!(regions::commodities::show, region.id, price_move.commodity.id)?;
        moves.push(format!(
            "• <b>{}</b> {}\n{}",
            escape(&price_move.commodity.name),
            escape(&price_move.summary()),
            link(&chart, "Lihat grafik"),
        ));
    }

    let footer = format!(
        "Atur bahan dan peringatan di {}.\n\n{SOURCE}\n{STOP}",
        link(&route!(watch_items::index)?, "Pantauan"),
    );

    Ok(TelegramMessage {
        html: fit(&header, &moves, &footer),
    })
}

/// The chat side of a [`WeeklyDigest`], one block per city as the email has.
pub(super) fn weekly_digest(digest: &WeeklyDigest) -> laravel::Result<TelegramMessage> {
    let header = "<b>Ringkasan harga pangan minggu ini</b>\nDibanding 5 hari bursa sebelumnya.";
    let cities: Vec<String> = digest.cities.iter().map(city).collect();
    let footer = format!(
        "Atur bahan pantauan dan peringatan di {}.\n\n{SOURCE}\n{STOP}",
        link(&route!(watch_items::index)?, "Pantauan"),
    );

    Ok(TelegramMessage {
        html: fit(header, &cities, &footer),
    })
}

fn city(city: &CityDigest) -> String {
    let watched: Vec<String> = city
        .watched
        .iter()
        .map(|watched| {
            format!(
                "• <b>{}</b> {}",
                escape(&watched.commodity.name),
                escape(&watched.summary())
            )
        })
        .collect();

    format!(
        "<b>{region}</b> (data sampai {date})\n\n\
         <i>Yang makin mahal minggu ini:</i>\n{risers}\n\n\
         <i>Yang lebih murah:</i>\n{fallers}\n\n\
         <i>Bahan yang Anda pantau:</i>\n{watched}\n\n\
         {board}",
        region = escape(&city.region.name),
        date = indonesian::date(city.latest_date),
        risers = ranked(&city.risers, "Belum ada bahan yang naik minggu ini."),
        fallers = ranked(&city.fallers, "Belum ada bahan yang turun minggu ini."),
        watched = watched.join("\n"),
        board = link(
            &prices::board_url(city.region.id),
            &format!("Semua harga di {}", city.region.name)
        ),
    )
}

fn ranked(changes: &[CommodityChange], empty: &str) -> String {
    if changes.is_empty() {
        return empty.to_owned();
    }

    changes
        .iter()
        .zip(1..)
        .map(|(ranked, rank)| {
            format!(
                "{rank}. <b>{}</b> {}",
                escape(&ranked.commodity.name),
                escape(&indonesian::movement(&ranked.change))
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
