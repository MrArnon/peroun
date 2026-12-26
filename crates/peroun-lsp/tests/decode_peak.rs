use peroun_lsp::types::{
    MAX_COMPLETION_ITEMS, MAX_DIAGNOSTICS, MAX_HOVER_CHARS, completions_from, diagnostics_from,
    hover_from,
};

const MIB: usize = 1 << 20;
const INPUT: usize = 16 * MIB;
const RISE_MAX: u64 = 64 * MIB as u64;

/// The process's peak resident memory in bytes.
#[cfg(unix)]
fn peak() -> u64 {
    use nix::sys::resource::{UsageWho, getrusage};
    let rss = getrusage(UsageWho::RUSAGE_SELF).unwrap().max_rss() as u64;
    if cfg!(target_os = "macos") {
        rss
    } else {
        rss * 1024
    }
}

/// Windows has no `getrusage`; the decoding still runs there, unmeasured.
#[cfg(not(unix))]
fn peak() -> u64 {
    0
}

/// `open`, then `item` and `separator` repeated until about 16 MiB, then `close`.
fn bulk(open: &str, item: &str, separator: &str, close: &str) -> Vec<u8> {
    let mut out = String::with_capacity(INPUT + item.len() + close.len() + 8);
    out.push_str(open);
    out.push_str(item);
    while out.len() + separator.len() + item.len() + close.len() <= INPUT {
        out.push_str(separator);
        out.push_str(item);
    }
    out.push_str(close);
    out.into_bytes()
}

/// The peak's rise counts for one test only when each test runs in its own process.
#[cfg(unix)]
fn bounded(before: u64, what: &str) {
    let rise = peak().saturating_sub(before);
    eprintln!("{what}: peak rose {} KiB", rise / 1024);
    if std::env::var_os("NEXTEST").is_some() {
        assert!(rise < RISE_MAX, "{what}: peak rose {rise} bytes");
    }
}

#[cfg(not(unix))]
fn bounded(before: u64, what: &str) {
    let _ = (before, what, RISE_MAX);
}

#[test]
fn bulk_completion_decodes_within_a_bounded_peak() {
    let input = bulk("[", r#"{"label":""}"#, ",", "]");
    assert!(input.len() > INPUT - 64, "{} bytes", input.len());
    let before = peak();
    let list = completions_from(&input);
    assert_eq!(list.items.len(), MAX_COMPLETION_ITEMS);
    assert!(list.incomplete);
    bounded(before, "completion");
}

#[test]
fn bulk_hover_list() {
    let input = bulk(r#"{"contents":["#, r#""""#, ",", "]}");
    assert!(input.len() > INPUT - 64, "{} bytes", input.len());
    let before = peak();
    let hover = hover_from(&input);
    if let Some(hover) = &hover {
        assert!(hover.markdown.chars().count() <= MAX_HOVER_CHARS);
    }
    bounded(before, "hover");
}

#[test]
fn bulk_diagnostics() {
    let item = concat!(
        r#"{"range":{"start":{"line":0,"character":0},"#,
        r#""end":{"line":0,"character":0}},"message":""}"#
    );
    let input = bulk(
        r#"{"uri":"file:///fake/bulk.py","diagnostics":["#,
        item,
        ",",
        "]}",
    );
    assert!(input.len() > INPUT - 256, "{} bytes", input.len());
    let before = peak();
    let (uri, _, items) = diagnostics_from(&input).expect("diagnostics");
    assert_eq!(uri, "file:///fake/bulk.py");
    assert_eq!(items.len(), MAX_DIAGNOSTICS);
    bounded(before, "diagnostics");
}
