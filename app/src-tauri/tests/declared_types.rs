use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

const EXTENSIONS: &[&str] = &[
    "pdf", "csv", "tsv", "xlsx", "xlsm", "xls", "xlsb", "ods", "parquet", "docx", "pptx", "ipynb",
    "md", "markdown", "html", "htm", "json", "yaml", "yml", "toml", "txt", "log", "png", "jpg",
    "jpeg", "gif", "webp", "svg",
];

const KNOWN_MIME: &[(&str, &str)] = &[
    ("pdf", "application/pdf"),
    ("csv", "text/csv"),
    ("json", "application/json"),
    ("html", "text/html"),
    ("htm", "text/html"),
    ("txt", "text/plain"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("svg", "image/svg+xml"),
];

const CLASS: &str = "Peroun.Document";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read_json(name: &str) -> Value {
    let path = root().join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn read_text(name: &str) -> String {
    let path = root().join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

fn associations(config: &Value) -> Option<&Value> {
    config.get("bundle")?.get("fileAssociations")
}

// The bundler merges a platform file into the base as a JSON merge patch.
fn merge(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            for (key, value) in p {
                if value.is_null() {
                    b.remove(key);
                } else {
                    merge(b.entry(key.clone()).or_insert(Value::Null), value);
                }
            }
        }
        (b, p) => *b = p.clone(),
    }
}

fn merged(platform: &str) -> Value {
    let mut base = read_json("tauri.conf.json");
    merge(&mut base, &read_json(platform));
    base
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn names_file(value: &Value, file: &str) -> bool {
    value
        .as_str()
        .is_some_and(|s| normalize(&root().join(s)) == normalize(&root().join(file)))
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn mac_types_are_viewer_alternate() {
    let mac = read_json("tauri.macos.conf.json");
    let list = associations(&mac)
        .and_then(Value::as_array)
        .expect("the macOS config declares bundle.fileAssociations");

    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut text_entry = false;
    for entry in list {
        assert_eq!(entry["role"], "Viewer", "{entry}");
        assert_eq!(entry["rank"], "Alternate", "{entry}");
        let exts = entry["ext"]
            .as_array()
            .unwrap_or_else(|| panic!("ext is required: {entry}"));
        let content = strings(&entry["contentTypes"]);
        if exts.is_empty() {
            assert!(
                content.iter().any(|c| c == "public.text")
                    && content.iter().any(|c| c == "public.source-code"),
                "an entry with no extensions is the text entry: {entry}"
            );
            let name = entry["name"].as_str().unwrap_or("");
            assert!(
                !name.trim().is_empty(),
                "the text entry has a name: {entry}"
            );
            text_entry = true;
            continue;
        }
        let mime = entry["mimeType"].as_str().unwrap_or("");
        assert!(mime.contains('/'), "an entry without a MIME type: {entry}");
        for ext in exts {
            let ext = ext.as_str().expect("extensions are strings");
            let ext = ext.trim_start_matches('.').to_ascii_lowercase();
            *seen.entry(ext.clone()).or_default() += 1;
            if let Some((_, want)) = KNOWN_MIME.iter().find(|(e, _)| *e == ext) {
                assert_eq!(mime, *want, "{ext}");
            }
        }
    }
    assert!(
        text_entry,
        "no entry for public.text and public.source-code"
    );

    for ext in EXTENSIONS {
        assert_eq!(seen.get(*ext), Some(&1), "{ext} is not declared once");
    }
    let extra: Vec<&String> = seen
        .keys()
        .filter(|e| !EXTENSIONS.contains(&e.as_str()))
        .collect();
    assert!(extra.is_empty(), "types outside the list: {extra:?}");

    for other in [
        "tauri.conf.json",
        "tauri.windows.conf.json",
        "tauri.linux.conf.json",
        "tauri.release.conf.json",
    ] {
        assert!(
            associations(&read_json(other)).is_none(),
            "{other} declares types"
        );
    }
}

// One NSIS line as its words, quotes removed and `$\"` read as a quote.
fn nsis_words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut chars = line.trim().chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        if c == ';' || c == '#' {
            break;
        }
        let mut word = String::new();
        if c == '"' {
            chars.next();
            while let Some(c) = chars.next() {
                match c {
                    '$' if chars.peek() == Some(&'\\') => {
                        chars.next();
                        word.push(chars.next().expect("an escape ends a line"));
                    }
                    '"' => break,
                    other => word.push(other),
                }
            }
        } else {
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                word.push(c);
                chars.next();
            }
        }
        words.push(word);
    }
    words
}

fn nsis_macro(text: &str, name: &str) -> Vec<Vec<String>> {
    let mut inside = false;
    let mut found = false;
    let mut out = Vec::new();
    for line in text.lines() {
        let words = nsis_words(line);
        match words.first().map(String::as_str) {
            Some("!macro") if words.get(1).map(String::as_str) == Some(name) => {
                inside = true;
                found = true;
            }
            Some("!macroend") if inside => inside = false,
            Some(_) if inside => out.push(words),
            _ => {}
        }
    }
    assert!(found, "no !macro {name}");
    out
}

fn has(lines: &[Vec<String>], want: &[&str]) -> bool {
    lines
        .iter()
        .any(|l| l.iter().map(String::as_str).eq(want.iter().copied()))
}

fn ends_with_update(lines: &[Vec<String>], name: &str) {
    let last = lines.last().unwrap_or_else(|| panic!("{name} is empty"));
    assert_eq!(
        last,
        &["!insertmacro", "UPDATEFILEASSOC"],
        "{name} ends with {last:?}"
    );
}

fn ext_of_key(key: &str) -> Option<&str> {
    key.strip_prefix(r"Software\Classes\.")
}

fn allowed_key(key: &str) -> bool {
    let app = r"Software\Classes\Applications\";
    let class = format!(r"Software\Classes\{CLASS}");
    if let Some(rest) = ext_of_key(key) {
        return rest
            .strip_suffix(r"\OpenWithProgids")
            .is_some_and(|e| EXTENSIONS.contains(&e));
    }
    key == class
        || key.starts_with(&format!(r"{class}\"))
        || key
            .strip_prefix(app)
            .is_some_and(|rest| rest.starts_with("${MAINBINARYNAME}.exe"))
}

#[test]
fn windows_hooks_never_write_a_default() {
    let nsh = read_text("windows/open-with.nsh");
    for word in ["UserChoice", "APP_ASSOCIATE", "Peroun.exe", "HKCU", "HKLM"] {
        assert!(!nsh.contains(word), "the NSIS hook holds {word}");
    }
    let app = r"Software\Classes\Applications\${MAINBINARYNAME}.exe";
    let command = format!(r"Software\Classes\{CLASS}\shell\open\command");
    let class = format!(r"Software\Classes\{CLASS}");

    let install = nsis_macro(&nsh, "NSIS_HOOK_POSTINSTALL");
    assert!(
        install.iter().any(|l| l.len() == 5
            && l[..3] == ["WriteRegStr", "SHCTX", class.as_str()]
            && l[3] == "FriendlyTypeName"
            && !l[4].trim().is_empty()),
        "the class has no FriendlyTypeName"
    );
    assert!(
        has(
            &install,
            &[
                "WriteRegStr",
                "SHCTX",
                &command,
                "",
                r#""$INSTDIR\${MAINBINARYNAME}.exe" "%1""#
            ]
        ),
        "the class's open command is not the installed binary with \"%1\""
    );
    for ext in EXTENSIONS {
        let progids = format!(r"Software\Classes\.{ext}\OpenWithProgids");
        let types = format!(r"{app}\SupportedTypes");
        assert!(
            has(&install, &["WriteRegStr", "SHCTX", &progids, CLASS, ""]),
            "{ext}: no OpenWithProgids value"
        );
        assert!(
            has(
                &install,
                &["WriteRegStr", "SHCTX", &types, &format!(".{ext}"), ""]
            ),
            "{ext}: not in SupportedTypes"
        );
    }
    ends_with_update(&install, "NSIS_HOOK_POSTINSTALL");

    let remove = nsis_macro(&nsh, "NSIS_HOOK_PREUNINSTALL");
    for ext in EXTENSIONS {
        let progids = format!(r"Software\Classes\.{ext}\OpenWithProgids");
        assert!(
            has(&remove, &["DeleteRegValue", "SHCTX", &progids, CLASS]),
            "{ext}: the OpenWithProgids value stays after uninstall"
        );
    }
    assert!(
        has(&remove, &["DeleteRegKey", "SHCTX", app]),
        "the application key stays"
    );
    assert!(
        has(&remove, &["DeleteRegKey", "SHCTX", &class]),
        "the class stays"
    );
    ends_with_update(&remove, "NSIS_HOOK_PREUNINSTALL");

    for line in nsh.lines().map(nsis_words) {
        let Some(op) = line.first() else { continue };
        if !op.starts_with("WriteReg") && !op.starts_with("DeleteReg") {
            continue;
        }
        assert_eq!(line.get(1).map(String::as_str), Some("SHCTX"), "{line:?}");
        let key = line.get(2).map(String::as_str).unwrap_or("");
        assert!(allowed_key(key), "a line touches {key}: {line:?}");
        if op == "DeleteRegKey" {
            assert!(ext_of_key(key).is_none(), "a line removes {key}: {line:?}");
        }
        if op.starts_with("WriteReg") && ext_of_key(key).is_some() {
            assert_eq!(line.get(3).map(String::as_str), Some(CLASS), "{line:?}");
        }
    }

    windows_fragment_writes_open_with_only();
}

fn xml_unescape(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn xml_elements(text: &str, tag: &str) -> Vec<BTreeMap<String, String>> {
    let open = format!("<{tag}");
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(&open) {
        let after = &rest[at + open.len()..];
        if !after.starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>') {
            rest = after;
            continue;
        }
        let end = after.find('>').expect("an element ends");
        let mut attrs = BTreeMap::new();
        let mut body = after[..end].trim_end_matches('/');
        while let Some(eq) = body.find('=') {
            let name = body[..eq].trim().to_string();
            let quoted = body[eq + 1..].trim_start();
            let q = quoted.chars().next().expect("a quoted value");
            let close = quoted[1..].find(q).expect("a closing quote") + 1;
            attrs.insert(name, xml_unescape(&quoted[1..close]));
            body = &quoted[close + 1..];
        }
        out.push(attrs);
        rest = &after[end..];
    }
    out
}

fn windows_fragment_writes_open_with_only() {
    let wxs = read_text("windows/open-with.wxs");
    for word in [
        "UserChoice",
        "Peroun.exe",
        "HKCU",
        "HKCR",
        "Advertise=\"yes\"",
    ] {
        assert!(!wxs.contains(word), "the WiX fragment holds {word}");
    }
    for tag in ["ProgId", "Extension", "Verb"] {
        assert!(
            xml_elements(&wxs, tag).is_empty(),
            "the fragment declares a {tag}"
        );
    }
    let components = xml_elements(&wxs, "Component");
    assert!(
        components
            .iter()
            .any(|c| c.get("Id").map(String::as_str) == Some("PerounOpenWith")),
        "no PerounOpenWith component"
    );

    let rows = xml_elements(&wxs, "RegistryValue");
    let row = |key: &str, name: Option<&str>| {
        rows.iter()
            .find(|r| {
                r.get("Key").map(String::as_str) == Some(key)
                    && r.get("Name").map(String::as_str) == name
            })
            .cloned()
    };
    let class = format!(r"Software\Classes\{CLASS}");
    let friendly = row(&class, Some("FriendlyTypeName")).expect("no FriendlyTypeName row");
    assert!(
        !friendly
            .get("Value")
            .map(String::as_str)
            .unwrap_or("")
            .trim()
            .is_empty()
    );
    let command = row(&format!(r"{class}\shell\open\command"), None)
        .expect("no default value for the class's open command");
    // `[!Path]`, as the bundler's own associations write it: validation refuses a `[#Path]`
    // reference from a component outside the binary's feature.
    assert_eq!(
        command.get("Value").map(String::as_str),
        Some(r#""[!Path]" "%1""#)
    );

    // The bundler compiles a WiX fragment as written, so the MSI cannot name the binary.
    assert!(
        !wxs.contains("SupportedTypes"),
        "the WiX fragment writes SupportedTypes"
    );
    for ext in EXTENSIONS {
        let progids = row(
            &format!(r"Software\Classes\.{ext}\OpenWithProgids"),
            Some(CLASS),
        )
        .unwrap_or_else(|| panic!("{ext}: no OpenWithProgids row"));
        let data = progids.get("Value").map(String::as_str).unwrap_or("");
        assert!(data.is_empty() || data == CLASS, "{ext}: {data}");
    }

    for r in &rows {
        assert_eq!(r.get("Root").map(String::as_str), Some("HKLM"), "{r:?}");
        let key = r.get("Key").map(String::as_str).unwrap_or("");
        assert!(allowed_key(key), "a row writes {key}");
        if ext_of_key(key).is_some() {
            assert_eq!(r.get("Name").map(String::as_str), Some(CLASS), "{r:?}");
        }
    }
    for tag in ["RegistryKey", "RemoveRegistryKey", "RemoveRegistryValue"] {
        for r in xml_elements(&wxs, tag) {
            let key = r.get("Key").map(String::as_str).unwrap_or("");
            assert!(
                allowed_key(key) && ext_of_key(key).is_none(),
                "{tag} on {key}"
            );
        }
    }
}

#[test]
fn windows_config_has_no_file_associations() {
    let config = merged("tauri.windows.conf.json");
    assert!(
        associations(&config).is_none(),
        "the Windows build declares fileAssociations"
    );
    let windows = &config["bundle"]["windows"];
    assert!(
        names_file(&windows["nsis"]["installerHooks"], "windows/open-with.nsh"),
        "the NSIS hook is not named: {}",
        windows["nsis"]
    );
    let wix = &windows["wix"];
    assert!(
        wix["fragmentPaths"]
            .as_array()
            .is_some_and(|a| a.iter().any(|p| names_file(p, "windows/open-with.wxs"))),
        "the WiX fragment is not named: {wix}"
    );
    assert!(
        strings(&wix["componentRefs"])
            .iter()
            .any(|c| c == "PerounOpenWith"),
        "PerounOpenWith is not in componentRefs: {wix}"
    );
    for file in ["windows/open-with.nsh", "windows/open-with.wxs"] {
        assert!(root().join(file).is_file(), "{file} is missing");
    }
}

#[test]
fn linux_desktop_file_has_no_mime_types() {
    let desktop = read_text("linux/peroun.desktop");
    let lines: Vec<&str> = desktop.lines().map(str::trim).collect();
    assert_eq!(lines.first().copied(), Some("[Desktop Entry]"));
    assert!(
        !lines.iter().any(|l| l.starts_with("MimeType")),
        "the desktop file declares MIME types"
    );
    let exec: Vec<&&str> = lines.iter().filter(|l| l.starts_with("Exec=")).collect();
    assert_eq!(exec.len(), 1, "{exec:?}");
    assert_eq!(*exec[0], "Exec={{exec}} %F");
    for want in [
        "Icon={{icon}}",
        "Name={{name}}",
        "Terminal=false",
        "Type=Application",
    ] {
        assert!(lines.contains(&want), "no {want}");
    }

    let linux = &merged("tauri.linux.conf.json")["bundle"]["linux"];
    for pkg in ["deb", "rpm"] {
        assert!(
            names_file(&linux[pkg]["desktopTemplate"], "linux/peroun.desktop"),
            "the {pkg} package does not use the template: {}",
            linux[pkg]
        );
    }
    assert!(associations(&merged("tauri.linux.conf.json")).is_none());
}
