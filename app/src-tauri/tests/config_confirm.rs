use peroun_cli::command::Scope;
use peroun_lib::config::confirm::{confirm_fits, confirm_text};
use peroun_lib::config::consent::plugin_on_change;
use peroun_lib::config::types::{
    CodeChange, MAX_CONFIRM_CHARS, MAX_CONFIRM_LINES, TEXT_CONFIRM_CODE, TEXT_CONFIRM_CODE_TITLE,
};
use peroun_lib::{ConsentRequest, consent_text};

fn change(place: &str, text: &str) -> CodeChange {
    CodeChange {
        place: place.to_string(),
        text: text.to_string(),
    }
}

#[test]
fn confirm_text_has_its_shape() {
    assert_eq!(confirm_text(&[]), TEXT_CONFIRM_CODE);

    let two = [
        change("hooks.PreToolUse", "echo fake-one\necho fake-two"),
        change("statusLine.command", "fake-status"),
    ];
    let want = format!(
        "{TEXT_CONFIRM_CODE}\n\nhooks.PreToolUse\necho fake-one\necho fake-two\n\nstatusLine.command\nfake-status"
    );
    let got = confirm_text(&two);
    assert_eq!(got, want);
    assert!(!got.ends_with('\n'), "no final line end");

    let hidden = [change(
        "env.FAKE\nPLACE",
        "a\rb\tc\u{202E}d\u{200B}e\u{E0041}f\nnext",
    )];
    assert_eq!(
        confirm_text(&hidden),
        format!(
            "{TEXT_CONFIRM_CODE}\n\nenv.FAKE<U+000A>PLACE\na<U+000D>b<U+0009>c<U+202E>d<U+200B>e<U+E0041>f\nnext"
        )
    );
    let plain = [change("model", "caf\u{e9} \u{2014} fake")];
    assert_eq!(
        confirm_text(&plain),
        format!("{TEXT_CONFIRM_CODE}\n\nmodel\ncaf\u{e9} \u{2014} fake")
    );

    let secret = change("apiKeyHelper", "fake-helper --token fake-very-secret-text");
    let shown = format!("{secret:?}");
    assert!(shown.contains("apiKeyHelper"), "{shown}");
    assert!(!shown.contains("fake-very-secret-text"), "{shown}");
    assert_eq!(secret.clone(), secret);
}

#[test]
fn confirm_fits_counts_characters_and_lines() {
    let chars = MAX_CONFIRM_CHARS as usize;
    let lines = MAX_CONFIRM_LINES as usize;
    assert!(confirm_fits(&"x".repeat(chars)));
    assert!(!confirm_fits(&"x".repeat(chars + 1)));
    assert!(
        confirm_fits(&"\u{e9}".repeat(chars)),
        "a two-byte character counts once"
    );
    assert!(!confirm_fits(&"\u{e9}".repeat(chars + 1)));

    let at = vec!["a"; lines].join("\n");
    assert!(confirm_fits(&at));
    let over = vec!["a"; lines + 1].join("\n");
    assert!(!confirm_fits(&over));
    assert!(confirm_fits(&"\n".repeat(lines - 1)));
    assert!(!confirm_fits(&"\n".repeat(lines)));
    assert!(confirm_fits(""), "an empty text is one line");
}

#[test]
fn turn_on_plugin_asks_the_code_confirmation() {
    for scope in [Some(Scope::User), None] {
        let request = ConsentRequest::TurnOnPlugin {
            id: "a@m".to_string(),
            scope,
        };
        let (title, body, button) = consent_text(&request);
        assert_eq!(title, TEXT_CONFIRM_CODE_TITLE);
        assert_eq!(body, confirm_text(&[plugin_on_change("a@m", scope)]));
        assert_eq!(button, "Turn on");
    }
    assert_eq!(TEXT_CONFIRM_CODE_TITLE, "Save a code change?");
}
