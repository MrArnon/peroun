use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use flate2::read::GzDecoder;
use flate2::{Compression, GzBuilder};
use sha2::{Digest, Sha256};

const ARCHITECTURES: [&str; 2] = ["amd64", "arm64"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deb {
    pub asset: String,
    pub control: String,
    pub size: u64,
    pub sha256: String,
}

pub fn read_deb(path: &Path) -> Result<Deb, String> {
    let asset = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let control = control_from_deb(&bytes).map_err(|e| format!("{asset}: {e}"))?;
    Ok(Deb {
        asset,
        control,
        size: bytes.len() as u64,
        sha256: sha256_hex(&bytes),
    })
}

pub fn control_from_deb(bytes: &[u8]) -> Result<String, String> {
    let mut rest = bytes
        .strip_prefix(b"!<arch>\n")
        .ok_or("not an ar archive")?;
    while !rest.is_empty() {
        if rest.len() < 60 || &rest[58..60] != b"`\n" {
            return Err("a damaged ar member header".into());
        }
        let name = String::from_utf8_lossy(&rest[..16]);
        let name = name.trim_end().trim_end_matches('/');
        let size: usize = std::str::from_utf8(&rest[48..58])
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .ok_or_else(|| format!("ar member {name}: a damaged size"))?;
        let data = rest
            .get(60..60 + size)
            .ok_or_else(|| format!("ar member {name}: shorter than its size"))?;
        if name == "control.tar.gz" {
            return control_from_tar_gz(data);
        }
        if name.starts_with("control.tar") {
            return Err(format!("{name} is not read; only control.tar.gz"));
        }
        rest = rest.get(60 + size + size % 2..).unwrap_or_default();
    }
    Err("no control.tar.gz".into())
}

fn control_from_tar_gz(data: &[u8]) -> Result<String, String> {
    let mut tar = Vec::new();
    GzDecoder::new(data)
        .read_to_end(&mut tar)
        .map_err(|e| format!("control.tar.gz: {e}"))?;
    let mut at = 0;
    while let Some(header) = tar.get(at..at + 512) {
        if header.iter().all(|&b| b == 0) {
            break;
        }
        let size = octal(&header[124..136]).ok_or("control.tar.gz: a damaged entry size")?;
        let body = tar
            .get(at + 512..at + 512 + size)
            .ok_or("control.tar.gz: an entry shorter than its size")?;
        if matches!(tar_name(header).as_str(), "./control" | "control") {
            return String::from_utf8(body.to_vec())
                .map_err(|_| "control.tar.gz: control is not UTF-8".into());
        }
        at += 512 + size.div_ceil(512) * 512;
    }
    Err("control.tar.gz: no ./control".into())
}

fn tar_name(header: &[u8]) -> String {
    let text = |bytes: &[u8]| {
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    };
    let name = text(&header[..100]);
    let prefix = text(&header[345..500]);
    if &header[257..262] == b"ustar" && !prefix.is_empty() {
        format!("{prefix}/{name}")
    } else {
        name
    }
}

fn octal(field: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(field).ok()?;
    let text = text.trim_matches(|c: char| c == '\0' || c == ' ');
    if text.is_empty() {
        return Some(0);
    }
    usize::from_str_radix(text, 8).ok()
}

pub fn field(control: &str, name: &str) -> Option<String> {
    let mut lines = control.lines().map(|l| l.trim_end_matches('\r'));
    while let Some(line) = lines.next() {
        if line.starts_with([' ', '\t']) {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case(name) {
            continue;
        }
        let mut parts = vec![value.trim().to_string()];
        for more in lines.by_ref() {
            let Some(cont) = more.strip_prefix([' ', '\t']) else {
                break;
            };
            parts.push(cont.to_string());
        }
        return Some(parts.join("\n"));
    }
    None
}

pub fn packages(version: &str, debs: &[Deb]) -> String {
    let mut sorted: Vec<&Deb> = debs.iter().collect();
    sorted.sort_by_key(|d| arch_rank(&architecture(d)));
    let stanzas: Vec<String> = sorted
        .iter()
        .map(|d| {
            let control = d.control.replace("\r\n", "\n");
            format!(
                "{}\nFilename: v{version}/{}\nSize: {}\nSHA256: {}\n",
                control.trim_end_matches('\n'),
                d.asset,
                d.size,
                d.sha256
            )
        })
        .collect();
    stanzas.join("\n")
}

fn architecture(deb: &Deb) -> String {
    field(&deb.control, "Architecture").unwrap_or_default()
}

fn arch_rank(arch: &str) -> (usize, String) {
    let known = ARCHITECTURES.iter().position(|a| *a == arch);
    (known.unwrap_or(ARCHITECTURES.len()), arch.to_string())
}

pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = GzBuilder::new()
        .mtime(0)
        .write(Vec::new(), Compression::best());
    encoder.write_all(bytes).expect("writing to memory");
    encoder.finish().expect("writing to memory")
}

pub fn release(
    packages: &[u8],
    packages_gz: &[u8],
    architectures: &[String],
    date: &str,
) -> String {
    format!(
        "Origin: Peroun\nLabel: Peroun\nSuite: apt/\nDate: {date}\nArchitectures: {}\n\
         Description: Peroun releases\nSHA256:\n {} {} Packages\n {} {} Packages.gz\n",
        architectures.join(" "),
        sha256_hex(packages),
        packages.len(),
        sha256_hex(packages_gz),
        packages_gz.len()
    )
}

pub fn write_repo(
    version: &str,
    folder: &Path,
    out: &Path,
    date: Option<&str>,
) -> Result<Vec<PathBuf>, String> {
    let mut debs = Vec::new();
    for arch in ARCHITECTURES {
        let path = folder.join(format!("Peroun_{version}_{arch}.deb"));
        if !path.is_file() {
            continue;
        }
        let deb = read_deb(&path)?;
        match field(&deb.control, "Version") {
            Some(v) if v == version => {}
            Some(v) => {
                return Err(format!(
                    "{}: control Version {v} is not {version}",
                    deb.asset
                ));
            }
            None => return Err(format!("{}: control has no Version", deb.asset)),
        }
        debs.push(deb);
    }
    if debs.is_empty() {
        return Err(format!(
            "no Peroun_{version}_amd64.deb or Peroun_{version}_arm64.deb in {}",
            folder.display()
        ));
    }

    let index = packages(version, &debs);
    let index_gz = gzip(index.as_bytes());
    let mut architectures: Vec<String> = debs.iter().map(architecture).collect();
    architectures.sort_by_key(|a| arch_rank(a));
    architectures.dedup();
    let date = date.map_or_else(|| rfc2822(SystemTime::now()), str::to_string);
    let release_text = release(index.as_bytes(), &index_gz, &architectures, &date);

    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let files = [
        ("Packages", index.into_bytes()),
        ("Packages.gz", index_gz),
        ("Release", release_text.into_bytes()),
    ];
    let mut paths = Vec::new();
    for (name, bytes) in files {
        let path = out.join(name);
        fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        paths.push(path);
    }
    Ok(paths)
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn rfc2822(time: SystemTime) -> String {
    const WEEKDAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let secs = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = secs / 86_400;
    let (year, month, day) = civil_date(days);
    let clock = secs % 86_400;
    format!(
        "{}, {day:02} {} {year} {:02}:{:02}:{:02} +0000",
        WEEKDAYS[(days % 7) as usize],
        MONTHS[month],
        clock / 3600,
        clock % 3600 / 60,
        clock % 60
    )
}

/// The (year, month from 0, day from 1) that many days after 1970-01-01.
fn civil_date(mut days: u64) -> (u64, usize, u64) {
    let leap = |y: u64| (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400);
    let mut year = 1970;
    loop {
        let length = if leap(year) { 366 } else { 365 };
        if days < length {
            break;
        }
        days -= length;
        year += 1;
    }
    let february = if leap(year) { 29 } else { 28 };
    let lengths = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 0;
    while days >= lengths[month] {
        days -= lengths[month];
        month += 1;
    }
    (year, month, days + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn clock_dates_are_rfc2822() {
        let at = |secs| UNIX_EPOCH + Duration::from_secs(secs);
        assert_eq!(rfc2822(at(0)), "Thu, 01 Jan 1970 00:00:00 +0000");
        assert_eq!(
            rfc2822(at(1_798_545_600)),
            "Tue, 29 Dec 2026 12:00:00 +0000"
        );
        assert_eq!(rfc2822(at(951_782_400)), "Tue, 29 Feb 2000 00:00:00 +0000");
    }
}
