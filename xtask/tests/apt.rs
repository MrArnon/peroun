use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};
use xtask::apt::{Deb, control_from_deb, field, gzip, packages, read_deb, release, write_repo};

const CONTROL: &str = "Package: peroun
Version: 0.10.0
Architecture: amd64
Maintainer: The Peroun Authors
Installed-Size: 1234
Depends: libwebkit2gtk-4.1-0, libgtk-3-0
Description: Desktop app for many agent sessions
 A second line.
";

const DATE: &str = "Tue, 29 Dec 2026 12:00:00 +0000";

fn ar(members: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    for (name, data) in members {
        let header = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            name,
            "0",
            "0",
            "0",
            "100644",
            data.len()
        );
        assert_eq!(header.len(), 60);
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(data);
        if data.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

fn tar_one(name: &str, data: &[u8]) -> Vec<u8> {
    let mut header = [0u8; 512];
    header[..name.len()].copy_from_slice(name.as_bytes());
    header[100..107].copy_from_slice(b"0000644");
    let size = format!("{:011o}", data.len());
    header[124..135].copy_from_slice(size.as_bytes());
    header[136..147].copy_from_slice(b"00000000000");
    header[156] = b'0';
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    let mut out = header.to_vec();
    out.extend_from_slice(data);
    out.resize(out.len().div_ceil(512) * 512, 0);
    out.extend_from_slice(&[0u8; 1024]);
    out
}

fn gz(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

fn gunzip(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    GzDecoder::new(bytes).read_to_end(&mut out).unwrap();
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn deb_named(entry: &str, control: &str) -> Vec<u8> {
    ar(&[
        ("debian-binary", b"2.0\n".to_vec()),
        ("control.tar.gz", gz(&tar_one(entry, control.as_bytes()))),
        ("data.tar.gz", gz(&[0u8; 1024])),
    ])
}

fn deb(control: &str) -> Vec<u8> {
    deb_named("./control", control)
}

fn control_for(version: &str, arch: &str) -> String {
    CONTROL
        .replace("Version: 0.10.0", &format!("Version: {version}"))
        .replace("Architecture: amd64", &format!("Architecture: {arch}"))
}

fn write(dir: &Path, name: &str, bytes: &[u8]) {
    fs::write(dir.join(name), bytes).unwrap();
}

#[test]
fn control_is_read_from_ar_and_gzip_tar() {
    assert_eq!(control_from_deb(&deb(CONTROL)).unwrap(), CONTROL);
    assert_eq!(
        control_from_deb(&deb_named("control", CONTROL)).unwrap(),
        CONTROL
    );

    let odd_first = ar(&[
        ("_odd", b"odd".to_vec()),
        ("debian-binary", b"2.0\n".to_vec()),
        (
            "control.tar.gz",
            gz(&tar_one("./control", CONTROL.as_bytes())),
        ),
        ("data.tar.gz", gz(&[0u8; 1024])),
    ]);
    assert_eq!(control_from_deb(&odd_first).unwrap(), CONTROL);
}

#[test]
fn other_control_compression_is_refused() {
    let xz = ar(&[
        ("debian-binary", b"2.0\n".to_vec()),
        ("control.tar.xz", b"not really xz".to_vec()),
        ("data.tar.gz", gz(&[0u8; 1024])),
    ]);
    let err = control_from_deb(&xz).unwrap_err();
    assert!(err.contains("control.tar.xz"), "{err}");

    let none = ar(&[
        ("debian-binary", b"2.0\n".to_vec()),
        ("data.tar.gz", gz(&[0u8; 1024])),
    ]);
    let err = control_from_deb(&none).unwrap_err();
    assert!(err.contains("no control.tar.gz"), "{err}");
}

#[test]
fn control_version_must_match() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("debs");
    fs::create_dir(&folder).unwrap();
    write(&folder, "Peroun_0.10.1_amd64.deb", &deb(CONTROL));

    let err = write_repo("0.10.1", &folder, &tmp.path().join("out"), Some(DATE)).unwrap_err();
    assert!(err.contains("Peroun_0.10.1_amd64.deb"), "{err}");
    assert!(
        err.contains("control Version 0.10.0 is not 0.10.1"),
        "{err}"
    );
}

#[test]
fn packages_keep_control_order_and_add_file_fields() {
    let tmp = tempfile::tempdir().unwrap();
    let bytes = deb(CONTROL);
    write(tmp.path(), "Peroun_0.10.0_amd64.deb", &bytes);

    let read = read_deb(&tmp.path().join("Peroun_0.10.0_amd64.deb")).unwrap();
    assert_eq!(
        read,
        Deb {
            asset: "Peroun_0.10.0_amd64.deb".into(),
            control: CONTROL.into(),
            size: bytes.len() as u64,
            sha256: sha256_hex(&bytes),
        }
    );

    assert_eq!(
        packages("0.10.0", &[read]),
        format!(
            "{CONTROL}Filename: v0.10.0/Peroun_0.10.0_amd64.deb\nSize: {}\nSHA256: {}\n",
            bytes.len(),
            sha256_hex(&bytes)
        )
    );
    assert_eq!(
        field(CONTROL, "description").as_deref(),
        Some("Desktop app for many agent sessions\nA second line.")
    );
    assert_eq!(field(CONTROL, "VERSION").as_deref(), Some("0.10.0"));
    assert_eq!(field(CONTROL, "Conflicts"), None);
}

#[test]
fn architectures_are_ordered() {
    let arm = Deb {
        asset: "Peroun_0.10.0_arm64.deb".into(),
        control: control_for("0.10.0", "arm64"),
        size: 22,
        sha256: "b".repeat(64),
    };
    let amd = Deb {
        asset: "Peroun_0.10.0_amd64.deb".into(),
        control: CONTROL.into(),
        size: 11,
        sha256: "a".repeat(64),
    };
    let amd_stanza = format!(
        "{CONTROL}Filename: v0.10.0/Peroun_0.10.0_amd64.deb\nSize: 11\nSHA256: {}\n",
        "a".repeat(64)
    );
    let arm_stanza = format!(
        "{}Filename: v0.10.0/Peroun_0.10.0_arm64.deb\nSize: 22\nSHA256: {}\n",
        control_for("0.10.0", "arm64"),
        "b".repeat(64)
    );
    assert_eq!(
        packages("0.10.0", &[arm, amd]),
        format!("{amd_stanza}\n{arm_stanza}")
    );
}

#[test]
fn packages_gz_is_reproducible() {
    let input = b"Package: peroun\nVersion: 0.10.0\n".repeat(20);
    let first = gzip(&input);
    let second = gzip(&input);
    assert_eq!(first, second);
    assert_eq!(&first[..2], &[0x1f, 0x8b]);
    assert_eq!(&first[4..8], &[0, 0, 0, 0]);
    assert_eq!(first[3] & 0x08, 0);
    assert_eq!(gunzip(&first), input);
}

#[test]
fn release_lists_both_indexes() {
    let p = b"Package: peroun\n".to_vec();
    let gz_bytes = gzip(&p);
    let text = release(&p, &gz_bytes, &["amd64".into(), "arm64".into()], DATE);
    assert_eq!(
        text,
        format!(
            "Origin: Peroun\nLabel: Peroun\nSuite: apt/\nDate: {DATE}\nArchitectures: amd64 arm64\n\
             Description: Peroun releases\nSHA256:\n {} {} Packages\n {} {} Packages.gz\n",
            sha256_hex(&p),
            p.len(),
            sha256_hex(&gz_bytes),
            gz_bytes.len()
        )
    );
}

#[test]
fn missing_debs_fail() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("empty");
    fs::create_dir(&folder).unwrap();
    let err = write_repo("0.10.0", &folder, &tmp.path().join("out"), Some(DATE)).unwrap_err();
    assert!(
        err.starts_with("no Peroun_0.10.0_amd64.deb or Peroun_0.10.0_arm64.deb in "),
        "{err}"
    );
    assert!(err.contains("empty"), "{err}");
}

#[test]
fn write_repo_writes_three_files() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("debs");
    fs::create_dir(&folder).unwrap();
    write(&folder, "Peroun_0.10.0_amd64.deb", &deb(CONTROL));
    write(
        &folder,
        "Peroun_0.10.0_arm64.deb",
        &deb(&control_for("0.10.0", "arm64")),
    );
    let out = tmp.path().join("new").join("apt");

    let paths = write_repo("0.10.0", &folder, &out, Some(DATE)).unwrap();
    assert_eq!(
        paths,
        vec![
            out.join("Packages"),
            out.join("Packages.gz"),
            out.join("Release")
        ]
    );
    for path in &paths {
        assert!(path.is_file(), "{}", path.display());
    }

    let index = fs::read(out.join("Packages")).unwrap();
    let index_gz = fs::read(out.join("Packages.gz")).unwrap();
    assert_eq!(gunzip(&index_gz), index);
    let amd = read_deb(&folder.join("Peroun_0.10.0_amd64.deb")).unwrap();
    let arm = read_deb(&folder.join("Peroun_0.10.0_arm64.deb")).unwrap();
    assert_eq!(
        String::from_utf8(index.clone()).unwrap(),
        packages("0.10.0", &[amd, arm])
    );

    let release_text = fs::read_to_string(out.join("Release")).unwrap();
    assert!(release_text.contains(&format!(
        " {} {} Packages\n",
        sha256_hex(&index),
        index.len()
    )));
    assert!(release_text.contains(&format!(
        " {} {} Packages.gz\n",
        sha256_hex(&index_gz),
        index_gz.len()
    )));
    assert!(release_text.contains("Architectures: amd64 arm64\n"));
    assert!(release_text.contains(&format!("Date: {DATE}\n")));
}
