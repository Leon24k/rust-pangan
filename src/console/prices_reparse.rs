use laravel::console::{Console, command};

use crate::actions;
use crate::models::{PriceSnapshot, SnapshotStatus};

/// Import stored PIHPS snapshots again from their raw bodies, such as after a parser fix.
#[command("prices:reparse")]
async fn reparse(
    /// Replay every failed snapshot, oldest first.
    #[arg(long, required_unless_present = "snapshot")]
    failed: bool,
    /// Replay this one snapshot.
    #[arg(long, conflicts_with = "failed")]
    snapshot: Option<i64>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let snapshots = match snapshot {
        Some(id) => vec![PriceSnapshot::find_or_fail(id).await?],
        None if failed => {
            PriceSnapshot::query()
                .filter(PriceSnapshot::status.eq(SnapshotStatus::Failed))
                .order_by(PriceSnapshot::id.asc())
                .get()
                .await?
        }
        None => unreachable!("clap requires `--failed` or `--snapshot`"),
    };

    let mut failed = 0;

    for snapshot in snapshots {
        let id = snapshot.id;

        match actions::prices::reparse(snapshot).await {
            Ok(import) => {
                console.info(format!(
                    "Snapshot #{id}: imported {} prices.",
                    import.snapshot.rows_imported
                ));

                for suspect in &import.suspects {
                    console.warn(format!("Snapshot #{id}: suspect price {suspect}"));
                }
            }
            Err(error) => {
                failed += 1;
                console.error(format!("Snapshot #{id} failed: {error}"));
            }
        }
    }

    Ok(u8::from(failed > 0))
}
