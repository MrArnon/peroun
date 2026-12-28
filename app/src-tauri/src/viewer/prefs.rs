//! The viewers' own preferences, in `viewers.json` beside the app's settings.

use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use super::limits::VIEWER_PREFS_MAX;

const FILE: &str = "viewers.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerPrefs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query_tool: Option<PathBuf>,
}

/// The saved preferences; the default for a missing, unreadable or oversized file.
pub fn load(config_dir: &Path) -> ViewerPrefs {
    let Ok(file) = fs::File::open(config_dir.join(FILE)) else {
        return ViewerPrefs::default();
    };
    let mut bytes = Vec::new();
    if file
        .take(VIEWER_PREFS_MAX + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 > VIEWER_PREFS_MAX
    {
        return ViewerPrefs::default();
    }
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// Writes a temporary file in the folder, then renames it over the old one.
pub fn save(config_dir: &Path, prefs: &ViewerPrefs) -> io::Result<()> {
    fs::create_dir_all(config_dir)?;
    let text = serde_json::to_vec_pretty(prefs).map_err(io::Error::other)?;
    // Two saves in one process must not share a temporary file.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = config_dir.join(format!(".{FILE}.{}.{n}.tmp", std::process::id()));
    let written = fs::File::create(&temp).and_then(|mut file| {
        file.write_all(&text)?;
        file.sync_all()
    });
    match written.and_then(|()| fs::rename(&temp, config_dir.join(FILE))) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&temp);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_at_once_each_finish() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let saves: Vec<_> = (0..8)
            .map(|i| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    let prefs = ViewerPrefs {
                        query_tool: Some(PathBuf::from(format!("/fake/tool-{i}"))),
                    };
                    save(&dir, &prefs)
                })
            })
            .collect();
        for s in saves {
            s.join().unwrap().unwrap();
        }
        assert!(load(&dir).query_tool.is_some());
        let left: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }
}
