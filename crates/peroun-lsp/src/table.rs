use std::path::Path;

/// One language: the files it covers and the server that serves them.
pub struct Row {
    pub group: &'static str,
    pub name: &'static str,
    /// (extension without the dot, language id)
    pub files: &'static [(&'static str, &'static str)],
    /// Looked for in order on the `PATH`.
    pub programs: &'static [&'static str],
    pub args: &'static [&'static str],
    /// File names; `*.csproj` matches by suffix.
    pub root_markers: &'static [&'static str],
    /// The topmost marker wins, as for Rust workspaces.
    pub topmost_root: bool,
    /// The install command, shown as code.
    pub hint: &'static str,
    /// Answered to `workspace/configuration`.
    pub settings: fn() -> serde_json::Value,
    pub init_options: fn() -> serde_json::Value,
}

/// The first row whose files hold the path's extension, ignoring case, and its language id.
pub fn row_for<'a>(rows: &'a [Row], path: &Path) -> Option<(&'a Row, &'static str)> {
    let ext = path.extension()?.to_str()?;
    rows.iter().find_map(|row| {
        row.files
            .iter()
            .find(|(e, _)| e.eq_ignore_ascii_case(ext))
            .map(|(_, id)| (row, *id))
    })
}
