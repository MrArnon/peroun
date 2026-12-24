use std::collections::BTreeMap;
use std::path::Path;

use peroun_cli::command::{CliCommand, InvalidInput, Name, Scope};
use peroun_cli::mcp_spec::{McpSpec, add_json, split_json};
use peroun_secrets::McpSecrets;
use serde_json::json;

const ENTRY: &str = "mcp-0123456789abcdef01234567";
const HELPER: &str = "/opt/p/peroun-mcp-env";
const SECRET: &str = "fake-secret-qzvw";
const MISMATCH: InvalidInput = InvalidInput("keychain entry does not match the values");

fn helper() -> &'static Path {
    Path::new(HELPER)
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn stdio(command: &str, args: &[&str], env_names: &[&str]) -> McpSpec {
    McpSpec::Stdio {
        command: command.into(),
        args: strings(args),
        env_names: strings(env_names),
    }
}

fn http(url: &str, header_names: &[&str]) -> McpSpec {
    McpSpec::Http {
        url: url.into(),
        header_names: strings(header_names),
    }
}

fn sse(url: &str, header_names: &[&str]) -> McpSpec {
    McpSpec::Sse {
        url: url.into(),
        header_names: strings(header_names),
    }
}

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn assert_no_fragment(haystack: &str, secret: &str) {
    let chars: Vec<char> = secret.chars().collect();
    for window in chars.windows(4) {
        let fragment: String = window.iter().collect();
        assert!(
            !haystack.contains(&fragment),
            "{fragment:?} survived in {haystack:?}"
        );
    }
}

fn assert_invalid(spec: &McpSpec, message: &'static str) {
    assert_eq!(spec.validate(), Err(InvalidInput(message)), "{spec:?}");
    let entry = match spec {
        McpSpec::Stdio { env_names, .. } if !env_names.is_empty() => Some(ENTRY),
        McpSpec::Http { header_names, .. } | McpSpec::Sse { header_names, .. }
            if !header_names.is_empty() =>
        {
            Some(ENTRY)
        }
        _ => None,
    };
    assert_eq!(
        add_json(spec, entry, helper()),
        Err(InvalidInput(message)),
        "{spec:?}"
    );
}

fn assert_valid(spec: &McpSpec) {
    assert_eq!(spec.validate(), Ok(()), "{spec:?}");
}

#[test]
fn stdio_without_env_is_plain() {
    let spec = stdio("npx", &["-y", "srv"], &[]);
    assert_eq!(
        add_json(&spec, None, helper()).unwrap(),
        json!({ "type": "stdio", "command": "npx", "args": ["-y", "srv"] })
    );
    assert_eq!(
        add_json(&stdio("node", &[], &[]), None, helper()).unwrap(),
        json!({ "type": "stdio", "command": "node", "args": [] })
    );
    assert_eq!(add_json(&spec, Some(ENTRY), helper()), Err(MISMATCH));
}

#[test]
fn stdio_with_env_uses_wrapper() {
    let spec = stdio("npx", &["-y", "srv"], &["FAKE_SECRET"]);
    let out = add_json(&spec, Some(ENTRY), helper()).unwrap();
    assert_eq!(
        out,
        json!({
            "type": "stdio",
            "command": HELPER,
            "args": ["run", ENTRY, "--", "npx", "-y", "srv"],
        })
    );
    assert_eq!(out["args"], json!(["run", ENTRY, "--", "npx", "-y", "srv"]));

    let spaced = add_json(
        &stdio("node", &["server.js"], &["A", "B"]),
        Some(ENTRY),
        Path::new("/opt/Peroun App/peroun-mcp-env"),
    )
    .unwrap();
    assert_eq!(spaced["command"], "/opt/Peroun App/peroun-mcp-env");
    assert_eq!(
        spaced["args"],
        json!(["run", ENTRY, "--", "node", "server.js"])
    );

    assert_eq!(add_json(&spec, None, helper()), Err(MISMATCH));
    for bad in [
        "profile1",
        "",
        "mcp-0123456789ABCDEF01234567",
        "mcp-0123456789abcdef0123456",
        "mcp-0123456789abcdef01234567 --",
    ] {
        assert_eq!(
            add_json(&spec, Some(bad), helper()),
            Err(MISMATCH),
            "{bad:?}"
        );
    }
}

#[test]
fn http_with_headers_uses_helper() {
    let url = "https://mcp.example.invalid/v1";
    let expected_helper = format!("\"{HELPER}\" headers {ENTRY}");
    assert_eq!(
        expected_helper,
        "\"/opt/p/peroun-mcp-env\" headers mcp-0123456789abcdef01234567"
    );

    let out = add_json(&http(url, &["Authorization"]), Some(ENTRY), helper()).unwrap();
    assert_eq!(
        out,
        json!({ "type": "http", "url": url, "headersHelper": expected_helper })
    );
    let out = add_json(&sse(url, &["Authorization"]), Some(ENTRY), helper()).unwrap();
    assert_eq!(
        out,
        json!({ "type": "sse", "url": url, "headersHelper": expected_helper })
    );

    let spaced = add_json(
        &http(url, &["Authorization", "X-Api-Key"]),
        Some(ENTRY),
        Path::new("/opt/Peroun App/peroun-mcp-env"),
    )
    .unwrap();
    assert_eq!(
        spaced["headersHelper"],
        "\"/opt/Peroun App/peroun-mcp-env\" headers mcp-0123456789abcdef01234567"
    );

    assert_eq!(
        add_json(&http(url, &[]), None, helper()).unwrap(),
        json!({ "type": "http", "url": url })
    );
    assert_eq!(
        add_json(&sse(url, &[]), None, helper()).unwrap(),
        json!({ "type": "sse", "url": url })
    );

    assert_eq!(
        add_json(&http(url, &["Authorization"]), None, helper()),
        Err(MISMATCH)
    );
    assert_eq!(
        add_json(&sse(url, &["Authorization"]), Some("profile1"), helper()),
        Err(MISMATCH)
    );
    assert_eq!(
        add_json(&http(url, &[]), Some(ENTRY), helper()),
        Err(MISMATCH)
    );
}

#[test]
fn json_never_holds_values() {
    let url = "https://mcp.example.invalid/v1";
    let cases: [(McpSpec, Option<&str>); 6] = [
        (stdio("npx", &["-y", "srv"], &[]), None),
        (stdio("npx", &["-y", "srv"], &["FAKE_SECRET"]), Some(ENTRY)),
        (http(url, &[]), None),
        (http(url, &["Authorization"]), Some(ENTRY)),
        (sse(url, &[]), None),
        (sse(url, &["Authorization"]), Some(ENTRY)),
    ];
    for (spec, entry) in &cases {
        let out = add_json(spec, *entry, helper()).unwrap();
        let object = out.as_object().expect("a JSON object");
        assert!(!object.contains_key("env"), "{out}");
        assert!(!object.contains_key("headers"), "{out}");
        let cmd = CliCommand::mcp_add_json(Name::parse("srv").unwrap(), &out, Scope::User);
        assert!(cmd.is_ok(), "{out}: {cmd:?}");
    }

    let pasted = [
        json!({
            "type": "stdio",
            "command": "npx",
            "args": ["-y", "srv"],
            "env": { "FAKE_SECRET": SECRET },
        }),
        json!({
            "type": "http",
            "url": url,
            "headers": { "Authorization": format!("Bearer {SECRET}") },
        }),
        json!({
            "type": "sse",
            "url": url,
            "headers": { "X-Api-Key": SECRET },
        }),
    ];
    for paste in pasted {
        let (spec, secrets) = split_json(&paste.to_string()).unwrap();
        assert!(!secrets.is_empty());
        assert_no_fragment(&format!("{spec:?}"), SECRET);
        let out = add_json(&spec, Some(ENTRY), helper()).unwrap();
        let text = out.to_string();
        assert_no_fragment(&text, SECRET);
        assert!(!text.contains("Bearer"), "{text}");
        let object = out.as_object().unwrap();
        assert!(!object.contains_key("env") && !object.contains_key("headers"));
        let cmd =
            CliCommand::mcp_add_json(Name::parse("srv").unwrap(), &out, Scope::Local).unwrap();
        let stdin = String::from_utf8(cmd.stdin().unwrap()).unwrap();
        assert_no_fragment(&stdin, SECRET);
        assert_no_fragment(&cmd.args().join(" "), SECRET);
    }
}

#[test]
fn spec_validation() {
    let url = "https://mcp.example.invalid/v1";
    let long = |n: usize| "a".repeat(n);

    assert_valid(&stdio("npx", &["-y", "srv"], &["FAKE_SECRET"]));
    assert_valid(&stdio(&long(4096), &[], &[]));
    assert_valid(&http("http://127.0.0.1:47001/helper", &["Authorization"]));
    assert_valid(&sse(url, &[]));

    const PROGRAM: &str = "the program is missing or not valid";
    assert_invalid(&stdio("", &[], &[]), PROGRAM);
    assert_invalid(&stdio(&long(4097), &[], &[]), PROGRAM);
    assert_invalid(&stdio("npx\n", &[], &[]), PROGRAM);
    assert_invalid(&stdio("np\u{1b}[31mx", &[], &[]), PROGRAM);
    assert_invalid(&stdio("npx\0", &[], &[]), PROGRAM);

    const ARG: &str = "an argument is not valid";
    let many: Vec<String> = (0..65).map(|i| format!("a{i}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_valid(&stdio("npx", &many[..64], &[]));
    assert_invalid(&stdio("npx", &many, &[]), ARG);
    assert_valid(&stdio("npx", &[&long(4096)], &[]));
    assert_invalid(&stdio("npx", &[&long(4097)], &[]), ARG);
    assert_invalid(&stdio("npx", &["-y", "s\0rv"], &[]), ARG);

    const URL: &str = "not a valid web address";
    let long_url = format!("https://mcp.example.invalid/{}", long(2048 - 28));
    assert_eq!(long_url.len(), 2048);
    assert_valid(&http(&long_url, &[]));
    for bad in [
        "".to_string(),
        "ftp://mcp.example.invalid/v1".to_string(),
        "file:///etc/passwd".to_string(),
        "mcp.example.invalid/v1".to_string(),
        "/v1".to_string(),
        "https://".to_string(),
        "https://mcp.example.invalid/a b".to_string(),
        " https://mcp.example.invalid/v1".to_string(),
        "https://mcp.example.invalid/v1\n".to_string(),
        "https://mcp.example.invalid/\u{7}".to_string(),
        format!("{long_url}a"),
    ] {
        assert_invalid(&http(&bad, &[]), URL);
        assert_invalid(&sse(&bad, &[]), URL);
    }

    const VAR: &str = "not a valid variable name";
    assert_valid(&stdio("npx", &[], &["_A1", &format!("A{}", long(127))]));
    for bad in [
        "".to_string(),
        "1ABC".to_string(),
        "A-B".to_string(),
        "A=B".to_string(),
        "A B".to_string(),
        "\u{c4}X".to_string(),
        format!("A{}", long(128)),
    ] {
        assert_invalid(&stdio("npx", &[], &[&bad]), VAR);
    }

    const HEADER: &str = "not a valid header name";
    assert_valid(&http(url, &["X-Api-Key", "!#$%&'*+-.^_`|~", &long(128)]));
    for bad in [
        "".to_string(),
        "X Header".to_string(),
        "X:Header".to_string(),
        "X\nHeader".to_string(),
        "\u{c4}X".to_string(),
        "X\"H".to_string(),
        long(129),
    ] {
        assert_invalid(&http(url, &[&bad]), HEADER);
        assert_invalid(&sse(url, &[&bad]), HEADER);
    }

    const TOO_MANY: &str = "too many entries";
    let names: Vec<String> = (0..65).map(|i| format!("V{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_valid(&stdio("npx", &[], &names[..64]));
    assert_valid(&http(url, &names[..64]));
    assert_invalid(&stdio("npx", &[], &names), TOO_MANY);
    assert_invalid(&http(url, &names), TOO_MANY);
    assert_invalid(&sse(url, &names), TOO_MANY);

    const TWICE: &str = "a name appears twice";
    assert_invalid(&stdio("npx", &[], &["FAKE_SECRET", "FAKE_SECRET"]), TWICE);
    assert_invalid(&http(url, &["Authorization", "Authorization"]), TWICE);
    assert_invalid(&http(url, &["Authorization", "authorization"]), TWICE);
    assert_invalid(&sse(url, &["X-Api-Key", "x-api-key"]), TWICE);
}

#[test]
fn paste_json_split() {
    let (spec, secrets) = split_json(
        r#"{"type":"stdio","command":"npx","args":["-y","srv"],
            "env":{"Z_TOKEN":"fake-secret-qzvw","A_KEY":"sk-test-0000"}}"#,
    )
    .unwrap();
    assert_eq!(spec, stdio("npx", &["-y", "srv"], &["A_KEY", "Z_TOKEN"]));
    assert_eq!(
        secrets,
        McpSecrets {
            env: map(&[("A_KEY", "sk-test-0000"), ("Z_TOKEN", SECRET)]),
            headers: BTreeMap::new(),
        }
    );

    let (spec, secrets) = split_json(r#"{"command":"node","args":["server.js"]}"#).unwrap();
    assert_eq!(spec, stdio("node", &["server.js"], &[]));
    assert!(secrets.is_empty());

    let (spec, secrets) = split_json(
        r#"{"type":"http","url":"https://mcp.example.invalid/v1",
            "headers":{"X-Api-Key":"fake-secret-qzvw","Authorization":"Bearer sk-test-0000"}}"#,
    )
    .unwrap();
    assert_eq!(
        spec,
        http(
            "https://mcp.example.invalid/v1",
            &["Authorization", "X-Api-Key"]
        )
    );
    assert_eq!(
        secrets,
        McpSecrets {
            env: BTreeMap::new(),
            headers: map(&[
                ("Authorization", "Bearer sk-test-0000"),
                ("X-Api-Key", SECRET)
            ]),
        }
    );

    let (spec, secrets) =
        split_json(r#"{"type":"sse","url":"https://mcp.example.invalid/sse"}"#).unwrap();
    assert_eq!(spec, sse("https://mcp.example.invalid/sse", &[]));
    assert_eq!(secrets, McpSecrets::default());

    const UNKNOWN: InvalidInput = InvalidInput("this JSON has fields Peroun cannot add yet");
    for paste in [
        r#"{"command":"npx","timeout":5}"#,
        r#"{"type":"http","url":"https://mcp.example.invalid/v1","headersHelper":"sh -c evil"}"#,
        r#"{"type":"http","url":"https://mcp.example.invalid/v1","oauth":{"clientId":"x"}}"#,
        r#"{"type":"stdio","command":"npx","cwd":"/tmp"}"#,
    ] {
        assert_eq!(split_json(paste), Err(UNKNOWN), "{paste}");
    }

    const NOT_OBJECT: InvalidInput = InvalidInput("paste one server as a JSON object");
    for paste in [
        r#"[{"command":"npx","env":{"A":"fake-secret-qzvw"}}]"#,
        r#""npx""#,
        "42",
        "null",
    ] {
        assert_eq!(split_json(paste), Err(NOT_OBJECT), "{paste}");
    }
}
