use std::collections::HashSet;

use laravel::cache;
use laravel::config::Section;
use laravel::mail;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::civil::Date;

use crate::actions;
use crate::config::pihps::Pihps;
use crate::config::services::Admin;
use crate::events::PricesImported;
use crate::mail::{ImportIssue, PriceImportReport};
use crate::models::{MarketType, Price, Region};

/// PIHPS dates are Jakarta dates (WIB, UTC+7 all year)...
const PIHPS_TIME_ZONE: &str = "Asia/Jakarta";

/// Days before today to fetch again, so late reports and BI's revisions are picked up.
const LOOKBACK_DAYS: i64 = 6;

/// Imports today's prices for every region and market type that has none yet.
#[derive(Queueable)]
pub struct ImportDailyPrices;

#[job(timeout = 2.hours())]
impl ImportDailyPrices {
    async fn handle(self, pihps: Section<Pihps>, admin: Section<Admin>) -> laravel::Result<()> {
        let imported = cache::lock("import-daily-prices", 2.hours())?
            .get(async || import_missing(&pihps.market_types.0, admin.email.as_deref()).await)
            .await?;

        if imported.is_none() {
            tracing::info!("Skipped the daily price import because another one is running");
        }

        Ok(())
    }
}

async fn import_missing(market_types: &[MarketType], admin_email: Option<&str>) -> laravel::Result<()> {
    let today = laravel::now().in_tz(PIHPS_TIME_ZONE)?.date();
    let start = today.minus(LOOKBACK_DAYS.days());
    let regions = Region::query().order_by(Region::id.asc()).get().await?;

    let mut failures = Vec::new();
    let mut suspects = Vec::new();

    for &market_type in market_types {
        let imported_today = regions_with_prices_on(today, market_type).await?;

        for region in regions.iter().filter(|region| !imported_today.contains(&region.id)) {
            let issue = |detail: String| ImportIssue {
                region: format!("{} (#{})", region.name, region.id),
                market_type: market_type.to_string(),
                detail,
            };

            match actions::prices::import(region, market_type, start, today).await {
                Ok(import) => {
                    suspects.extend(import.suspects.iter().map(|suspect| issue(suspect.to_string())));

                    if let Some(date) = import.latest_new_date {
                        let imported = PricesImported {
                            region_id: region.id,
                            market_type,
                            date,
                        };

                        if let Err(error) = imported.dispatch().await {
                            laravel::report(error);
                        }
                    }
                }
                Err(error) => {
                    tracing::warn!(region = region.id, %market_type, %error, "PIHPS import failed");
                    failures.push(issue(error.to_string()));
                }
            }
        }
    }

    if failures.is_empty() && suspects.is_empty() {
        return Ok(());
    }

    let failed = failures.len();

    match admin_email {
        Some(email) => {
            mail::to(email)
                .send(PriceImportReport {
                    date: today,
                    failures,
                    suspects,
                })
                .await?;
        }
        None => tracing::warn!(
            "ADMIN_EMAIL is not set, so no one was emailed about the import's failures or suspect prices"
        ),
    }

    if failed > 0 {
        return Err(laravel::Error::msg(format!(
            "{failed} PIHPS imports failed for {today}"
        )));
    }

    Ok(())
}

async fn regions_with_prices_on(date: Date, market_type: MarketType) -> laravel::Result<HashSet<i64>> {
    let region_ids = Price::query()
        .filter(Price::date.eq(date) & Price::market_type.eq(market_type.code()))
        .pluck(Price::region_id)
        .await?;

    Ok(region_ids.into_iter().collect())
}
