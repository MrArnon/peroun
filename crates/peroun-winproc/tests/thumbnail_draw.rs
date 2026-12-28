#![cfg(windows)]

use std::ffi::OsString;
use std::fs;
use std::io::{Cursor, ErrorKind};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use peroun_winproc::thumbnail::shell_image;

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "peroun-winproc-draw-{}-{n}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn png(&self, name: &str, width: u32, height: u32, pixel: [u8; 4]) -> PathBuf {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let data = pixel.repeat(width as usize * height as usize);
        writer.write_image_data(&data).unwrap();
        writer.finish().unwrap();
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Decoded {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Decoded {
    fn centre(&self) -> [u8; 4] {
        let at = ((self.height / 2 * self.width + self.width / 2) * 4) as usize;
        self.rgba[at..at + 4].try_into().unwrap()
    }
}

fn decode(bytes: &[u8]) -> Decoded {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut rgba).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    rgba.truncate(info.line_size * info.height as usize);
    assert_eq!(rgba.len(), (info.width * info.height * 4) as usize);
    Decoded {
        width: info.width,
        height: info.height,
        rgba,
    }
}

fn drawn(path: &Path, side: u32) -> Decoded {
    let bytes =
        shell_image(path, side).unwrap_or_else(|e| panic!("{} at {side}: {e}", path.display()));
    let image = decode(&bytes);
    assert!(image.width > 0 && image.height > 0, "an empty image");
    assert!(
        image.width.max(image.height) <= side,
        "{}x{} is over {side}",
        image.width,
        image.height
    );
    image
}

#[test]
fn a_picture_is_drawn_within_the_side() {
    let dir = Scratch::new("red");
    let red = dir.png("fake-red.png", 300, 150, [255, 0, 0, 255]);
    for side in [16, 64, 256] {
        let image = drawn(&red, side);
        assert!(
            image.width >= image.height,
            "{}x{}",
            image.width,
            image.height
        );
        let [r, g, b, a] = image.centre();
        assert!(r > 200 && g < 60 && b < 60, "{:?} is not red", [r, g, b]);
        assert_eq!(a, 255, "an opaque picture came back translucent");
    }
}

#[test]
fn a_translucent_picture_is_drawn() {
    let dir = Scratch::new("translucent");
    let path = dir.png("fake-glass.png", 120, 240, [0, 0, 255, 128]);
    let image = drawn(&path, 64);
    assert!(
        image.height >= image.width,
        "{}x{}",
        image.width,
        image.height
    );
    let [r, g, b, a] = image.centre();
    println!("centre pixel {:?}", [r, g, b, a]);
    if a > 0 && a < 255 {
        assert!(b > 200 && r < 60 && g < 60, "{:?} is not blue", [r, g, b]);
    }
}

#[test]
fn a_canonical_path_is_drawn() {
    let dir = Scratch::new("canonical");
    let path = dir.png("fake-square.png", 40, 40, [0, 255, 0, 255]);
    let canonical = fs::canonicalize(&path).unwrap();
    assert!(
        canonical.as_os_str().to_string_lossy().starts_with(r"\\?\"),
        "{}",
        canonical.display()
    );
    let [r, g, b, _] = drawn(&canonical, 64).centre();
    assert!(g > 200 && r < 60 && b < 60, "{:?} is not green", [r, g, b]);
}

#[test]
fn sizes_the_shell_cannot_take_are_refused() {
    let dir = Scratch::new("sizes");
    let path = dir.png("fake-size.png", 32, 32, [0, 0, 0, 255]);
    for side in [0, i32::MAX.cast_unsigned() + 1, u32::MAX] {
        let err = shell_image(&path, side).expect_err("an impossible size was drawn");
        assert_eq!(err.kind(), ErrorKind::Unsupported, "side {side}");
    }
}

#[test]
fn paths_the_shell_cannot_parse_are_refused() {
    let dir = Scratch::new("paths");
    let mut nul: Vec<u16> = dir.0.as_os_str().encode_wide().collect();
    nul.extend(r"\fake".encode_utf16());
    nul.push(0);
    nul.extend("x.png".encode_utf16());
    for path in [PathBuf::new(), PathBuf::from(OsString::from_wide(&nul))] {
        let err = shell_image(&path, 64).expect_err("a path the shell cannot parse was drawn");
        assert_eq!(err.kind(), ErrorKind::Unsupported, "{}", path.display());
    }
}
