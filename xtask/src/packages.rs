//! Fills the package-manager manifests in `packaging/` from a release's `SHA256SUMS`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const REPO: &str = "MrArnon/peroun";

/// Placeholder key and release asset name, with `{v}` for the version.
pub const ASSETS: [(&str, &str); 5] = [
    ("macos_aarch64", "Peroun_{v}_aarch64.dmg"),
    ("macos_x64", "Peroun_{v}_x64.dmg"),
    ("windows_portable", "Peroun_{v}_x64-portable.zip"),
    ("windows_msi", "Peroun_{v}_x64_en-US.msi"),
    ("windows_setup", "Peroun_{v}_x64-setup.exe"),
];

/// Template in `packaging/` and the file it becomes under the output folder.
pub const TEMPLATES: [(&str, &str); 5] = [
    ("homebrew/peroun.rb.tmpl", "homebrew-tap/Casks/peroun.rb"),
    ("scoop/peroun.json.tmpl", "scoop-bucket/bucket/peroun.json"),
    (
        "winget/Peroun.Peroun.yaml.tmpl",
        "winget/manifests/p/Peroun/Peroun/{v}/Peroun.Peroun.yaml",
    ),
    (
        "winget/Peroun.Peroun.installer.yaml.tmpl",
        "winget/manifests/p/Peroun/Peroun/{v}/Peroun.Peroun.installer.yaml",
    ),
    (
        "winget/Peroun.Peroun.locale.en-US.yaml.tmpl",
        "winget/manifests/p/Peroun/Peroun/{v}/Peroun.Peroun.locale.en-US.yaml",
    ),
];

pub fn asset_name(pattern: &str, version: &str) -> String {
    pattern.replace("{v}", version)
}

pub fn asset_url(version: &str, asset: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/v{version}/{asset}")
}

/// `<sha256>  <name>` lines, as `sha256sum` writes them (a `*` before the name is allowed).
pub fn parse_sums(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut sums = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (hash, name) = line
            .split_once(char::is_whitespace)
            .ok_or_else(|| format!("SHA256SUMS line {}: expected `<sha256>  <name>`", i + 1))?;
        let name = name.trim_start().trim_start_matches('*');
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) || name.is_empty() {
            return Err(format!("SHA256SUMS line {}: not a SHA-256 entry", i + 1));
        }
        sums.insert(name.to_string(), hash.to_ascii_lowercase());
    }
    Ok(sums)
}

/// A template with `{{version}}`, `{{url_<key>}}` and `{{sha256_<key>}}` filled in.
pub fn fill(
    template: &str,
    version: &str,
    sums: &BTreeMap<String, String>,
) -> Result<String, String> {
    let mut out = template
        .replace("\r\n", "\n")
        .replace("{{version}}", version);
    for (key, pattern) in ASSETS {
        let asset = asset_name(pattern, version);
        let url_key = format!("{{{{url_{key}}}}}");
        let sha_key = format!("{{{{sha256_{key}}}}}");
        if out.contains(&sha_key) {
            let sha = sums
                .get(&asset)
                .ok_or_else(|| format!("SHA256SUMS has no entry for {asset}"))?;
            out = out.replace(&sha_key, sha);
        }
        out = out.replace(&url_key, &asset_url(version, &asset));
    }
    if let Some(at) = out.find("{{") {
        let rest: String = out[at..].chars().take(40).collect();
        return Err(format!("unknown placeholder: {rest}"));
    }
    Ok(out)
}

/// Writes every filled manifest under `out_dir` and returns the written paths.
pub fn write_all(
    root: &Path,
    version: &str,
    sums_file: &Path,
    out_dir: &Path,
) -> Result<Vec<std::path::PathBuf>, String> {
    if version.is_empty()
        || !version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
    {
        return Err(format!("not a version: {version:?}"));
    }
    let sums_text =
        fs::read_to_string(sums_file).map_err(|e| format!("{}: {e}", sums_file.display()))?;
    let sums = parse_sums(&sums_text)?;
    let mut written = Vec::new();
    for (template, dest) in TEMPLATES {
        let path = root.join("packaging").join(template);
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let filled = fill(&text, version, &sums).map_err(|e| format!("{template}: {e}"))?;
        let dest = out_dir.join(asset_name(dest, version));
        if let Some(dir) = dest.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        fs::write(&dest, filled).map_err(|e| format!("{}: {e}", dest.display()))?;
        written.push(dest);
    }
    Ok(written)
}
