use peroun_cli::mcp::{holds_secret, parse_mcp_get, parse_mcp_list, redact_args, redact_detail};

fn strs(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

/// No run of five characters (or the whole secret, when shorter) survives, apart from runs
/// that the rest of the input also holds, such as the name in `token=fake-token`.
fn assert_gone(text: &str, out: &str, secret: &str) {
    let rest = text.replacen(secret, "", 1);
    let chars: Vec<char> = secret.chars().collect();
    let width = chars.len().min(5);
    for window in chars.windows(width) {
        let piece: String = window.iter().collect();
        if rest.contains(&piece) {
            continue;
        }
        assert!(
            !out.contains(&piece),
            "{piece:?} of {secret:?} survives in {out:?}"
        );
    }
}

/// Masked as one argument and as free text, and counted as a secret either way.
fn hides(text: &str, secret: &str) {
    let out = redact_args(&strs(&[text]));
    assert_eq!(out.len(), 1, "{out:?}");
    assert_gone(text, &out[0], secret);
    assert!(holds_secret(None, &strs(&[text])), "{text:?}");
    let words: Vec<&str> = text.split_whitespace().collect();
    assert_gone(text, &redact_detail(text), secret);
    assert!(holds_secret(None, &strs(&words)), "{text:?} as words");
}

#[test]
fn secret_flag_then_any_separator() {
    hides("--token,fake-comma", "fake-comma");
    for text in ["--token;x", "--token\"x", "--token]x"] {
        hides(text, "x");
    }
    assert_eq!(redact_detail("--token,fake-comma"), "--token,•••");
}

#[test]
fn secret_flag_inside_an_argument_array() {
    hides(r#"["--api-key","json-arr-secret"]"#, "json-arr-secret");
    hides("spawnargs:['--api-key','sq-secret']", "sq-secret");
    hides(r#"args:["--password","fake-arr-pass"]"#, "fake-arr-pass");
    assert_eq!(
        redact_detail(r#"["--api-key","json-arr-secret"]"#),
        r#"["--api-key","•••"]"#
    );
}

#[test]
fn secret_query_and_form_keys_without_a_scheme() {
    hides("POST /mcp?api_key=fake-path-key 401", "fake-path-key");
    hides("GET /v1?x=1&token=fake-amp-token", "fake-amp-token");
    hides("?password=hunter2", "hunter2");
    assert_eq!(
        redact_detail("GET /v1?x=1&token=fake-amp-token"),
        "GET /v1?x=1&token=•••"
    );
}

#[test]
fn dashed_and_dotted_secret_names() {
    hides("x-api-key=fake-dash-key", "fake-dash-key");
    hides("client.secret=fake-dot-secret", "fake-dot-secret");
    assert_eq!(redact_detail("x-api-key=fake-dash-key"), "x-api-key=•••");
}

#[test]
fn windows_style_secret_flags() {
    for (text, want) in [
        ("/p:Password=x", "/p:Password=•••"),
        ("/token:x", "/token:•••"),
        ("/password=x", "/password=•••"),
    ] {
        hides(text, "x");
        assert_eq!(redact_detail(text), want);
    }
}

// Over-masking is preferred: any name holding `key` before a separator masks its value.
#[test]
fn key_counts_anywhere_in_a_name_before_a_separator() {
    hides("ssh.key:fake-ssh-value", "fake-ssh-value");
    hides("sshKey:fake-camel-value", "fake-camel-value");
    hides("monkey:banana", "banana");
    hides("keyboard:us", "us");
    let plain = "/srv/session/app.mjs";
    assert_eq!(redact_detail(plain), plain);
    assert!(!holds_secret(None, &strs(&[plain])), "{plain}");
}

#[test]
fn bearer_and_basic_after_a_name_mask_the_next_word() {
    for (text, secret) in [
        ("Authorization=Bearer fake-eq-bearer", "fake-eq-bearer"),
        ("AUTH=Bearer fake-auth-bearer", "fake-auth-bearer"),
        ("Authorization=Basic dXNlcjpwYXNz", "dXNlcjpwYXNz"),
        ("x:bEaReR fake-any-case", "fake-any-case"),
        ("Authorization: Bearer fake-spaced-arg", "fake-spaced-arg"),
        ("note=BASIC fake-upper-basic", "fake-upper-basic"),
    ] {
        hides(text, secret);
    }
    assert_eq!(
        redact_detail("Authorization=Bearer fake-eq-bearer"),
        "Authorization=••• •••"
    );
    let out = redact_args(&strs(&["AUTH=Bearer", "fake-arg-bearer"]));
    assert_eq!(out, strs(&["AUTH=•••", "•••"]));
    assert!(holds_secret(
        None,
        &strs(&["AUTH=Bearer", "fake-arg-bearer"])
    ));
    assert_eq!(redact_detail("Basically fine"), "Basically fine");
}

#[test]
fn a_url_inside_a_query_value_is_masked_whole() {
    let text = "https://h.invalid/?next=https://u:fake-nested-pass@x.invalid/";
    hides(text, "fake-nested-pass");
    assert_eq!(redact_detail(text), "https://h.invalid/?next=•••");
    assert!(holds_secret(Some(text), &[]));
    let out = redact_detail("https://h.invalid/?next=https://x.invalid/path");
    assert!(!out.contains("x.invalid"), "{out}");
}

#[test]
fn short_flag_shapes_end_a_masking_run() {
    let out = redact_args(&strs(&["--api-key", "fake-run-key", "-vvv", "server.js"]));
    assert_eq!(out, strs(&["--api-key", "•••", "-vvv", "server.js"]));
    let out = redact_args(&strs(&["--token", "fake-run-token", "-1", "server.js"]));
    assert_eq!(out, strs(&["--token", "•••", "-1", "server.js"]));
}

#[test]
fn attached_dash_h_needs_a_header_shape() {
    let out = redact_args(&strs(&["-Hello", "world", "server.js"]));
    assert_eq!(out, strs(&["-Hello", "world", "server.js"]));
    assert!(!holds_secret(None, &strs(&["-Hello", "world"])));
    hides("-HX-Api-Key:fake-attached-key", "fake-attached-key");
    hides("-HX-Api-Key=fake-attached-eq", "fake-attached-eq");
}

#[test]
fn percent_encoded_query_values_are_masked() {
    hides(
        "https%3A%2F%2Fh%2Fmcp%3Ftoken%3Dfake-pct-token",
        "fake-pct-token",
    );
    hides(
        "https%3a%2f%2fh.invalid%2fmcp%3fx%3D1%26api_key%3dfake-pct-amp",
        "fake-pct-amp",
    );
    assert_eq!(
        redact_detail("https%3A%2F%2Fh%2Fmcp%3Ftoken%3Dfake-pct-token"),
        "https%3A%2F%2Fh%2Fmcp%3Ftoken%3D•••"
    );
    let out = redact_detail("https%3A%2F%2Fh.invalid%2Fmcp%3Fpage%3D2%23frag");
    assert_eq!(out, "https%3A%2F%2Fh.invalid%2Fmcp%3Fpage%3D•••");
}

fn list_target(target: &str) -> String {
    let list = parse_mcp_list(&format!("demo: {target} - ✔ Connected\n"));
    assert_eq!(list.servers.len(), 1, "{list:?}");
    list.servers[0].target.clone()
}

fn get_command(command: &str, args: &str) -> (Option<String>, Vec<String>) {
    let text = format!(
        "demo:\n  Scope: User config (available in all your projects)\n  Status: ✔ Connected\n  Type: stdio\n  Command: {command}\n  Args: {args}\n"
    );
    let details = parse_mcp_get(&text).unwrap();
    (details.command, details.args)
}

#[test]
fn a_plain_program_name_with_a_token_prefix_stays_readable() {
    assert_eq!(list_target("sk-tools serve"), "sk-tools serve");
    assert_eq!(list_target("xoxo-server --port 1"), "xoxo-server --port 1");
    let (command, args) = get_command("sk-tools", "serve sk-abc");
    assert_eq!(command.as_deref(), Some("sk-tools"));
    assert_eq!(args, strs(&["serve", "•••"]));
}

#[test]
fn a_token_shaped_program_word_is_masked() {
    for program in [
        "sk-abcdefghijklmnop1234",
        "ghp_0123456789abcdefABCDEF",
        "xoxb-1234567890123456-abc",
    ] {
        let out = list_target(&format!("{program} serve"));
        assert_eq!(out, "••• serve", "{program}");
        let (command, _) = get_command(program, "serve");
        assert_eq!(command.as_deref(), Some("•••"), "{program}");
    }
}

#[test]
fn arguments_keep_prefix_masking() {
    assert_eq!(list_target("node sk-tools"), "node •••");
    assert_eq!(list_target("node xoxo-server"), "node •••");
    assert_eq!(redact_args(&strs(&["sk-tools"])), strs(&["•••"]));
}

#[test]
fn slash_in_password_fallback_keeps_the_host() {
    let out = redact_args(&strs(&["https://h/a:b@c"]));
    assert_eq!(out, strs(&["https://h/•••@c"]));
    assert!(holds_secret(None, &strs(&["https://h/a:b@c"])));
    hides("https://h/a:fake-pw@c", "fake-pw");
    let out = redact_args(&strs(&["https://user:pa/ss@host/x"]));
    assert_eq!(out, strs(&["https://•••@host/x"]));
}
