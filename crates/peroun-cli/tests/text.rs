use peroun_cli::text::{clean, clean_line};

#[test]
fn strips_ansi_csi_and_osc() {
    assert_eq!(
        clean("\x1b[1;31mA\x1b]8;;http://x\x07B\x1b]0;t\x1b\\C", 100),
        "ABC"
    );
    assert_eq!(clean("a\x1b[2Kb\x1b[?25lc", 100), "abc");
    assert_eq!(clean("\x1b7a\x1b8b\x1bcc", 100), "abc");
    assert_eq!(clean("<script>x</script>", 100), "<script>x</script>");
}

#[test]
fn strips_controls_keeps_newline_tab() {
    assert_eq!(clean("a\u{0}b\tc\nd\u{7f}e\u{85}f", 100), "ab\tc\ndef");
    assert_eq!(clean("a\u{7}b\u{8}c\u{9b}d\u{9f}e", 100), "abcde");
}

#[test]
fn strips_bidi_and_zero_width() {
    assert_eq!(clean("a\u{202e}b\u{200b}c\u{2066}d\u{feff}", 100), "abcd");
    assert_eq!(
        clean("a\u{61c}b\u{200f}c\u{202a}d\u{2064}e\u{2069}f\u{2060}", 100),
        "abcdef"
    );
    assert_eq!(clean("é日本 ü", 100), "é日本 ü");
}

#[test]
fn crlf_normalised() {
    assert_eq!(clean("a\r\nb\rc", 100), "a\nbc");
    assert_eq!(clean("x\r\n\r\ny\r", 100), "x\n\ny");
}

#[test]
fn truncates_at_char_boundary_with_ellipsis() {
    assert_eq!(clean("ééé", 3), "é…");
    assert_eq!(clean("ééé", 4), "éé…");
    assert_eq!(clean("abcd", 3), "abc…");
    assert_eq!(clean("abc", 3), "abc");
    assert_eq!(clean("\x1b[31mabc\x1b[0m", 3), "abc");
}

#[test]
fn clean_line_collapses_whitespace() {
    assert_eq!(clean_line("  a\n\tb  c ", 100), "a b c");
    assert_eq!(clean_line("a\r\n\r\nb\x1b[0m\u{202e}", 100), "a b");
    assert_eq!(clean_line("a    b", 3), "a b");
    assert_eq!(clean_line("  abcd  ", 3), "abc…");
}
