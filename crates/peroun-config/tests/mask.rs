use peroun_cli::mcp::{MASK, redact_args};
use peroun_config::check::code_keys;
use peroun_config::document::parse;
use peroun_config::mask::{is_masked, mask, mask_words, masked_text};
use peroun_config::{Edit, Problem};
use serde_json::json;

const JWT: &str = "eyJGQUtFIjoiMCJ9.eyJGQUtFIjoiMCJ9.RkFLRV9TSUdOQVRVUkU";
const FIXTURE_SECRETS: &[&str] = &[
    "FAKE_TOKEN_0000000000000000",
    "FAKE_TOKEN_0000",
    "sample:FAKE",
];

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/../../fixtures/config/settings/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

// Plan 3's word rule applied to the whitespace-separated words, the whitespace kept as it was.
fn by_words(text: &str) -> String {
    let mut runs: Vec<(bool, String)> = Vec::new();
    for c in text.chars() {
        let space = c.is_whitespace();
        match runs.last_mut() {
            Some((s, run)) if *s == space => run.push(c),
            _ => runs.push((space, c.to_string())),
        }
    }
    let words: Vec<String> = runs.iter().filter(|r| !r.0).map(|r| r.1.clone()).collect();
    let mut masked = redact_args(&words).into_iter();
    runs.into_iter()
        .map(|(space, run)| if space { run } else { masked.next().unwrap() })
        .collect()
}

fn shape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_whitespace() {
            out.push(c);
        } else if !out.ends_with('w') {
            out.push('w');
        }
    }
    out
}

#[test]
fn secret_names_and_values_are_masked() {
    let value = json!({
        "env": {
            "API_TOKEN": "sample-value-one",
            "PASSWORD": "sample-value-two",
            "SAMPLE_PLAIN_NAME": JWT,
            "SAMPLE_LINK": "https://sample:FAKE_PASS_0000@127.0.0.1/",
            "PATH": "/usr/bin:/bin"
        },
        "apiKeyHelper": JWT,
        "model": "sample-model",
        "statusLine": { "type": "command", "command": "echo sample", "padding": 2 }
    });
    let out = mask(&value);
    for name in ["API_TOKEN", "PASSWORD", "SAMPLE_PLAIN_NAME", "SAMPLE_LINK"] {
        assert_eq!(out["env"][name], json!(MASK), "{name}");
    }
    assert_eq!(out["env"]["PATH"], json!("/usr/bin:/bin"));
    assert_eq!(out["apiKeyHelper"], json!(MASK));
    assert_eq!(out["model"], json!("sample-model"));
    assert_eq!(out["statusLine"], value["statusLine"]);
    let text = out.to_string();
    for secret in [
        "sample-value-one",
        "sample-value-two",
        JWT,
        "FAKE_PASS_0000",
    ] {
        assert!(!text.contains(secret), "{secret}");
    }
    assert!(is_masked(&out));
    assert!(!is_masked(&json!({ "env": { "PATH": "/usr/bin:/bin" } })));
}

#[test]
fn masked_text_hides_every_secret() {
    let text = fixture("secrets.json");
    let doc = parse(&text).unwrap();
    let shown = masked_text(&doc);
    for secret in FIXTURE_SECRETS {
        assert!(text.contains(secret), "{secret}");
        assert!(!shown.contains(secret), "{secret}");
    }
    let hidden = serde_json::to_string(MASK).unwrap();
    let mut want = text.clone();
    for value in [
        "\"FAKE_TOKEN_0000000000000000\"",
        "\"https://sample:FAKE_TOKEN_0000@127.0.0.1/\"",
        "\"Bearer FAKE_TOKEN_0000000000000000\"",
    ] {
        assert_eq!(want.matches(value).count(), 1, "{value}");
        want = want.replace(value, &hidden);
    }
    assert_eq!(shown, want);
    assert_eq!(parse(&shown).unwrap().value(), &mask(doc.value()));

    let words = "{\n  \"statusLine\": {\"type\": \"command\", \"command\": \"sample --token  FAKE_TOKEN_0001 -v\"},\n  \"n\": 1.0\n}\n";
    let shown = masked_text(&parse(words).unwrap());
    let partly = serde_json::to_string(&by_words("sample --token  FAKE_TOKEN_0001 -v")).unwrap();
    assert!(!shown.contains("FAKE_TOKEN_0001"), "{shown}");
    let at = words.find("\"sample --token").unwrap();
    let end = words.find(" -v\"").unwrap() + " -v\"".len();
    assert_eq!(shown, format!("{}{partly}{}", &words[..at], &words[end..]));

    for name in ["indent-two.json", "crlf.json", "bom.json", "code-keys.json"] {
        let text = fixture(name);
        let doc = parse(&text).unwrap();
        if !is_masked(&mask(doc.value())) {
            assert_eq!(masked_text(&doc), text, "{name}");
        }
    }
}

#[test]
fn embedded_secrets_are_masked_by_word() {
    let cases = [
        (
            json!({ "hooks": { "PreToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command",
                "command": format!("curl  -H \"Authorization: Bearer {JWT}\"\thttp://127.0.0.1:9/") }] }] } }),
            format!("curl  -H \"Authorization: Bearer {JWT}\"\thttp://127.0.0.1:9/"),
            JWT,
        ),
        (
            json!({ "statusLine": { "type": "command", "command": "sample-status --token  FAKE_TOKEN_0002 -v" } }),
            "sample-status --token  FAKE_TOKEN_0002 -v".to_string(),
            "FAKE_TOKEN_0002",
        ),
        (
            json!({ "permissions": { "allow": ["Bash(curl https://sample:FAKE_PASS_0003@127.0.0.1/x)"] } }),
            "Bash(curl https://sample:FAKE_PASS_0003@127.0.0.1/x)".to_string(),
            "FAKE_PASS_0003",
        ),
        (
            json!({ "apiKeyHelper": "env API_KEY=FAKE_VALUE_0004 sample-helper" }),
            "env API_KEY=FAKE_VALUE_0004 sample-helper".to_string(),
            "FAKE_VALUE_0004",
        ),
    ];
    for (value, text, secret) in cases {
        let out = mask_words(&text);
        assert_eq!(out, by_words(&text));
        assert!(!out.contains(secret), "{out}");
        assert!(out.contains(MASK), "{out}");
        assert_eq!(shape(&out), shape(&text), "{out}");
        let first = text.split_whitespace().next().unwrap();
        assert!(out.starts_with(first), "{out}");
        let masked = mask(&value);
        assert!(is_masked(&masked), "{text}");
        assert!(!masked.to_string().contains(secret), "{text}");
    }
    assert_eq!(mask_words("echo  sample\tplain"), "echo  sample\tplain");
    assert!(!is_masked(&json!("plain")));
    assert!(!is_masked(&mask(
        &json!({ "model": "sample-model", "n": [1, true, null] })
    )));
    assert!(is_masked(&json!(["plain", { "a": format!("x {MASK}") }])));
}

#[test]
fn debug_holds_no_value() {
    let text = fixture("secrets.json");
    let doc = parse(&text).unwrap();
    let path = |parts: &[&str]| parts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let problem = Problem {
        path: "env.SAMPLE_API_KEY".to_string(),
        message: "FAKE_TOKEN_0000000000000000 is not allowed here".to_string(),
    };
    let edits = [
        Edit::Set(
            path(&["env", "SAMPLE_API_KEY"]),
            json!("FAKE_TOKEN_0000000000000000"),
        ),
        Edit::Insert(
            path(&["permissions", "allow"]),
            0,
            json!("Bash(FAKE_TOKEN_0000)"),
        ),
        Edit::Set(
            path(&["sample"]),
            json!({ "url": "https://sample:FAKE_TOKEN_0000@127.0.0.1/" }),
        ),
    ];
    let keys = code_keys(&json!({ "apiKeyHelper": "echo FAKE_TOKEN_0000000000000000" }));
    assert!(!keys.is_empty());
    let mut printed = vec![
        format!("{doc:?}"),
        format!("{doc:#?}"),
        format!("{problem:?}"),
        format!("{keys:?}"),
    ];
    printed.extend(edits.iter().map(|e| format!("{e:?}")));
    for out in &printed {
        for secret in FIXTURE_SECRETS {
            assert!(!out.contains(secret), "{secret} in a Debug print");
        }
        assert!(!out.contains("Bearer"), "a value in a Debug print");
    }
    assert!(printed[2].contains("env.SAMPLE_API_KEY"));
}
