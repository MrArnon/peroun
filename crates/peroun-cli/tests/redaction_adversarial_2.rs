use peroun_cli::mcp::{holds_secret, redact_args, redact_detail};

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

#[test]
fn key_counts_only_as_a_whole_name_part() {
    hides("ssh.key:fake-ssh-value", "fake-ssh-value");
    hides("sshKey:fake-camel-value", "fake-camel-value");
    for plain in ["monkey:banana", "/srv/session/app.mjs", "keyboard:us"] {
        assert_eq!(redact_detail(plain), plain);
        assert!(!holds_secret(None, &strs(&[plain])), "{plain}");
    }
}
