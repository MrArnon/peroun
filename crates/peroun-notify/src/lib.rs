//! The line an agent's hook sends to Peroun when it works, waits or finishes, and its limits.

use std::path::{Path, PathBuf};

pub const NOTIFY_MSG_MAX: usize = 256;
pub const NOTIFY_READ_MS: u64 = 1_000;
pub const NOTIFY_CONNECT_MS: u64 = 200;
pub const NOTIFY_RATE_MAX: u32 = 20;

/// The app's identifier, which names its data folder.
pub const IDENTIFIER: &str = "dev.peroun.desktop";
pub const TAB_MAX: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Working,
    Waiting,
    Finished,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Working => "working",
            Kind::Waiting => "waiting",
            Kind::Finished => "finished",
        }
    }

    pub fn parse(text: &str) -> Option<Kind> {
        match text {
            "working" => Some(Kind::Working),
            "waiting" => Some(Kind::Waiting),
            "finished" => Some(Kind::Finished),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub kind: Kind,
    pub tab: Option<String>,
}

/// A terminal tab id: 1 to 64 characters of `[A-Za-z0-9_-]`.
pub fn valid_tab(tab: &str) -> bool {
    (1..=TAB_MAX).contains(&tab.len())
        && tab
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The call as one line, its newline included; a tab that is no tab id is sent as none.
pub fn encode(call: &Call) -> String {
    let tab = match call.tab.as_deref().filter(|t| valid_tab(t)) {
        Some(t) => format!("\"{t}\""),
        None => "null".to_string(),
    };
    format!("{{\"kind\":\"{}\",\"tab\":{tab}}}\n", call.kind.as_str())
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn skip_ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.bytes.get(self.at) {
            self.at += 1;
        }
    }

    fn eat(&mut self, byte: u8) -> Option<()> {
        self.skip_ws();
        (self.bytes.get(self.at) == Some(&byte)).then(|| self.at += 1)
    }

    // A string without escapes: neither kinds nor tab ids need one.
    fn string(&mut self) -> Option<&'a str> {
        self.eat(b'"')?;
        let bytes: &'a [u8] = self.bytes;
        let start = self.at;
        let len = bytes[start..].iter().position(|b| *b == b'"')?;
        let text = std::str::from_utf8(&bytes[start..start + len]).ok()?;
        if text.bytes().any(|b| b == b'\\' || b < 0x20) {
            return None;
        }
        self.at = start + len + 1;
        Some(text)
    }

    fn null(&mut self) -> Option<()> {
        self.skip_ws();
        self.bytes[self.at..]
            .starts_with(b"null")
            .then(|| self.at += 4)
    }
}

/// The call a line holds: an object with exactly `kind` and `tab`, nothing after it but blanks.
pub fn decode(line: &[u8]) -> Option<Call> {
    if line.len() > NOTIFY_MSG_MAX {
        return None;
    }
    let mut r = Reader { bytes: line, at: 0 };
    r.eat(b'{')?;
    let (mut kind, mut tab) = (None, None);
    loop {
        match r.string()? {
            "kind" if kind.is_none() => {
                r.eat(b':')?;
                kind = Some(Kind::parse(r.string()?)?);
            }
            "tab" if tab.is_none() => {
                r.eat(b':')?;
                tab = Some(match r.null() {
                    Some(()) => None,
                    None => Some(r.string().filter(|t| valid_tab(t))?.to_string()),
                });
            }
            _ => return None,
        }
        if r.eat(b',').is_none() {
            break;
        }
    }
    r.eat(b'}')?;
    r.skip_ws();
    if r.at != line.len() {
        return None;
    }
    Some(Call {
        kind: kind?,
        tab: tab?,
    })
}

/// The longest socket path the system takes, its closing zero byte counted.
pub const SOCKET_PATH_MAX: usize = if cfg!(target_os = "macos") { 104 } else { 108 };

fn own_socket(data_dir: &Path) -> PathBuf {
    data_dir.join("notify").join("n.sock")
}

/// The fallback socket under the temporary folder, for a data folder too deep for its own.
pub fn fallback_socket(temp: &Path, uid: u32) -> PathBuf {
    temp.join(format!("peroun-{uid}")).join("n.sock")
}

/// The channel's socket path or pipe name, from the app's data folder.
pub fn channel_path(data_dir: &Path) -> PathBuf {
    if cfg!(windows) {
        return pipe_name(data_dir);
    }
    let own = own_socket(data_dir);
    if own.as_os_str().len() < SOCKET_PATH_MAX {
        return own;
    }
    // Each process reads its own temporary folder: a hook started under another TMPDIR than
    // Peroun's finds no channel.
    channel_path_with(
        data_dir,
        &std::env::temp_dir(),
        owner_of(data_dir),
        SOCKET_PATH_MAX,
    )
}

pub fn channel_path_with(data_dir: &Path, temp: &Path, uid: u32, max: usize) -> PathBuf {
    if cfg!(windows) {
        return pipe_name(data_dir);
    }
    let own = own_socket(data_dir);
    if own.as_os_str().len() < max {
        own
    } else {
        fallback_socket(temp, uid)
    }
}

// One pipe per data folder, named by a stable hash of its path.
fn pipe_name(data_dir: &Path) -> PathBuf {
    let text = data_dir.to_string_lossy().to_lowercase();
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    PathBuf::from(format!(r"\\.\pipe\peroun-notify-{hash:016x}"))
}

/// The user a data folder belongs to: the owner of the folder, or of its nearest existing
/// parent.
#[cfg(unix)]
pub fn owner_of(data_dir: &Path) -> u32 {
    use std::os::unix::fs::MetadataExt;
    data_dir
        .ancestors()
        .find_map(|p| std::fs::metadata(p).ok())
        .map_or(0, |m| m.uid())
}

/// Whether a socket's folder is the user's own, no link, and closed to everyone else.
#[cfg(unix)]
pub fn private_folder_ok(folder: &Path, uid: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(folder)
        .is_ok_and(|m| m.file_type().is_dir() && m.uid() == uid && m.mode() & 0o077 == 0)
}

#[cfg(not(unix))]
pub fn owner_of(_data_dir: &Path) -> u32 {
    0
}

/// The app's data folder as the core names it, from this process's environment.
pub fn data_dir() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library").join("Application Support")
    } else {
        match var("XDG_DATA_HOME").filter(|p| p.is_absolute()) {
            Some(p) => p,
            None => var("HOME")?.join(".local").join("share"),
        }
    };
    Some(base.join(IDENTIFIER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_identifier_is_the_app_s() {
        let conf =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src-tauri/tauri.conf.json");
        let text = std::fs::read_to_string(conf).unwrap();
        let conf: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(conf["identifier"].as_str(), Some(IDENTIFIER));
    }

    #[test]
    fn a_sent_line_reads_back_as_its_call() {
        for kind in [Kind::Waiting, Kind::Finished] {
            assert_eq!(Kind::parse(kind.as_str()), Some(kind));
            for tab in [None, Some("tab-fake_1".to_string())] {
                let call = Call { kind, tab };
                assert_eq!(decode(encode(&call).as_bytes()), Some(call));
            }
        }
        let bad_tab = Call {
            kind: Kind::Waiting,
            tab: Some("not a tab".into()),
        };
        assert_eq!(encode(&bad_tab), "{\"kind\":\"waiting\",\"tab\":null}\n");
        assert_eq!(
            decode(b" { \"tab\" : null , \"kind\" : \"finished\" } \r\n"),
            Some(Call {
                kind: Kind::Finished,
                tab: None
            })
        );
    }

    #[test]
    fn a_line_outside_the_format_is_refused() {
        let long = format!(
            "{{\"kind\":\"waiting\",\"tab\":null}}{}",
            " ".repeat(NOTIFY_MSG_MAX)
        );
        for line in [
            long.as_bytes(),
            b"{\"kind\":\"wait\\u0069ng\",\"tab\":null}",
            b"{\"kind\":\"waiting\",\"tab\":\"a\tb\"}",
            b"{\"kind\":\"waiting\",\"kind\":\"finished\",\"tab\":null}",
            b"{\"kind\":\"waiting\",\"tab\":null,\"text\":\"fake\"}",
            b"{\"kind\":\"waiting\",\"tab\":null} x",
            b"{\"kind\":\"waiting\",\"tab\":\"bad tab\"}",
            b"{\"kind\":\"started\",\"tab\":null}",
            b"{\"kind\":\"waiting\"}",
            b"{\"tab\":null}",
            b"{\"kind\":\"waiting\",\"tab\":null",
            b"",
        ] {
            assert_eq!(decode(line), None, "{:?}", String::from_utf8_lossy(line));
        }
    }

    #[test]
    fn each_data_folder_has_its_own_stable_pipe() {
        let one = pipe_name(Path::new(
            r"C:\Users\Fake\AppData\Roaming\dev.peroun.desktop",
        ));
        assert_eq!(
            one,
            pipe_name(Path::new(
                r"c:\users\fake\appdata\roaming\DEV.PEROUN.DESKTOP"
            ))
        );
        assert_ne!(
            one,
            pipe_name(Path::new(
                r"C:\Users\someone\AppData\Roaming\dev.peroun.desktop"
            ))
        );
        let name = one.to_string_lossy().into_owned();
        let hash = name.strip_prefix(r"\\.\pipe\peroun-notify-").unwrap();
        assert_eq!(hash.len(), 16);
        assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
    }

    #[cfg(unix)]
    #[test]
    fn a_data_folder_too_deep_for_a_socket_falls_back_to_the_temporary_folder() {
        use std::os::unix::fs::MetadataExt;
        let shallow = Path::new("/fake/data");
        assert_eq!(channel_path(shallow), shallow.join("notify").join("n.sock"));
        let temp = Path::new("/fake/tmp");
        assert_eq!(
            channel_path_with(shallow, temp, 501, 64),
            shallow.join("notify").join("n.sock")
        );
        assert_eq!(
            channel_path_with(shallow, temp, 501, 10),
            Path::new("/fake/tmp/peroun-501/n.sock")
        );

        let tmp = std::env::temp_dir();
        let uid = std::fs::metadata(&tmp).unwrap().uid();
        let deep = tmp
            .join("ntf-unit-missing")
            .join("d".repeat(SOCKET_PATH_MAX));
        assert_eq!(owner_of(&deep), uid);
        assert_eq!(channel_path(&deep), fallback_socket(&tmp, uid));
    }

    #[cfg(unix)]
    #[test]
    fn only_a_private_folder_of_the_user_s_is_trusted() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let tmp = std::env::temp_dir().join(format!("ntf-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let folder = tmp.join("own");
        std::fs::create_dir_all(&folder).unwrap();
        let uid = std::fs::metadata(&folder).unwrap().uid();
        let mode = |m| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(m));
        mode(0o700).unwrap();
        assert!(private_folder_ok(&folder, uid));
        assert!(!private_folder_ok(&folder, uid.wrapping_add(1)));
        mode(0o750).unwrap();
        assert!(!private_folder_ok(&folder, uid));
        mode(0o700).unwrap();
        let link = tmp.join("link");
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        assert!(!private_folder_ok(&link, uid));
        let file = tmp.join("file");
        std::fs::write(&file, "fake").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(!private_folder_ok(&file, uid));
        assert!(!private_folder_ok(&tmp.join("missing"), uid));
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
