use peroun_paths::node::{NODE_MIN_MAJOR, NodeState, end_of_life, grade, parse_version};

const NEW_YEAR: (i32, u32, u32) = (2027, 1, 1);

#[test]
fn parse_version_accepts_v_and_plain() {
    assert_eq!(parse_version("v22.12.0\n"), Some((22, 12, 0)));
    assert_eq!(parse_version("v22.12.0\r\n"), Some((22, 12, 0)));
    assert_eq!(parse_version("22.12.0"), Some((22, 12, 0)));
    assert_eq!(parse_version("v20.11.1"), Some((20, 11, 1)));
}

#[test]
fn parse_version_accepts_suffixes() {
    assert_eq!(
        parse_version("v27.0.0-nightly20270101abc"),
        Some((27, 0, 0))
    );
    assert_eq!(parse_version("v26.0.0-rc.1\n"), Some((26, 0, 0)));
}

#[test]
fn parse_version_refuses_noise() {
    for noise in ["", "node", "v22", "v22.1.x"] {
        assert_eq!(parse_version(noise), None, "{noise:?}");
    }
}

#[test]
fn end_of_life_table() {
    let rows = [
        (18, (2025, 4, 30)),
        (19, (2023, 6, 1)),
        (20, (2026, 4, 30)),
        (21, (2024, 6, 1)),
        (22, (2027, 4, 30)),
        (23, (2025, 6, 1)),
        (24, (2028, 4, 30)),
        (25, (2026, 6, 1)),
        (26, (2029, 4, 30)),
    ];
    for (major, date) in rows {
        assert_eq!(end_of_life(major), Some(date), "{major}");
    }
    assert_eq!(end_of_life(27), None);
    assert_eq!(NODE_MIN_MAJOR, 22);
}

#[test]
fn grade_cases() {
    assert_eq!(grade(Some((20, 11, 1)), true, NEW_YEAR), NodeState::TooOld);
    assert_eq!(
        grade(Some((22, 12, 0)), true, NEW_YEAR),
        NodeState::EndingSoon
    );
    assert_eq!(
        grade(Some((22, 12, 0)), true, (2027, 5, 1)),
        NodeState::PastEndOfLife
    );
    assert_eq!(grade(Some((24, 1, 0)), true, NEW_YEAR), NodeState::Ok);
    assert_eq!(grade(None, false, NEW_YEAR), NodeState::Missing);
    assert_eq!(grade(None, true, NEW_YEAR), NodeState::Unreadable);
}
