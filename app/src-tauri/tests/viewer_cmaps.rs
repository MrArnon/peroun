use std::cell::RefCell;

use peroun_lib::viewer::cmaps::{CMAP_NAMES, cmap_with};

const UNKNOWN: &str = "Unknown character map";
const UNREADABLE: &str = "The character map could not be read";
const FAKE_MAP: &[u8] = &[0x02, 0xfa, 0xce, 0x0f, 0x00];

fn valid_form(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b))
}

#[test]
fn cmap_names_are_listed() {
    assert!(!CMAP_NAMES.is_empty());
    for known in ["UniJIS-UCS2-H", "Adobe-Japan1-UCS2"] {
        assert!(CMAP_NAMES.contains(&known), "{known} is listed");
    }
    let mut seen = std::collections::BTreeSet::new();
    for name in CMAP_NAMES {
        assert!(valid_form(name), "{name} has the listed form");
        assert!(!name.ends_with(".bcmap"), "{name} is a file stem");
        assert!(seen.insert(*name), "{name} is listed once");
        let read = |_: &str| Some(FAKE_MAP.to_vec());
        assert_eq!(cmap_with(&read, name).as_deref(), Ok(FAKE_MAP), "{name}");
    }
}

#[test]
fn cmap_bytes_come_from_the_assets() {
    let asked = RefCell::new(Vec::<String>::new());
    let read = |path: &str| {
        asked.borrow_mut().push(path.to_string());
        (path == "assets/pdf-cmaps/UniJIS-UCS2-H.bcmap").then(|| FAKE_MAP.to_vec())
    };
    assert_eq!(cmap_with(&read, "UniJIS-UCS2-H"), Ok(FAKE_MAP.to_vec()));
    assert_eq!(*asked.borrow(), ["assets/pdf-cmaps/UniJIS-UCS2-H.bcmap"]);

    asked.borrow_mut().clear();
    let other = |path: &str| {
        asked.borrow_mut().push(path.to_string());
        Some(vec![0x03, 0x01, 0x02])
    };
    assert_eq!(
        cmap_with(&other, "Adobe-Japan1-UCS2"),
        Ok(vec![0x03, 0x01, 0x02])
    );
    assert_eq!(
        *asked.borrow(),
        ["assets/pdf-cmaps/Adobe-Japan1-UCS2.bcmap"]
    );
}

#[test]
fn unknown_names_are_refused() {
    let long = "A".repeat(65);
    let at_limit = "B".repeat(64);
    let names = [
        "../x",
        "",
        long.as_str(),
        at_limit.as_str(),
        "Fake-Unlisted-H",
        "UniJIS-UCS2-H.bcmap",
        "UniJIS-UCS2-H/../x",
        "../UniJIS-UCS2-H",
        "UniJIS-UCS2-H\0",
        "uni jis",
    ];
    for name in names {
        assert!(!CMAP_NAMES.contains(&name), "{name:?} is not listed");
        let asked = RefCell::new(0usize);
        let read = |_: &str| {
            *asked.borrow_mut() += 1;
            Some(FAKE_MAP.to_vec())
        };
        assert_eq!(cmap_with(&read, name), Err(UNKNOWN.to_string()), "{name:?}");
        assert_eq!(*asked.borrow(), 0, "{name:?} reads no asset");
    }
}

#[test]
fn the_fallback_page_is_not_a_map() {
    let answers: [Option<Vec<u8>>; 4] = [
        Some(b"<!doctype html><html><body>fake fallback</body></html>".to_vec()),
        Some(b"<html>fake</html>".to_vec()),
        Some(Vec::new()),
        None,
    ];
    for answer in answers {
        let read = |_: &str| answer.clone();
        assert_eq!(
            cmap_with(&read, "UniJIS-UCS2-H"),
            Err(UNREADABLE.to_string()),
            "{answer:?}"
        );
    }
}
