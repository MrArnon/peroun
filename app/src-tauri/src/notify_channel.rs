//! The local channel through which agents in terminals ask for the owner's attention.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use peroun_notify::Call;

/// Ends the channel when dropped.
pub struct Stop;

/// Listens for the helper's calls. `known_tab` says whether a tab id is one of Peroun's
/// terminals; `others` is "Also from other terminals"; `emit` tells the page.
pub fn start(
    data_dir: &Path,
    known_tab: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    others: Arc<AtomicBool>,
    emit: Arc<dyn Fn(Call) + Send + Sync>,
) -> std::io::Result<Stop> {
    let _ = (data_dir, known_tab, others, emit);
    Ok(Stop)
}
