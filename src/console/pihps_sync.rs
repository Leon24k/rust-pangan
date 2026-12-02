use laravel::console::{Console, command};

use crate::actions;

/// Refresh commodities and regions from PIHPS's reference lists.
#[command("pihps:sync")]
async fn sync(console: &mut Console) -> laravel::Result<()> {
    let counts = console
        .spin("Fetching PIHPS reference lists...", async || {
            actions::prices::sync_reference().await
        })
        .await?;

    console.success(format!(
        "Synced {} commodities and {} regions.",
        counts.commodities, counts.regions
    ));

    Ok(())
}
