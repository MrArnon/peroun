use peroun_cli::mcp::{
    MASK, McpServer, holds_secret, parse_mcp_get, parse_mcp_list, redact_args, redact_detail,
    redact_url,
};

fn strs(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

/// No run of five characters (or the whole secret, when shorter) survives.
fn assert_gone(out: &str, secret: &str) {
    let chars: Vec<char> = secret.chars().collect();
    let width = chars.len().min(5);
    for window in chars.windows(width) {
        let piece: String = window.iter().collect();
        assert!(
            !out.contains(&piece),
            "{piece:?} of {secret:?} survives in {out:?}"
        );
    }
}

fn one_arg(arg: &str) -> String {
    let out = redact_args(&strs(&[arg]));
    assert_eq!(out.len(), 1, "{out:?}");
    out.into_iter().next().unwrap()
}

/// An argument that holds `secret`: masked, and counted as a secret.
fn arg_hides(arg: &str, secret: &str) -> String {
    let out = one_arg(arg);
    assert_gone(&out, secret);
    assert!(holds_secret(None, &strs(&[arg])), "{arg:?}");
    out
}

fn detail_hides(text: &str, secret: &str) -> String {
    let out = redact_detail(text);
    assert_gone(&out, secret);
    out
}

fn list_row(line: &str) -> McpServer {
    let list = parse_mcp_list(&format!("{line}\n"));
    assert_eq!(list.servers.len(), 1, "{list:?}");
    list.servers.into_iter().next().unwrap()
}

fn row_hides(line: &str, secret: &str) {
    let row = list_row(line);
    assert_gone(&format!("{row:?}"), secret);
    assert_gone(&serde_json::to_string(&row).unwrap(), secret);
}

fn get_hides(body: &str, secret: &str) -> peroun_cli::mcp::McpServerDetails {
    let text = format!("demo:\n  Scope: User config\n  Type: stdio\n{body}");
    let details = parse_mcp_get(&text).unwrap();
    assert_gone(&format!("{details:?}"), secret);
    assert_gone(&serde_json::to_string(&details).unwrap(), secret);
    details
}

#[test]
fn flag_value_after_a_colon() {
    assert_eq!(
        arg_hides("--token:colon-secret", "colon-secret"),
        "--token:•••"
    );
    assert_eq!(
        redact_args(&strs(&["--password:x"])),
        strs(&["--password:•••"])
    );
    assert!(holds_secret(None, &strs(&["--password:x"])));
}

#[test]
fn header_flag_with_attached_value() {
    arg_hides("-HX-Api-Key:inline-secret", "inline-secret");
    arg_hides("-HX-Demo:inline-header-secret", "inline-header-secret");
}

#[test]
fn flag_and_value_in_one_argument() {
    assert_eq!(
        arg_hides("--token\tfake-tab-value", "fake-tab-value"),
        "--token\t•••"
    );
    assert_eq!(
        arg_hides("--token fake-space-value", "fake-space-value"),
        "--token •••"
    );
    assert_eq!(
        redact_args(&strs(&[
            "--token fake-part-one",
            "fake-part-two",
            "-v",
            "x"
        ])),
        strs(&["--token •••", MASK, "-v", "x"])
    );
}

#[test]
fn list_target_flag_after_a_colon() {
    row_hides(
        "t: node srv --password:colon-secret - ✔ Connected",
        "colon-secret",
    );
}

#[test]
fn padded_token_loses_its_body() {
    let token = "ZmFrZXNlY3JldHRva2VuMDAwMDAwMDAwMDAwMDA=";
    assert_eq!(one_arg(token), MASK);
    assert_gone(
        &redact_detail(token),
        "ZmFrZXNlY3JldHRva2VuMDAwMDAwMDAwMDAwMDA",
    );
    detail_hides(
        "invalid credentials dXNlcjpwYXNzd29yZA==",
        "dXNlcjpwYXNzd29yZA",
    );
}

#[test]
fn every_url_in_a_word() {
    let out = arg_hides(
        "https://h.invalid/a,https://u:inner-pass@x.invalid/",
        "inner-pass",
    );
    assert_eq!(out, "https://h.invalid/a,https://•••@x.invalid/");
    let json = r#"{"a":"https://h.invalid/x","b":"https://u:inner-pass@h2.invalid/"}"#;
    arg_hides(json, "inner-pass");
    detail_hides(json, "inner-pass");
    let out = arg_hides("https://h.invalid/redirect/https://u:p@x.invalid/", "u:p@");
    assert!(out.contains("•••@x.invalid"), "{out}");
}

#[test]
fn every_url_in_a_list_target() {
    row_hides(
        "t: https://h.invalid/a,https://u:inner-pass@x.invalid/ (HTTP) - ✘ Failed to connect",
        "inner-pass",
    );
}

#[test]
fn password_holding_a_slash() {
    assert_eq!(
        redact_url("postgresql://admin:pa/ss@db.invalid/app"),
        "postgresql://•••@db.invalid/app"
    );
    arg_hides(
        "postgresql://admin:fake/slash-pass@db.invalid/app",
        "slash-pass",
    );
    assert!(holds_secret(
        Some("postgresql://admin:pa/ss@db.invalid/app"),
        &[]
    ));
    for plain in ["https://h.invalid:8443/@scope/pkg", "https://h.invalid/@me"] {
        assert_eq!(redact_url(plain), plain);
        assert!(!holds_secret(Some(plain), &[]), "{plain}");
    }
}

#[test]
fn quoted_and_json_wrapped_flags() {
    detail_hides("\"--token=quoted-secret\"", "quoted-secret");
    detail_hides("'--api-key' q-secret", "q-secret");
    arg_hides(r#"{"args":["--api-key=json-secret"]}"#, "json-secret");
    detail_hides(r#"{"args":["--api-key=json-secret"]}"#, "json-secret");
    let details = get_hides(
        "  Command: node\n  Args: /srv.mjs \"--token=quoted-secret\"\n",
        "quoted-secret",
    );
    assert_eq!(details.args[0], "/srv.mjs");
}

#[test]
fn tokens_behind_brackets() {
    for (text, secret) in [
        ("[ghp_fakeFAKEfake0000]", "fakeFAKEfake0000"),
        ("{ghp_fakeFAKEfake0000}", "fakeFAKEfake0000"),
        (r#"["eyJmYWtl.eyJmYWtlYm9keQ.fakesig"]"#, "eyJmYWtl"),
        ("jwt:eyJmYWtl.eyJmYWtlYm9keQ.fakesig", "eyJmYWtl"),
    ] {
        detail_hides(text, secret);
        arg_hides(text, secret);
    }
    let out = detail_hides("token:eyJmYWtl.eyJmYWtlYm9keQ.fakesig", "fakesig");
    assert_gone(&out, "eyJmYWtlYm9keQ");
}

#[test]
fn every_json_pair() {
    let json = r#"{"user":"a","password":"json-pass"}"#;
    detail_hides(json, "json-pass");
    arg_hides(json, "json-pass");
    let json = r#"{"a":1,"b":2,"api_key":"json-key-secret","c":3}"#;
    detail_hides(json, "json-key-secret");
}

#[test]
fn get_command_with_arguments() {
    let details = get_hides("  Command: node --api-key cmd-secret\n", "cmd-secret");
    assert_eq!(details.command.as_deref(), Some("node --api-key •••"));
    let details = get_hides(
        "  Command: node \"--token=fake-cmd-quoted\n",
        "fake-cmd-quoted",
    );
    assert!(details.command.is_some());
    let plain = parse_mcp_get("demo:\n  Command: C:\\Program Files\\node\\node.exe\n").unwrap();
    assert_eq!(
        plain.command.as_deref(),
        Some("C:\\Program Files\\node\\node.exe")
    );
}

#[test]
fn token_in_url_path_and_bare_query_key() {
    let url = "https://actions.example.invalid/mcp/sk-ak-fake0000fake/sse";
    assert_eq!(
        redact_url(url),
        "https://actions.example.invalid/mcp/•••/sse"
    );
    assert!(holds_secret(Some(url), &[]));
    let url = "https://h.invalid/hook?ghp_fakeFAKEfake0000";
    assert_eq!(redact_url(url), "https://h.invalid/hook?•••");
    assert!(holds_secret(Some(url), &[]));
    arg_hides(
        "--url=https://h.invalid/hook?ghp_fakeFAKEfake0000",
        "fakeFAKEfake0000",
    );

    let run = "https://h.invalid/k/A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8/x";
    assert_eq!(redact_url(run), "https://h.invalid/k/•••/x");
    let jwt = "https://h.invalid/t/eyJmYWtl.eyJmYWtlYm9keQ.fakesig/x";
    assert_eq!(redact_url(jwt), "https://h.invalid/t/•••/x");

    // Every query value is masked (spec point 2), so `page=2` shows as `page=•••`.
    for (plain, shown) in [
        (
            "https://h.invalid/v1/servers/demo-server",
            "https://h.invalid/v1/servers/demo-server",
        ),
        (
            "https://h.invalid/u/550e8400-e29b-41d4-a716-446655440000",
            "https://h.invalid/u/550e8400-e29b-41d4-a716-446655440000",
        ),
        (
            "https://h.invalid/mcp?page=2",
            "https://h.invalid/mcp?page=•••",
        ),
    ] {
        assert_eq!(redact_url(plain), shown);
        assert!(!holds_secret(Some(plain), &[]), "{plain}");
    }
}

#[test]
fn token_shaped_name_after_a_flag_value() {
    let name = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789ABCD";
    let out = redact_args(&strs(&["--token=a", &format!("{name}=x")]));
    for word in &out {
        assert_gone(word, name);
    }
}

#[test]
fn invisible_characters_in_flags() {
    let out = redact_args(&strs(&["--to\u{200b}ken", "zw-secret"]));
    assert_gone(&out.join(" "), "zw-secret");
    assert!(holds_secret(None, &strs(&["--to\u{200b}ken", "zw-secret"])));
}

#[test]
fn percent_encoded_urls() {
    detail_hides(
        "see https%3A%2F%2Fuser%3Afake-pct-pass%40h.invalid%2Fmcp",
        "fake-pct-pass",
    );
    detail_hides(
        "see https%3a%2f%2fuser%3afake-pct-pass%40h.invalid",
        "fake-pct-pass",
    );
    assert_eq!(
        redact_url("https://user%3Afake-pct-pass@h.invalid/"),
        "https://•••@h.invalid/"
    );
    arg_hides(
        "https://fake%40pct-user:fake-pct-pass@h.invalid/",
        "fake-pct-pass",
    );
}

#[test]
fn user_info_inside_a_query_value_needs_consent() {
    assert!(holds_secret(
        None,
        &strs(&["https://h.invalid/?next=https://u:p@x.invalid/"])
    ));
    assert!(holds_secret(
        Some("https://h.invalid/?next=https://u:p@x.invalid/"),
        &[]
    ));
}

#[test]
fn dash_led_value_after_a_secret_flag() {
    let out = redact_args(&strs(&["--token", "-9fakeB64value0", "-v"]));
    assert_eq!(out, strs(&["--token", MASK, "-v"]));
}

#[test]
fn mixed_case() {
    arg_hides("--API-TOKEN:Fake-Mixed-Secret", "Fake-Mixed-Secret");
    arg_hides("HTTPS://User:Fake-Mixed-Pass@H.invalid/", "Fake-Mixed-Pass");
    detail_hides("BEARER Fake-Mixed-Bearer", "Fake-Mixed-Bearer");
    detail_hides("[GHP_fakeFAKEfake0000]", "fakeFAKEfake0000");
    detail_hides(r#"{"PassWord":"Fake-Mixed-Json"}"#, "Fake-Mixed-Json");
}

#[test]
fn tabs_between_flag_and_value() {
    detail_hides("--token\tfake-tab-secret", "fake-tab-secret");
    detail_hides("Authorization:\tBearer\tfake-tab-bearer", "fake-tab-bearer");
    row_hides(
        "t: node srv --token\tfake-tab-secret - ✔ Connected",
        "fake-tab-secret",
    );
}

#[test]
fn holds_secret_agrees_with_masking() {
    for arg in [
        "--token:colon-secret",
        "-HX-Api-Key:inline-secret",
        "--token fake-space-value",
        "\"--token=quoted-secret\"",
        r#"{"args":["--api-key=json-secret"]}"#,
        r#"{"user":"a","password":"json-pass"}"#,
        "[ghp_fakeFAKEfake0000]",
        "https://h.invalid/a,https://u:inner-pass@x.invalid/",
        "postgresql://admin:pa/ss@db.invalid/app",
        "FOO=ghp_fakeFAKEfake0000",
    ] {
        assert!(holds_secret(None, &strs(&[arg])), "{arg}");
        assert_ne!(one_arg(arg), arg, "{arg}");
    }
}

#[test]
fn plain_text_stays_readable() {
    for word in [
        "/usr/local/bin/server",
        "--mode=fast",
        "headers.Authorization",
        "headers[redacted]",
        r#"{"error":"unauthorized"}"#,
        "(re-enable",
        "CONNECTION_CLOSED:",
        "src/lib/handlers/index.mjs",
    ] {
        assert_eq!(redact_detail(word), word);
    }
}

#[test]
fn megabytes_of_noise_do_not_panic() {
    let size = 3 * 1024 * 1024;
    let pieces = [
        "a",
        "://",
        "@",
        "-",
        "\"",
        "eyJ.",
        "%3A%2F%2F",
        "=",
        ":",
        "{\"k\":",
        "/",
        "ghp_",
        "https://u:p@",
    ];
    for piece in pieces {
        let text = piece.repeat(size / piece.len());
        let _ = redact_detail(&text);
        let _ = redact_url(&text);
        let args = vec![text.clone()];
        assert_eq!(redact_args(&args).len(), 1);
        let _ = holds_secret(Some(&text), &args);
        let _ = parse_mcp_list(&format!("t: {text} - ✔ Connected\n"));
        let _ = parse_mcp_get(&format!(
            "t:\n  Command: {text}\n  Args: {text}\n  URL: {text}\n"
        ));
    }
    let spaced = "--token x ".repeat(size / 10);
    assert!(!redact_detail(&spaced).contains(" x "));
}
