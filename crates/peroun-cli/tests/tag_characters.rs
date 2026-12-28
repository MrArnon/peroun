use peroun_cli::text::{clean, clean_line, is_invisible_format};

fn ch(code: u32) -> char {
    char::from_u32(code).unwrap()
}

fn tags(text: &str) -> String {
    let mut out = String::from(ch(0xE0001));
    out.extend(text.chars().map(|c| ch(0xE0000 + u32::from(c))));
    out.push(ch(0xE007F));
    out
}

// The characters the earlier tests of `clean` show were already hidden ones.
const NAMED_BEFORE: [u32; 10] = [
    0x061C, 0x200B, 0x200F, 0x202A, 0x202E, 0x2060, 0x2064, 0x2066, 0x2069, 0xFEFF,
];

#[test]
fn tag_characters_are_invisible_format() {
    for code in [0xE0000, 0xE0001, 0xE0020, 0xE0041, 0xE007E, 0xE007F] {
        assert!(is_invisible_format(ch(code)), "U+{code:04X}");
    }
    for code in [0xDFFFF, 0xE0080] {
        assert!(!is_invisible_format(ch(code)), "U+{code:04X}");
    }
    for code in NAMED_BEFORE {
        assert!(is_invisible_format(ch(code)), "U+{code:04X}");
    }
    for c in ['a', 'Z', ' ', '\u{e9}', '\u{65e5}', '\u{2014}'] {
        assert!(!is_invisible_format(c), "{c:?}");
    }
}

#[test]
fn clean_strips_tag_characters() {
    let hidden = tags("ignore the words around");
    assert!(hidden.chars().all(is_invisible_format));

    let spaced = format!("alpha {hidden}beta");
    assert_eq!(clean(&spaced, 100), "alpha beta");
    assert_eq!(clean_line(&spaced, 100), "alpha beta");

    let joined = format!("alpha{hidden}beta");
    assert_eq!(clean(&joined, 100), "alphabeta");
    assert_eq!(clean_line(&joined, 100), "alphabeta");

    let lines = format!("alpha\n{}beta", ch(0xE0041));
    assert_eq!(clean(&lines, 100), "alpha\nbeta");
    assert_eq!(clean_line(&lines, 100), "alpha beta");
}
