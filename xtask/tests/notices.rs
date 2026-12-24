use xtask::notices::{END, Notice, START, render, splice, split_copyright};

#[test]
fn copyright_lines_are_split_from_the_license_text() {
    let text = "MIT License\r\n\r\nCopyright (c) 2019 Some Author\r\n\
                Copyright [yyyy] [name of copyright owner]\r\n\
                The above copyright notice shall be included.\r\n";
    let (lines, rest) = split_copyright(text);
    assert_eq!(lines, vec!["Copyright (c) 2019 Some Author"]);
    assert!(rest.contains("[yyyy]"));
    assert!(rest.contains("The above copyright notice"));
    assert!(!rest.contains('\r'));
}

fn notice(name: &str, license: &str, text: &str) -> Notice {
    Notice {
        ecosystem: "Rust",
        name: name.into(),
        version: "1.0.0".into(),
        license: license.into(),
        source: format!("https://example.test/{name}"),
        copyright: vec![format!("Copyright 2020 {name} authors")],
        texts: vec![text.into()],
    }
}

#[test]
fn identical_license_texts_are_listed_once_and_mpl_gets_its_source_statement() {
    let out = render(vec![
        notice("b", "MIT", "Permission is  granted."),
        notice("a", "MIT", "Permission is granted."),
        notice("c", "MPL-2.0", "Mozilla Public License"),
    ]);
    assert!(out.starts_with(START) && out.ends_with(END));
    assert_eq!(out.matches("#### License text ").count(), 2);
    assert!(out.find("#### a 1.0.0").unwrap() < out.find("#### b 1.0.0").unwrap());
    assert_eq!(out.matches("Used unmodified under the MPL-2.0").count(), 1);
    assert!(!out.contains('\t'));
}

#[test]
fn splice_replaces_only_the_marked_section() {
    let current = format!("head\n{START}\nold\n{END}\ntail\n");
    let new = format!("{START}\nnew\n{END}");
    assert_eq!(
        splice(&current, &new).unwrap(),
        format!("head\n{new}\ntail\n")
    );
    assert!(splice("no markers", &new).is_none());
}
