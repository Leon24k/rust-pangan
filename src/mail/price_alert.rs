use laravel::mail::{Mailable, Message};
use laravel::prelude::*;
use laravel::url;

use crate::http::handlers::unsubscribes::{self, EmailList};
use crate::http::handlers::{regions, watch_items};
use crate::models::User;
use crate::notifications::{PriceAlert, PriceMove};
use crate::support::indonesian;

/// The email side of a [`PriceAlert`], as plain text so it reads the same in every mail app.
pub struct PriceAlertEmail {
    pub user: User,
    pub alert: PriceAlert,
}

impl Mailable for PriceAlertEmail {
    fn build(&self) -> laravel::Result<Message> {
        let region = &self.alert.region;
        let unsubscribe = url::signed_route(unsubscribes::create, (self.user.id, EmailList::Alerts))?;

        let mut moves = Vec::new();
        for price_move in &self.alert.moves {
            let chart = route!(regions::commodities::show, region.id, price_move.commodity.id)?;
            moves.push(format!("- {}\n  Lihat grafik: {chart}", sentence(price_move)));
        }

        let text = format!(
            "Halo {name},\n\n\
             Harga bergerak di {region} ({market}), data {date}:\n\n\
             {moves}\n\n\
             Atur bahan dan peringatan Anda di {pantauan}\n\n\
             Sumber: PIHPS Nasional, Bank Indonesia. Harga rata-rata eceran, bisa berbeda dengan harga pemasok Anda.\n\n\
             Tidak ingin menerima peringatan harga lewat email? Berhenti di sini: {unsubscribe}\n",
            name = self.user.name,
            region = region.name,
            market = self.alert.market_type,
            date = indonesian::date(self.alert.date),
            moves = moves.join("\n"),
            pantauan = route!(watch_items::index)?,
        );

        Ok(Message::new()
            .subject(format!("Harga bergerak di {}", region.name))
            .header("List-Unsubscribe", format!("<{unsubscribe}>"))
            .header("List-Unsubscribe-Post", "List-Unsubscribe=One-Click")
            .text(text))
    }
}

/// `Cabai Rawit Merah naik 18% dalam 5 hari pasar, Rp63.500 -> Rp74.900`.
fn sentence(price_move: &PriceMove) -> String {
    format!("{} {}", price_move.commodity.name, price_move.summary())
}
