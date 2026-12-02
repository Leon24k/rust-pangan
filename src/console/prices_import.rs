use laravel::console::{Console, command};

use crate::jobs::ImportDailyPrices;

/// Run the daily PIHPS price import now, in this process.
#[command("prices:import")]
async fn import(console: &mut Console) -> laravel::Result<()> {
    ImportDailyPrices.dispatch_sync().await?;

    console.success("Imported today's prices.");

    Ok(())
}
