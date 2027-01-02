use peroun_agents::own::{OwnSignIn, RowConnection, connection_on, own_sign_in};
use peroun_agents::rows::rows;
use peroun_agents::table::{account_on, row};
use peroun_paths::Os;

const SYSTEMS: [Os; 3] = [Os::Linux, Os::Macos, Os::Windows];

const COPILOT_WHY: &str =
    "It keeps its sign-in outside any folder Peroun can give it and has no sign-in status command.";
const OPENCODE_WHY: &str =
    "It keeps its sign-in in one fixed place, not in a folder Peroun can give it.";
const SCREEN_WHY: &str = "It has no sign-in status command and signs in only in its own screen.";
const OFF_SYSTEM_WHY: &str =
    "Its folder of its own was not checked on this system, so it signs in in your own setup.";

struct Want {
    id: &'static str,
    program: Option<&'static str>,
    sign_in: &'static [&'static str],
    step: Option<&'static str>,
    sign_out: Option<&'static str>,
    why: &'static str,
}

const FIVE: [Want; 5] = [
    Want {
        id: "copilot",
        program: None,
        sign_in: &["login"],
        step: None,
        sign_out: Some("Run `copilot`, then type /logout."),
        why: COPILOT_WHY,
    },
    Want {
        id: "gemini",
        program: None,
        sign_in: &[],
        step: Some(
            "Choose the sign-in with your account. If it starts without asking, type /auth.",
        ),
        sign_out: None,
        why: SCREEN_WHY,
    },
    Want {
        id: "opencode",
        program: None,
        sign_in: &["auth", "login"],
        step: Some("Choose the provider, then follow what it shows."),
        sign_out: Some("Run `opencode auth logout`."),
        why: OPENCODE_WHY,
    },
    Want {
        id: "qwen",
        program: None,
        sign_in: &[],
        step: Some(
            "Choose the account with a subscription. If it starts without asking, type /auth.",
        ),
        sign_out: None,
        why: SCREEN_WHY,
    },
    Want {
        id: "vibe-acp",
        program: Some("vibe"),
        sign_in: &["--setup"],
        step: Some("Choose the sign-in with your account."),
        sign_out: None,
        why: SCREEN_WHY,
    },
];

const FOLDER_ROWS: [Want; 2] = [
    Want {
        id: "codex-acp",
        program: Some("codex"),
        sign_in: &["login", "--device-auth"],
        step: Some("Open the address and enter the code it shows."),
        sign_out: Some("Run `codex logout`."),
        why: OFF_SYSTEM_WHY,
    },
    Want {
        id: "kimi",
        program: None,
        sign_in: &["login"],
        step: None,
        sign_out: None,
        why: OFF_SYSTEM_WHY,
    },
];

fn entry(id: &str) -> &'static OwnSignIn {
    own_sign_in(id).unwrap_or_else(|| panic!("{id} has no own sign-in"))
}

fn check(want: &Want) {
    let got = entry(want.id);
    assert_eq!(got.program, want.program, "{}: program", want.id);
    assert_eq!(got.sign_in, want.sign_in, "{}: sign_in", want.id);
    assert_eq!(got.step, want.step, "{}: step", want.id);
    assert_eq!(got.sign_out, want.sign_out, "{}: sign_out", want.id);
    assert_eq!(got.why, want.why, "{}: why", want.id);
}

fn texts(own: &OwnSignIn) -> Vec<&'static str> {
    let mut all: Vec<&'static str> = own.sign_in.to_vec();
    all.extend(own.program);
    all.extend(own.step);
    all.extend(own.sign_out);
    all.push(own.why);
    all
}

#[test]
fn five_rows_carry_their_own_sign_in() {
    for want in &FIVE {
        check(want);
    }
    for id in ["", "claude", "fake-agent", "custom-1", "Copilot", "gemini "] {
        assert!(own_sign_in(id).is_none(), "{id:?} has an own sign-in");
    }
}

#[test]
fn folder_rows_carry_only_their_windows_entry() {
    for want in &FOLDER_ROWS {
        check(want);
        let row = row(want.id).unwrap();
        for os in [Os::Linux, Os::Macos] {
            assert!(account_on(row, os).is_some(), "{}: {os:?}", want.id);
            assert_eq!(
                connection_on(row, os),
                Some(RowConnection::Folder),
                "{}: {os:?}",
                want.id
            );
        }
    }
}

#[test]
fn no_entry_names_home_or_a_variable() {
    let mut seen = 0;
    for row in rows() {
        let Some(own) = own_sign_in(row.id) else {
            continue;
        };
        seen += 1;
        for text in texts(own) {
            for name in ["HOME", "USERPROFILE", "XDG_", "APPDATA"] {
                assert!(!text.contains(name), "{}: {text:?} names {name}", row.id);
            }
        }
        let words: Vec<&str> = own.sign_in.iter().copied().chain(own.program).collect();
        for word in words {
            assert!(
                !word.contains(['$', '%', '=', '~']),
                "{}: {word:?} carries a variable",
                row.id
            );
            assert!(!word.trim().is_empty(), "{}: an empty word", row.id);
            assert_eq!(word, word.trim(), "{}: {word:?}", row.id);
        }
    }
    assert_eq!(seen, 7);
}

#[test]
fn every_row_has_exactly_one_kind_or_none() {
    for os in SYSTEMS {
        for row in rows() {
            let want = if account_on(row, os).is_some() {
                Some(RowConnection::Folder)
            } else if own_sign_in(row.id).is_some() {
                Some(RowConnection::Own)
            } else {
                None
            };
            assert_eq!(connection_on(row, os), want, "{}: {os:?}", row.id);
            assert!(want.is_some(), "{} has no kind on {os:?}", row.id);
        }
        for want in &FIVE {
            assert_eq!(
                connection_on(row(want.id).unwrap(), os),
                Some(RowConnection::Own),
                "{}: {os:?}",
                want.id
            );
            assert!(account_on(row(want.id).unwrap(), os).is_none());
        }
    }
}

#[test]
fn folder_rows_sign_in_their_own_way_on_windows() {
    for want in &FOLDER_ROWS {
        let row = row(want.id).unwrap();
        assert!(account_on(row, Os::Windows).is_none(), "{}", want.id);
        assert_eq!(
            connection_on(row, Os::Windows),
            Some(RowConnection::Own),
            "{}",
            want.id
        );
        check(want);
    }
    let own_on_windows: Vec<&str> = rows()
        .iter()
        .filter(|r| connection_on(r, Os::Windows) == Some(RowConnection::Own))
        .map(|r| r.id)
        .collect();
    assert_eq!(
        own_on_windows,
        [
            "codex-acp",
            "gemini",
            "copilot",
            "opencode",
            "qwen",
            "vibe-acp",
            "kimi"
        ]
    );
}
