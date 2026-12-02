use laravel::mail::{Mailable, Message};
use laravel::prelude::*;
use laravel::url;

use crate::http::handlers::unsubscribes::{self, EmailList};
use crate::http::handlers::{prices, watch_items};
use crate::models::User;
use crate::notifications::{CityDigest, CommodityChange, WatchedChange, WeeklyDigest};
use crate::support::indonesian;
use crate::support::prices::Change;

/// The email side of a [`WeeklyDigest`], in plain text like the price alerts.
pub struct WeeklyDigestEmail {
    pub user: User,
    pub digest: WeeklyDigest,
}

impl Mailable for WeeklyDigestEmail {
    fn build(&self) -> laravel::Result<Message> {
        let unsubscribe = url::signed_route(unsubscribes::store, (self.user.id, EmailList::Digest))?;

        let mut cities = Vec::new();
        for city in &self.digest.cities {
            cities.push(section(city)?);
        }

        let text = format!(
            "Halo {name},\n\n\
             Ini ringkasan harga pangan minggu ini, dibanding 5 hari bursa sebelumnya.\n\n\
             {cities}\n\n\
             Atur bahan pantauan dan peringatan Anda di {pantauan}\n\n\
             Sumber: PIHPS Nasional, Bank Indonesia. Harga rata-rata eceran pasar tradisional, bisa berbeda dengan harga pemasok Anda.\n\n\
             Tidak ingin menerima ringkasan mingguan? Berhenti di sini: {unsubscribe}\n",
            name = self.user.name,
            cities = cities.join("\n\n"),
            pantauan = route!(watch_items::index)?,
        );

        Ok(Message::new()
            .subject("Ringkasan harga pangan minggu ini")
            .header("List-Unsubscribe", format!("<{unsubscribe}>"))
            .text(text))
    }
}

fn section(city: &CityDigest) -> laravel::Result<String> {
    let risers = ranked(&city.risers, "Belum ada bahan yang naik minggu ini.");
    let fallers = ranked(&city.fallers, "Belum ada bahan yang turun minggu ini.");
    let watched: Vec<String> = city.watched.iter().map(watched_line).collect();

    Ok(format!(
        "== {region} (data sampai {date}) ==\n\n\
         Yang makin mahal minggu ini:\n{risers}\n\n\
         Yang lebih murah:\n{fallers}\n\n\
         Bahan yang Anda pantau:\n{watched}\n\n\
         Semua harga di {region}: {board}",
        region = city.region.name,
        date = indonesian::date(city.latest_date),
        watched = watched.join("\n"),
        board = route!(prices::index, region = city.region.id)?,
    ))
}

fn ranked(changes: &[CommodityChange], empty: &str) -> String {
    if changes.is_empty() {
        return empty.to_owned();
    }

    changes
        .iter()
        .zip(1..)
        .map(|(ranked, rank)| format!("{rank}. {} {}", ranked.commodity.name, movement(&ranked.change)))
        .collect::<Vec<_>>()
        .join("\n")
}

fn watched_line(watched: &WatchedChange) -> String {
    match (watched.change, watched.latest_price) {
        (Some(change), _) => format!("- {} {}", watched.commodity.name, movement(&change)),
        (None, Some(price)) => format!(
            "- {} {} (belum cukup data untuk dibandingkan)",
            watched.commodity.name,
            indonesian::rupiah(price)
        ),
        (None, None) => format!("- {} belum ada harga minggu ini", watched.commodity.name),
    }
}

/// `naik 18%, Rp63.500 -> Rp74.900`, or `tetap Rp15.050`.
fn movement(change: &Change) -> String {
    let verb = match change.to.cmp(&change.from) {
        std::cmp::Ordering::Greater => "naik",
        std::cmp::Ordering::Less => "turun",
        std::cmp::Ordering::Equal => return format!("tetap {}", indonesian::rupiah(change.to)),
    };

    format!(
        "{verb} {}, {} -> {}",
        indonesian::percent(change.pct),
        indonesian::rupiah(change.from),
        indonesian::rupiah(change.to)
    )
}
