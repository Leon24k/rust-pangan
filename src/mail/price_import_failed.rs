use laravel::mail::{Mailable, Message};
use laravel::time::civil::Date;

pub struct PriceImportFailed {
    pub date: Date,
    pub failures: Vec<ImportFailure>,
}

pub struct ImportFailure {
    pub region: String,
    pub market_type: String,
    pub error: String,
}

impl Mailable for PriceImportFailed {
    fn build(&self) -> laravel::Result<Message> {
        let failures = self
            .failures
            .iter()
            .map(|failure| format!("- {} ({}): {}", failure.region, failure.market_type, failure.error))
            .collect::<Vec<_>>()
            .join("\n");

        Ok(Message::new()
            .subject(format!(
                "{} PIHPS price imports failed for {}",
                self.failures.len(),
                self.date
            ))
            .text(format!(
                "These regions could not be imported from PIHPS for {}. Each failed snapshot keeps \
                 the raw response, so `prices:reparse --failed` replays them once the cause is fixed.\n\n{failures}\n",
                self.date
            )))
    }
}
