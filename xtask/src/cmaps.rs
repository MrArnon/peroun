//! `cargo xtask cmaps`: lists the PDF character maps the UI copies, for the core's name check.

use std::fs;
use std::path::Path;

const MAPS: &str = "node_modules/pdfjs-dist/cmaps";
const OUT: &str = "app/src-tauri/src/viewer/cmap_names.rs";

/// The map names, as file stems, sorted.
pub fn names(dir: &Path) -> Result<Vec<String>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}; run npm ci", dir.display()))?;
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".bcmap").map(str::to_string)
        })
        .collect();
    names.sort();
    Ok(names)
}

pub fn source(names: &[String]) -> String {
    let mut out = String::from(
        "//! The character maps the UI copies into `assets/pdf-cmaps`, written by \
         `cargo xtask cmaps`.\n\npub const CMAP_NAMES: &[&str] = &[\n",
    );
    for name in names {
        out.push_str(&format!("    \"{name}\",\n"));
    }
    out.push_str("];\n");
    out
}

pub fn write(root: &Path) -> Result<(), String> {
    let text = source(&names(&root.join(MAPS))?);
    let out = root.join(OUT);
    fs::write(&out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("{}", out.display());
    Ok(())
}
