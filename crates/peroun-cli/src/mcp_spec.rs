//! Builds MCP server specs whose secrets live in the keychain.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::path::Path;

use peroun_secrets::{McpSecrets, is_mcp_entry_id};
use serde_json::{Map, Value, json};

use crate::command::{InvalidInput, hide_userinfo};
use crate::text::is_invisible_format;

const MAX_PROGRAM: usize = 4096;
const MAX_ARG: usize = 4096;
const MAX_ARGS: usize = 64;
const MAX_URL: usize = 2048;
const MAX_NAMES: usize = 64;
const MAX_VAR: usize = 128;
const MAX_HEADER: usize = 128;

const BAD_PROGRAM: InvalidInput = InvalidInput("the program is missing or not valid");
const BAD_ARG: InvalidInput = InvalidInput("an argument is not valid");
const BAD_URL: InvalidInput = InvalidInput("not a valid web address");
const BAD_VAR: InvalidInput = InvalidInput("not a valid variable name");
const BAD_HEADER: InvalidInput = InvalidInput("not a valid header name");
const TOO_MANY: InvalidInput = InvalidInput("too many entries");
const TWICE: InvalidInput = InvalidInput("a name appears twice");
const MISMATCH: InvalidInput = InvalidInput("keychain entry does not match the values");
const BAD_HELPER: InvalidInput =
    InvalidInput("the helper is in a folder the agent cannot run safely");
const UNKNOWN_FIELDS: InvalidInput = InvalidInput("this JSON has fields Peroun cannot add yet");
const NOT_OBJECT: InvalidInput = InvalidInput("paste one server as a JSON object");
const BAD_TYPE: InvalidInput = InvalidInput("the server type is missing or not known");
const WRONG_SHAPE: InvalidInput = InvalidInput("a field in this JSON has the wrong type");
const UNSENDABLE: InvalidInput = InvalidInput("a value holds characters that cannot be sent");

/// An MCP server as Peroun adds it: names of secrets, never their values.
#[derive(Clone, PartialEq, Eq)]
pub enum McpSpec {
    Stdio {
        command: String,
        args: Vec<String>,
        env_names: Vec<String>,
    },
    Http {
        url: String,
        header_names: Vec<String>,
    },
    Sse {
        url: String,
        header_names: Vec<String>,
    },
}

/// Arguments and URLs can carry tokens, so Debug shows the argument count and a URL without
/// its user info, query or fragment.
impl fmt::Debug for McpSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, url, header_names) = match self {
            McpSpec::Stdio {
                command,
                args,
                env_names,
            } => {
                return f
                    .debug_struct("Stdio")
                    .field("command", command)
                    .field("args", &format_args!("<{}>", args.len()))
                    .field("env_names", env_names)
                    .finish();
            }
            McpSpec::Http { url, header_names } => ("Http", url, header_names),
            McpSpec::Sse { url, header_names } => ("Sse", url, header_names),
        };
        f.debug_struct(kind)
            .field("url", &shown_url(url))
            .field("header_names", header_names)
            .finish()
    }
}

fn shown_url(url: &str) -> String {
    let mut shown = hide_userinfo(url);
    if let Some(cut) = shown.find(['?', '#']) {
        shown.truncate(cut);
        shown.push_str("?***");
    }
    shown
}

impl McpSpec {
    pub fn validate(&self) -> Result<(), InvalidInput> {
        match self {
            McpSpec::Stdio {
                command,
                args,
                env_names,
            } => {
                let program_ok = (1..=MAX_PROGRAM).contains(&command.len())
                    && !command
                        .chars()
                        .any(|c| c.is_control() || is_invisible_format(c));
                if !program_ok {
                    return Err(BAD_PROGRAM);
                }
                let arg_ok = |a: &String| a.len() <= MAX_ARG && !a.contains('\0');
                if args.len() > MAX_ARGS || !args.iter().all(arg_ok) {
                    return Err(BAD_ARG);
                }
                check_names(env_names, is_var_name, BAD_VAR, str::to_string)
            }
            McpSpec::Http { url, header_names } | McpSpec::Sse { url, header_names } => {
                if !is_web_address(url) {
                    return Err(BAD_URL);
                }
                check_names(header_names, is_header_name, BAD_HEADER, |n| {
                    n.to_ascii_lowercase()
                })
            }
        }
    }

    fn names(&self) -> &[String] {
        match self {
            McpSpec::Stdio { env_names, .. } => env_names,
            McpSpec::Http { header_names, .. } | McpSpec::Sse { header_names, .. } => header_names,
        }
    }
}

fn check_names(
    names: &[String],
    valid: fn(&str) -> bool,
    invalid: InvalidInput,
    key: fn(&str) -> String,
) -> Result<(), InvalidInput> {
    if names.len() > MAX_NAMES {
        return Err(TOO_MANY);
    }
    if !names.iter().all(|n| valid(n)) {
        return Err(invalid);
    }
    let mut seen = HashSet::new();
    if !names.iter().all(|n| seen.insert(key(n))) {
        return Err(TWICE);
    }
    Ok(())
}

fn is_var_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= MAX_VAR
        && bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn is_header_name(name: &str) -> bool {
    (1..=MAX_HEADER).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

fn is_web_address(url: &str) -> bool {
    // A browser reads a backslash as `/`, so the host it sees could differ from the one shown.
    let clean = !url
        .chars()
        .any(|c| c == '\\' || c.is_whitespace() || c.is_control() || is_invisible_format(c));
    if url.len() > MAX_URL || !clean {
        return false;
    }
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    let authority = rest.find(['/', '?', '#']).map_or(rest, |i| &rest[..i]);
    let host_port = authority
        .rfind('@')
        .map_or(authority, |i| &authority[i + 1..]);
    let (host, port) = if host_port.starts_with('[') {
        match host_port.find(']') {
            Some(end) if end > 1 => host_port.split_at(end + 1),
            _ => return false,
        }
    } else {
        host_port
            .find(':')
            .map_or((host_port, ""), |i| host_port.split_at(i))
    };
    let port_ok = match port.strip_prefix(':') {
        Some(digits) => digits.len() <= 5 && digits.bytes().all(|b| b.is_ascii_digit()),
        None => port.is_empty(),
    };
    !host.is_empty() && port_ok
}

#[cfg(windows)]
const UNSAFE_HELPER_CHARS: &str = "\"$`!%^&";
#[cfg(not(windows))]
const UNSAFE_HELPER_CHARS: &str = "\"\\$`";

/// Folders that change between launches; the agent's configuration keeps the path for good.
const MOVING_FOLDERS: [&str; 2] = ["/.mount_", "/AppTranslocation/"];

/// The agent runs `headersHelper` through a shell, so the quoted path must not break out.
fn helper_text(helper: &Path) -> Result<&str, InvalidInput> {
    helper
        .to_str()
        .filter(|t| {
            !t.is_empty()
                && !t
                    .chars()
                    .any(|c| c.is_control() || UNSAFE_HELPER_CHARS.contains(c))
                && !MOVING_FOLDERS.iter().any(|m| t.contains(m))
        })
        .ok_or(BAD_HELPER)
}

/// The server JSON for `mcp add-json`: secrets are reached through `helper` and the keychain
/// `entry`, which must be given exactly when the spec names any.
pub fn add_json(spec: &McpSpec, entry: Option<&str>, helper: &Path) -> Result<Value, InvalidInput> {
    spec.validate()?;
    let wrapper = match (spec.names().is_empty(), entry) {
        (true, None) => None,
        (false, Some(id)) if is_mcp_entry_id(id) => Some((id, helper_text(helper)?)),
        _ => return Err(MISMATCH),
    };
    Ok(match (spec, wrapper) {
        (McpSpec::Stdio { command, args, .. }, None) => {
            json!({ "type": "stdio", "command": command, "args": args })
        }
        (McpSpec::Stdio { command, args, .. }, Some((id, helper))) => {
            let mut wrapped = vec!["run", id, "--", command.as_str()];
            wrapped.extend(args.iter().map(String::as_str));
            json!({ "type": "stdio", "command": helper, "args": wrapped })
        }
        (McpSpec::Http { url, .. }, wrapper) => web("http", url, wrapper),
        (McpSpec::Sse { url, .. }, wrapper) => web("sse", url, wrapper),
    })
}

fn web(kind: &str, url: &str, wrapper: Option<(&str, &str)>) -> Value {
    let mut out = json!({ "type": kind, "url": url });
    if let Some((id, helper)) = wrapper {
        out["headersHelper"] = Value::String(format!("\"{helper}\" headers {id}"));
    }
    out
}

const KNOWN_KEYS: [&str; 6] = ["type", "command", "args", "env", "url", "headers"];

/// Splits one pasted server object into a names-only spec and the values for the keychain.
pub fn split_json(pasted: &str) -> Result<(McpSpec, McpSecrets), InvalidInput> {
    let value: Value = serde_json::from_str(pasted).map_err(|_| NOT_OBJECT)?;
    let object = value.as_object().ok_or(NOT_OBJECT)?;
    if object.keys().any(|k| !KNOWN_KEYS.contains(&k.as_str())) {
        return Err(UNKNOWN_FIELDS);
    }
    let kind = match object.get("type") {
        Some(Value::String(t)) => t.as_str(),
        Some(_) => return Err(BAD_TYPE),
        None if object.contains_key("command") => "stdio",
        None => return Err(BAD_TYPE),
    };
    let only = |allowed: &[&str]| {
        object
            .keys()
            .all(|k| k == "type" || allowed.contains(&k.as_str()))
    };
    let (spec, secrets) = match kind {
        "stdio" => {
            if !only(&["command", "args", "env"]) {
                return Err(UNKNOWN_FIELDS);
            }
            let command = string_field(object, "command")?;
            let args = match object.get("args") {
                Some(Value::Array(items)) => items
                    .iter()
                    .map(|v| v.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()
                    .ok_or(WRONG_SHAPE)?,
                Some(_) => return Err(WRONG_SHAPE),
                None => Vec::new(),
            };
            let env = string_map(object, "env")?;
            let env_names = env.keys().cloned().collect();
            let secrets = McpSecrets {
                env,
                headers: BTreeMap::new(),
            };
            let spec = McpSpec::Stdio {
                command,
                args,
                env_names,
            };
            (spec, secrets)
        }
        "http" | "sse" => {
            if !only(&["url", "headers"]) {
                return Err(UNKNOWN_FIELDS);
            }
            let url = string_field(object, "url")?;
            let headers = string_map(object, "headers")?;
            let header_names = headers.keys().cloned().collect();
            let secrets = McpSecrets {
                env: BTreeMap::new(),
                headers,
            };
            let spec = if kind == "http" {
                McpSpec::Http { url, header_names }
            } else {
                McpSpec::Sse { url, header_names }
            };
            (spec, secrets)
        }
        _ => return Err(BAD_TYPE),
    };
    spec.validate()?;
    if !secrets.is_sendable() {
        return Err(UNSENDABLE);
    }
    Ok((spec, secrets))
}

fn string_field(object: &Map<String, Value>, key: &str) -> Result<String, InvalidInput> {
    match object.get(key) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(WRONG_SHAPE),
        None => Ok(String::new()),
    }
}

fn string_map(
    object: &Map<String, Value>,
    key: &str,
) -> Result<BTreeMap<String, String>, InvalidInput> {
    match object.get(key) {
        None => Ok(BTreeMap::new()),
        Some(Value::Object(map)) => map
            .iter()
            .map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
            .collect::<Option<BTreeMap<_, _>>>()
            .ok_or(WRONG_SHAPE),
        Some(_) => Err(WRONG_SHAPE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_and_ports() {
        for ok in [
            "http://[::1]:8080/x",
            "HTTPS://user:pw@host.example.invalid",
            "http://h:/",
            "https://h?q=1",
        ] {
            assert!(is_web_address(ok), "{ok}");
        }
        for bad in [
            "http://[::1/x",
            "http://[]/x",
            "http://h:80a/",
            "http://h:123456/",
            "http://[::1]x/",
            "http://user@/x",
            "https://h\u{202e}x",
            "http://evil.example.invalid\\@good.example.invalid/",
        ] {
            assert!(!is_web_address(bad), "{bad}");
        }
    }

    #[test]
    fn debug_hides_args_and_url_secrets() {
        let spec = McpSpec::Stdio {
            command: "npx".into(),
            args: vec!["--token".into(), "fake-secret-qzvw".into()],
            env_names: vec!["A".into()],
        };
        let text = format!("{spec:?}");
        assert!(!text.contains("qzvw") && text.contains("<2>"), "{text}");
        for spec in [
            McpSpec::Http {
                url: "https://u:fake-pass-long@h.example.invalid/p?token=fake-secret-qzvw".into(),
                header_names: vec![],
            },
            McpSpec::Sse {
                url: "https://h.example.invalid/p#fake-secret-qzvw".into(),
                header_names: vec!["X".into()],
            },
        ] {
            let text = format!("{spec:?}");
            assert!(!text.contains("qzvw") && !text.contains("pass"), "{text}");
            assert!(text.contains("h.example.invalid/p?***"), "{text}");
        }
    }

    #[test]
    fn unsafe_helper_refused() {
        let spec = McpSpec::Http {
            url: "https://h.example.invalid".into(),
            header_names: vec!["A".into()],
        };
        let id = "mcp-0123456789abcdef01234567";
        for bad in [
            "/opt/a\"b/h",
            "/opt/$x/h",
            "/opt/`x`/h",
            "",
            "/opt/a\nb",
            "/tmp/.mount_PerounAbc/usr/bin/peroun-mcp-env",
            "/private/var/folders/x/AppTranslocation/1/d/Peroun.app/Contents/MacOS/peroun-mcp-env",
        ] {
            assert_eq!(
                add_json(&spec, Some(id), Path::new(bad)),
                Err(BAD_HELPER),
                "{bad:?}"
            );
        }
        let plain = McpSpec::Http {
            url: "https://h.example.invalid".into(),
            header_names: vec![],
        };
        assert!(add_json(&plain, None, Path::new("/opt/$x/h")).is_ok());
    }

    #[test]
    fn paste_shapes_refused() {
        for (paste, err) in [
            ("not json", NOT_OBJECT),
            (
                r#"{"type":"ws","url":"https://h.example.invalid"}"#,
                BAD_TYPE,
            ),
            (r#"{"type":5,"command":"x"}"#, BAD_TYPE),
            (r#"{"url":"https://h.example.invalid"}"#, BAD_TYPE),
            (r#"{"command":5}"#, WRONG_SHAPE),
            (r#"{"command":"x","args":"a"}"#, WRONG_SHAPE),
            (r#"{"command":"x","args":[1]}"#, WRONG_SHAPE),
            (r#"{"command":"x","env":{"A":1}}"#, WRONG_SHAPE),
            (r#"{"command":"x","env":[]}"#, WRONG_SHAPE),
            (r#"{"type":"http","url":5}"#, WRONG_SHAPE),
            (
                r#"{"type":"http","url":"https://h.example.invalid","env":{}}"#,
                UNKNOWN_FIELDS,
            ),
            (r#"{"command":"x","headers":{}}"#, UNKNOWN_FIELDS),
            (r#"{"type":"sse"}"#, BAD_URL),
            (r#"{"type":"stdio"}"#, BAD_PROGRAM),
            (
                r#"{"type":"http","url":"https://h.example.invalid","headers":{"A":"1","a":"2"}}"#,
                TWICE,
            ),
            (r#"{"command":"x","env":{"A":"a\u0000b"}}"#, UNSENDABLE),
            (
                r#"{"type":"http","url":"https://h.example.invalid","headers":{"A":"a\r\nB: c"}}"#,
                UNSENDABLE,
            ),
        ] {
            assert_eq!(split_json(paste).map(|_| ()), Err(err), "{paste}");
        }
    }
}
