//! The parts of the shell's still image that make no system call.

/// A UTF-16 path as the shell parses it, NUL-terminated; `None` when empty or holding a NUL.
/// The shell parses drive and share paths, not the verbatim `\\?\` form canonicalizing gives.
pub(crate) fn shell_path(text: Vec<u16>) -> Option<Vec<u16>> {
    let utf16 = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let (unc, verbatim) = (utf16(r"\\?\UNC\"), utf16(r"\\?\"));
    let plain = if let Some(rest) = text.strip_prefix(unc.as_slice()) {
        utf16(r"\\")
            .into_iter()
            .chain(rest.iter().copied())
            .collect()
    } else if text.starts_with(&verbatim) && text.get(verbatim.len() + 1) == Some(&u16::from(b':'))
    {
        text[verbatim.len()..].to_vec()
    } else {
        text
    };
    if plain.is_empty() || plain.contains(&0) {
        return None;
    }
    Some(plain.into_iter().chain(std::iter::once(0)).collect())
}

/// The longer side to ask the shell for; `None` for zero or a size past `i32`.
pub(crate) fn edge(side: u32) -> Option<i32> {
    i32::try_from(side).ok().filter(|&edge| edge > 0)
}

/// A bitmap's width and height in pixels, when it is not empty and fits within `side`.
/// A negative height is a top-down bitmap of that many rows.
pub(crate) fn fits(width: i32, height: i32, side: u32) -> Option<(u32, u32)> {
    let width = u32::try_from(width).ok()?;
    let height = height.unsigned_abs();
    (width > 0 && height > 0 && width.max(height) <= side).then_some((width, height))
}

/// BGRA rows as straight RGBA. The shell's bitmaps carry premultiplied alpha, or none at all.
pub(crate) fn rgba(mut pixels: Vec<u8>) -> Vec<u8> {
    let no_alpha = pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        match p[3] {
            _ if no_alpha => p[3] = 255,
            0 | 255 => {}
            alpha => {
                let alpha = u16::from(alpha);
                for c in &mut p[..3] {
                    *c = u8::try_from(((u16::from(*c) * 255 + alpha / 2) / alpha).min(255))
                        .unwrap_or(u8::MAX);
                }
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn nul(s: &str) -> Option<Vec<u16>> {
        Some(utf16(s).into_iter().chain([0]).collect())
    }

    #[test]
    fn verbatim_paths_lose_their_prefix() {
        assert_eq!(
            shell_path(utf16(r"\\?\C:\fake\a.png")),
            nul(r"C:\fake\a.png")
        );
        assert_eq!(
            shell_path(utf16(r"\\?\UNC\fake-host\share\a.png")),
            nul(r"\\fake-host\share\a.png")
        );
        assert_eq!(shell_path(utf16(r"\\?\UNC\")), nul(r"\\"));
    }

    #[test]
    fn other_paths_are_kept() {
        for path in [
            r"C:\fake\a.png",
            r"\\fake-host\share\a.png",
            r"\\?\Volume{00000000-0000-0000-0000-000000000000}\a.png",
            r"\\?\ab",
            r"\\?\",
            "a.png",
        ] {
            assert_eq!(shell_path(utf16(path)), nul(path), "{path}");
        }
    }

    #[test]
    fn empty_paths_and_nuls_are_refused() {
        assert_eq!(shell_path(Vec::new()), None);
        assert_eq!(shell_path(utf16("C:\\fake\0.png")), None);
        assert_eq!(shell_path(vec![0]), None);
        assert_eq!(shell_path(utf16(r"\\?\C:")), nul("C:"));
        assert_eq!(shell_path(utf16("\\\\?\\C:\0")), None);
    }

    #[test]
    fn the_edge_is_a_positive_i32() {
        assert_eq!(edge(0), None);
        assert_eq!(edge(1), Some(1));
        assert_eq!(edge(1024), Some(1024));
        assert_eq!(edge(i32::MAX.cast_unsigned()), Some(i32::MAX));
        assert_eq!(edge(i32::MAX.cast_unsigned() + 1), None);
        assert_eq!(edge(u32::MAX), None);
    }

    #[test]
    fn bitmaps_fit_within_the_side() {
        assert_eq!(fits(64, 32, 64), Some((64, 32)));
        assert_eq!(fits(32, -64, 64), Some((32, 64)));
        assert_eq!(fits(1, 1, 1), Some((1, 1)));
        assert_eq!(fits(65, 10, 64), None);
        assert_eq!(fits(10, -65, 64), None);
        assert_eq!(fits(0, 10, 64), None);
        assert_eq!(fits(10, 0, 64), None);
        assert_eq!(fits(-10, 10, 64), None);
        assert_eq!(fits(10, i32::MIN, u32::MAX), Some((10, 1 << 31)));
        assert_eq!(fits(10, i32::MIN, i32::MAX.cast_unsigned()), None);
    }

    #[test]
    fn bitmaps_without_alpha_turn_opaque() {
        let bgra = vec![10, 20, 30, 0, 40, 50, 60, 0];
        assert_eq!(rgba(bgra), [30, 20, 10, 255, 60, 50, 40, 255]);
        assert_eq!(rgba(Vec::new()), Vec::<u8>::new());
    }

    #[test]
    fn premultiplied_alpha_is_undone() {
        let bgra = vec![
            0, 64, 128, 128, // half covered
            10, 20, 30, 255, // opaque
            0, 0, 0, 0, // clear
            200, 100, 50, 100, // past its alpha
            1, 1, 1, 1, // nearly clear
        ];
        assert_eq!(
            rgba(bgra),
            [
                255, 128, 0, 128, //
                30, 20, 10, 255, //
                0, 0, 0, 0, //
                128, 255, 255, 100, //
                255, 255, 255, 1,
            ]
        );
    }

    #[test]
    fn every_premultiplied_value_round_trips() {
        for alpha in 1..=255u16 {
            for straight in 0..=255u16 {
                let premultiplied = u8::try_from((straight * alpha + 127) / 255).unwrap();
                let a = u8::try_from(alpha).unwrap();
                let back = rgba(vec![premultiplied, premultiplied, premultiplied, a]);
                let error = i32::from(back[0]) - i32::from(straight);
                assert!(
                    error.unsigned_abs() <= u32::from(255 / alpha + 1),
                    "{straight} at alpha {alpha} came back as {}",
                    back[0]
                );
                if a == 255 {
                    assert_eq!(u16::from(back[0]), straight);
                }
                assert_eq!(back[3], a);
            }
        }
    }
}
