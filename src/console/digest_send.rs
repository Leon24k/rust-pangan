use laravel::console::{Console, command};

use crate::actions;

/// Send this week's digest now to everyone who hasn't had it, or to one user.
#[command("digest:send")]
async fn send(
    /// Send only to this user ID.
    #[arg(long)]
    user: Option<i64>,
    console: &mut Console,
) -> laravel::Result<()> {
    let queued = actions::digests::send_weekly(user).await?;

    console.success(format!("Queued {queued} weekly digests."));

    Ok(())
}
