use peroun_lib::editor::consent::{
    EditConsent, FakeConsent, MAX_SHOWN_NAMES, delete_text, discard_text,
};

fn names(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("fake-{i:02}.ts")).collect()
}

fn without_stop(text: &str) -> &str {
    text.trim_end().trim_end_matches('.')
}

#[test]
fn consent_texts_mark_hidden_characters() {
    let name = "be\u{202E}ta\u{200B}.ts\n";
    let delete = delete_text(name, None).expect("a short question fits");
    let discard = discard_text(&[name.to_string()], &[], false).expect("a short question fits");
    let hunk = discard_text(&[name.to_string()], &[], true).expect("a short question fits");
    for text in [&delete, &discard, &hunk] {
        assert!(
            text.contains("be<U+202E>ta<U+200B>.ts<U+000A>"),
            "the name is marked: {text:?}"
        );
        for raw in ['\u{202E}', '\u{200B}', '\n'] {
            assert!(!text.contains(raw), "{raw:?} is not shown raw: {text:?}");
        }
    }

    assert_eq!(
        delete_text("beta.ts", None).as_deref(),
        Some("Move beta.ts to the Trash?")
    );
    assert_eq!(
        delete_text("src", Some((214, false))).as_deref(),
        Some("Move the folder src and its 214 items to the Trash?")
    );
    assert_eq!(
        discard_text(&["beta.ts".to_string()], &[], false).as_deref(),
        Some("Discard changes to beta.ts? The current file goes to the Trash.")
    );
    assert_eq!(
        discard_text(&["beta.ts".to_string()], &[], true).as_deref(),
        Some("Discard this change in beta.ts? A copy of the current file goes to the Trash.")
    );

    let long = "x".repeat(200_000);
    assert_eq!(delete_text(&long, None), None, "past what a dialog shows");
    assert_eq!(discard_text(std::slice::from_ref(&long), &[], false), None);
    assert_eq!(discard_text(&[long], &[], true), None);
}

#[test]
fn discard_text_names_ten_then_more() {
    assert_eq!(MAX_SHOWN_NAMES, 10);
    let ten = names(10);
    let text = discard_text(&ten, &[], false).expect("ten names fit");
    assert_eq!(
        without_stop(&text),
        format!(
            "Discard changes to 10 files? The current files go to the Trash: {}",
            ten.join(", ")
        )
    );
    assert!(!text.contains("more"), "{text}");

    let eleven = names(11);
    let text = discard_text(&eleven, &[], false).expect("eleven names fit");
    assert_eq!(
        without_stop(&text),
        format!(
            "Discard changes to 11 files? The current files go to the Trash: {} and 1 more",
            eleven[..10].join(", ")
        )
    );
    assert!(
        !text.contains("fake-11.ts"),
        "the eleventh is counted: {text}"
    );

    let twelve = names(12);
    let text = discard_text(&twelve, &[], false).expect("twelve names fit");
    assert!(
        without_stop(&text).ends_with("fake-10.ts and 2 more"),
        "{text}"
    );
}

#[test]
fn delete_text_counts_to_the_cap() {
    let text = |items, capped| delete_text("src", Some((items, capped))).expect("it fits");
    assert_eq!(
        text(9_999, false),
        "Move the folder src and its 9,999 items to the Trash?"
    );
    assert_eq!(
        text(10_000, false),
        "Move the folder src and its 10,000 items to the Trash?"
    );
    let capped = text(10_000, true);
    assert!(
        capped.starts_with("Move the folder src and its 10,000 or more items to the Trash?"),
        "{capped}"
    );
    assert!(
        capped.contains("Peroun could not check every item for a nested repository"),
        "{capped}"
    );
    for uncapped in [text(9_999, false), text(10_000, false)] {
        assert!(!uncapped.contains("could not check"), "{uncapped}");
    }
}

#[test]
fn fake_consent_answers_and_counts() {
    for yes in [true, false] {
        let fake = FakeConsent::answering(yes);
        assert_eq!(fake.confirm_delete("beta.ts", None), yes);
        assert_eq!(
            fake.confirm_discard(&["beta.ts".to_string()], &[], false),
            yes
        );
        assert_eq!(fake.confirm_run("Fake title", "fake text"), yes);
        assert_eq!(fake.asked().len(), 3, "each question is recorded");
    }
}
