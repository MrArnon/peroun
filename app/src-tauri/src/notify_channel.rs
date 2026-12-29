//! The local channel through which agents in terminals ask for the owner's attention.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Listens for the helper's calls until the app ends. `known_tab` says whether a tab id is one of
/// Peroun's terminals; `others` is "Also from other terminals"; `emit(tab, kind)` tells the page.
pub fn start(
    data_dir: PathBuf,
    known_tab: impl Fn(&str) -> bool + Send + 'static,
    others: Arc<AtomicBool>,
    emit: impl Fn(&str, &str) + Send + 'static,
) {
    let _ = (data_dir, known_tab, others, emit);
}
