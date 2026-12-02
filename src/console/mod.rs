mod alerts_evaluate;
mod digest_send;
mod inspire;
mod pihps_sync;
mod prices_backfill;
mod prices_import;
mod prices_reparse;
mod telegram;

use laravel::schedule::{self, Schedule, Weekday};

use crate::jobs::{ImportDailyPrices, SendWeeklyDigests};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // PIHPS publishes on weekdays around 13:00 WIB (06:00 UTC), sometimes hours later...
    schedule
        .job(ImportDailyPrices)
        .name("import-daily-prices")
        .cron("30 6-13 * * 1-5")
        .without_overlapping();

    schedule.command("pihps:sync").weekly_on(Weekday::Monday, "05:00");

    // Saturday 07:00 WIB...
    schedule
        .job(SendWeeklyDigests)
        .name("send-weekly-digests")
        .weekly_on(Weekday::Saturday, "00:00")
        .without_overlapping();
}
