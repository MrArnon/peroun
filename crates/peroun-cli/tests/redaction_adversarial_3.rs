use std::time::{Duration, Instant};

use peroun_cli::mcp::{holds_secret, redact_args, redact_detail};

fn strs(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

/// No run of five characters (or the whole secret, when shorter) survives, apart from runs
/// that the rest of the input also holds.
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
    assert_gone(text, &redact_args(&strs(&words)).join(" "), secret);
    assert!(holds_secret(None, &strs(&words)), "{text:?} as words");
}

#[test]
fn header_and_json_keys_read_the_wide_name_list() {
    hides("X-Pass: fake-xpass", "fake-xpass");
    hides("X-Creds: x", "x");
    hides(r#"{"creds":"x"}"#, "x");
    hides(r#"{"pass":"x"}"#, "x");
    hides(r#"{"bearer":"x"}"#, "x");
    hides(r#"{"pw":"x"}"#, "x");
    hides("X-Upstream-Header: x", "x");
    assert_eq!(redact_detail(r#"{"pass":"x"}"#), r#"{"pass":"•••"}"#);
}

#[test]
fn header_name_alone_masks_the_next_argument() {
    let args = strs(&["X-Pass:", "x"]);
    assert_eq!(redact_args(&args), ["X-Pass:", "•••"]);
    assert!(holds_secret(None, &args));
}

#[test]
fn colon_or_equals_after_a_scheme_is_a_separator() {
    hides("Bearer:fake", "fake");
    hides("bearer=fake-bearer-eq", "fake-bearer-eq");
    hides("Basic:fake-basic-colon", "fake-basic-colon");
}

#[test]
fn quoted_values_are_masked_to_their_closing_quote() {
    hides(r#"TOKEN="fake quoted value""#, "fake quoted value");
    hides(
        r#"password="fake pass with spaces" next"#,
        "fake pass with spaces",
    );
    hides("token='fake single quoted'", "fake single quoted");
    assert!(redact_detail(r#"password="fake pass with spaces" next"#).ends_with(" next"));
    assert_eq!(
        redact_detail(r#"{"token":"fake two words"} ok"#),
        r#"{"token":"••• ••• •••"} ok"#
    );
    assert_eq!(
        redact_args(&strs(&[r#"{"token":"fake two words"} ok"#])),
        [r#"{"token":"•••"} ok"#]
    );
}

#[test]
fn objects_and_arrays_are_masked_whole() {
    hides(r#"{"token":{"v":"fake-nested"}}"#, "fake-nested");
    hides(r#"{"auth":{"user":"a","pass":"x"}}"#, "x");
    hides(r#"{"token":["fake-first","fake-second"]}"#, "fake-second");
    hides(r#"{"token":["fake-first","fake-second"]}"#, "fake-first");
    assert_eq!(
        redact_detail(r#"{"token":{"v":"fake-nested"}}"#),
        r#"{"token":{•••}}"#
    );
    assert_eq!(
        redact_detail(r#"{"auth":{"user":"a","pass":"x"}}"#),
        r#"{"auth":{•••}}"#
    );
}

#[test]
fn objects_split_across_words_stay_masked() {
    hides(
        r#"{"auth": {"user": "a", "pass": "fake-spaced-pass"}}"#,
        "fake-spaced-pass",
    );
    hides(r#"{"token":{"v": "fake-open-nest"#, "fake-open-nest");
}

#[test]
fn malformed_and_deep_values_never_panic_and_stay_linear() {
    for text in [
        r#"token="unterminated\"#,
        r#"token={"a":"b\"#,
        r#"token:{]]]}"#,
        r#"{"token":[}"#,
        r#"{"token":{'it's"#,
        "token=\"",
        "token={",
    ] {
        let _ = redact_detail(text);
        let _ = redact_args(&strs(&[text]));
    }
    let deep = format!(
        r#"{{"token":{}"fake-deep"{}}}"#,
        "[".repeat(200),
        "]".repeat(200)
    );
    hides(&deep, "fake-deep");
    let big = r#"{"token":{"a":["#.repeat(40_000);
    let started = Instant::now();
    let out = redact_detail(&big);
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(!out.contains(r#""a""#), "{}", &out[..200.min(out.len())]);
}

#[test]
fn a_separator_word_between_name_and_value_masks_the_value() {
    hides("token = fake-spaced-eq", "fake-spaced-eq");
    hides("token : fake-spaced-colon", "fake-spaced-colon");
    hides(r#"password = "fake-toml-pass""#, "fake-toml-pass");
    hides("password = fake-ini-pass", "fake-ini-pass");
    hides("api_key => fake-arrow-key", "fake-arrow-key");
    hides("secret := fake-walrus", "fake-walrus");
    hides(r#"password = "fake toml words" next"#, "fake toml words");
    hides(r#"["token","=","fake-sep-eq"]"#, "fake-sep-eq");
    hides(r#"["token", "=", "fake-spaced-arr"]"#, "fake-spaced-arr");
    assert_eq!(
        redact_detail("token = fake-spaced-eq expired"),
        "token = ••• expired"
    );
    assert_eq!(
        redact_detail(r#"password = "fake toml words" next"#),
        "password = ••• ••• •••\" next"
    );
}

#[test]
fn separator_elements_in_an_argument_list_mask_the_next_element() {
    let args = strs(&["token", "=", "fake-sep-eq"]);
    assert_eq!(redact_args(&args), ["token", "=", "•••"]);
    assert!(holds_secret(None, &args));
    let args = strs(&["token", ":", "fake-sep-colon", "--verbose"]);
    assert_eq!(redact_args(&args), ["token", ":", "•••", "--verbose"]);
    assert!(holds_secret(None, &args));
    let args = strs(&["token", "=fake-attached-sep"]);
    assert_eq!(redact_args(&args), ["token", "=•••"]);
    assert!(holds_secret(None, &args));
}

#[test]
fn a_name_followed_only_by_whitespace_stays_readable() {
    assert_eq!(redact_detail("ApiKey value"), "ApiKey value");
    assert_eq!(redact_detail("token expired"), "token expired");
    assert_eq!(redact_detail("monkey = banana"), "monkey = •••");
    assert!(!holds_secret(None, &strs(&["token", "expired"])));
    assert!(!holds_secret(None, &strs(&["name", "=", "demo"])));
}

#[test]
fn session_id_names_are_secret() {
    hides("connect.sid=fake-sid2", "fake-sid2");
    hides("Cookie-Sid: fake-sid-header", "fake-sid-header");
    assert_eq!(redact_detail("connect.sid=fake-sid2"), "connect.sid=•••");
    assert_eq!(redact_detail("inside sidecar: yes"), "inside sidecar: yes");
}

#[test]
fn percent_encoded_separators_outside_urls_are_read() {
    hides("token%3Dfake-pct-eq", "fake-pct-eq");
    hides("token%3Afake-pct-colon", "fake-pct-colon");
    hides("api_key%3dfake-pct-lower", "fake-pct-lower");
    assert_eq!(redact_detail("token%3Dfake-pct-eq"), "token%3D•••");
    assert_eq!(redact_detail("page%3D2"), "page%3D2");
}

#[test]
fn joined_key_names_mask_their_values() {
    hides(r#"{"privatekey":"fake-private"}"#, "fake-private");
    hides(r#"{"accesskey":"fake-access"}"#, "fake-access");
    hides(r#"{"signingkey":"fake-signing"}"#, "fake-signing");
    hides("sshkey: fake-ssh-joined", "fake-ssh-joined");
    hides("PRIVATEKEY: fake-upper-private", "fake-upper-private");
    hides("PRIVATEKEY=fake-upper-env", "fake-upper-env");
    assert_eq!(
        redact_detail(r#"{"privatekey":"fake-private"}"#),
        r#"{"privatekey":"•••"}"#
    );
}

#[test]
fn a_bracket_closed_by_the_other_type_masks_to_the_end() {
    let text = r#"{"token":[}fake-mismatch"] after"#;
    hides(text, "fake-mismatch");
    hides(text, "after");
    hides(r#"{"token":{"a":[1}]} fake-tail"#, "fake-tail");
}
