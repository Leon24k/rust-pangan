use laravel::event::{Event, listener};

use crate::actions;
use crate::events::PricesImported;

#[listener(queued)]
pub async fn evaluate_price_alerts(event: Event<PricesImported>) -> laravel::Result<()> {
    actions::alerts::evaluate(event.region_id, event.market_type, event.date).await?;

    Ok(())
}
