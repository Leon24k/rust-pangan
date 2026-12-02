use laravel::mail::{Mailable, Message};
use laravel::time::civil::Date;

/// The daily import's failed regions and the suspect prices it stored but hid from users.
pub struct PriceImportReport {
    pub date: Date,
    pub failures: Vec<ImportIssue>,
    pub suspects: Vec<ImportIssue>,
}

pub struct ImportIssue {
    pub region: String,
    pub market_type: String,
    pub detail: String,
}

impl Mailable for PriceImportReport {
    fn build(&self) -> laravel::Result<Message> {
        let mut sections = Vec::new();

        if !self.failures.is_empty() {
            sections.push(format!(
                "These regions could not be imported from PIHPS. Each failed snapshot keeps the raw \
                 response, so `prices:reparse --failed` replays them once the cause is fixed.\n\n{}",
                list(&self.failures)
            ));
        }

        if !self.suspects.is_empty() {
            sections.push(format!(
                "Warning: these prices are at least PIHPS_SUSPECT_RATIO times above or below their \
                 series' last trusted price and the next price came back (or hasn't been reported \
                 yet), so they were newly stored as suspect and hidden from users. Check them \
                 against PIHPS.\n\n{}",
                list(&self.suspects)
            ));
        }

        Ok(Message::new().subject(self.subject()).text(format!(
            "PIHPS import for {}.\n\n{}\n",
            self.date,
            sections.join("\n\n")
        )))
    }
}

impl PriceImportReport {
    fn subject(&self) -> String {
        match (self.failures.len(), self.suspects.len()) {
            (0, suspects) => format!("{suspects} suspect PIHPS prices for {}", self.date),
            (failures, 0) => format!("{failures} PIHPS price imports failed for {}", self.date),
            (failures, suspects) => format!(
                "{failures} PIHPS price imports failed and {suspects} suspect prices for {}",
                self.date
            ),
        }
    }
}

fn list(issues: &[ImportIssue]) -> String {
    issues
        .iter()
        .map(|issue| format!("- {} ({}): {}", issue.region, issue.market_type, issue.detail))
        .collect::<Vec<_>>()
        .join("\n")
}
