use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const MCP_HELPER: &str = "peroun-mcp-env";

const BIN: &str = "bin";

fn refused(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

/// Copies the bundled helper to `<data_dir>/bin`, a folder only the user can reach, and
/// returns that path. The agent's configuration keeps the path for good, so it must not point
/// into a mount, a temporary folder or a translocated app that changes between launches.
pub fn install_helper(source: &Path, data_dir: &Path) -> io::Result<PathBuf> {
    if data_dir.is_relative() {
        return Err(refused("the data folder must be an absolute path"));
    }
    if fs::symlink_metadata(data_dir).is_err() {
        private_dir_builder(true).create(data_dir)?;
    }
    real_dir(data_dir, "the data folder must not be a link")?;
    let bin = data_dir.join(BIN);
    match private_dir_builder(false).create(&bin) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    real_dir(&bin, "the helper folder must not be a link")?;
    set_private(&bin)?;
    let target = bin.join(format!("{MCP_HELPER}{}", std::env::consts::EXE_SUFFIX));
    let bytes = fs::read(source)?;
    if holds(&target, &bytes)? {
        set_private(&target)?;
        return Ok(target);
    }
    let tmp = write_temp(&bin, &bytes)?;
    if let Err(e) = replace(&tmp, &target, &bin) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(target)
}

fn private_dir_builder(recursive: bool) -> fs::DirBuilder {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(recursive);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
}

fn real_dir(path: &Path, link_error: &'static str) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(refused(link_error));
    }
    if !meta.is_dir() {
        return Err(refused("not a folder"));
    }
    Ok(())
}

#[cfg(unix)]
fn set_private(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn set_private(_: &Path) -> io::Result<()> {
    Ok(())
}

/// Whether `target` is a plain file with exactly `bytes`; a link never counts.
fn holds(target: &Path, bytes: &[u8]) -> io::Result<bool> {
    match fs::symlink_metadata(target) {
        Ok(meta) if meta.is_file() && meta.len() == bytes.len() as u64 => {
            Ok(fs::read(target)? == bytes)
        }
        Ok(_) => Ok(false),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

fn unique_name(kind: &str) -> String {
    let id = crate::new_mcp_entry_id();
    let digits = id.trim_start_matches("mcp-");
    format!(".{MCP_HELPER}-{digits}.{kind}")
}

fn write_temp(bin: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let tmp = bin.join(unique_name("tmp"));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o700);
    }
    let written = opts.open(&tmp).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        set_private(&tmp)
    });
    match written {
        Ok(()) => Ok(tmp),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

#[cfg(not(windows))]
fn replace(tmp: &Path, target: &Path, _: &Path) -> io::Result<()> {
    fs::rename(tmp, target)
}

/// A running helper cannot be overwritten on Windows, but it can be moved aside.
#[cfg(windows)]
fn replace(tmp: &Path, target: &Path, bin: &Path) -> io::Result<()> {
    if let Ok(entries) = fs::read_dir(bin) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(&format!(".{MCP_HELPER}-")) && name.ends_with(".old") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    if fs::rename(tmp, target).is_ok() {
        return Ok(());
    }
    fs::rename(target, bin.join(unique_name("old")))?;
    fs::rename(tmp, target)
}
