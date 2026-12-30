use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use xtask::changelog::{fragment_paths, try_assemble_changelog};
use xtask::tasks::splice_progress;
use xtask::{
    apt, bundle, check, check_commit_msg, cmaps, docker, hooks, load_tasks, lsp, notices, packages,
    prereqs, render_progress,
};

mod mark_latest;

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  check [--fast]                    run the quality gate (--fast: formatters, Biome, typos, tasks)
  tasks                             validate docs/tasks and regenerate the progress table
  prereqs                           list missing tools with install commands
  hooks                             install the pre-commit and commit-msg git hooks
  commit-msg <file>                 check a commit message file
  changelog <version> [--date D]    assemble changelog.d fragments into CHANGELOG.md
  notices                           regenerate the dependency notices in THIRD_PARTY_NOTICES.md
  cmaps                             list the copied PDF character maps for the core
  bundle-prep [--target TRIPLE]     build and stage the sidecar and the keychain helpers for a
                                    release bundle
  packages <version> <SHA256SUMS>   fill the Homebrew, Scoop and winget manifests into
                                    target/packages
  apt-repo <version> <folder> <out> [--date D]
                                    write the apt repository indexes for a release's .deb files
  mark-latest --releases F --latest T|none --ancestors F --changelog-version V
                                    print the pre-release on main to mark as the latest release
  linux                             run the gate in a Linux container (Docker)
  lsp [--install] <group>…|all      install the pinned language servers, or run their samples
  windows-check                     compile and lint for Windows in a container (Docker)";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let root = root();
    let result = match args.as_slice() {
        ["check"] => check::run_check(&root, false).map_err(|_| String::new()),
        ["check", "--fast"] => check::run_check(&root, true).map_err(|_| String::new()),
        ["tasks"] => tasks(&root),
        ["prereqs"] => prereqs::report(&root),
        ["hooks"] => install_hooks(&root),
        ["commit-msg", file] => commit_msg(Path::new(file)),
        ["changelog", version] => changelog(&root, version, &today()),
        ["changelog", version, "--date", date] => changelog(&root, version, date),
        ["notices"] => write_notices(&root),
        ["cmaps"] => cmaps::write(&root),
        ["bundle-prep"] => bundle::prepare(&root, None),
        ["bundle-prep", "--target", triple] => bundle::prepare(&root, Some(triple)),
        ["apt-repo", version, folder, out] => apt_repo(version, folder, out, None),
        ["apt-repo", version, folder, out, "--date", date] => {
            apt_repo(version, folder, out, Some(date))
        }
        ["packages", version, sums] => write_packages(&root, version, Path::new(sums)),
        ["mark-latest", rest @ ..] => mark_latest::run(rest),
        ["linux"] => docker::linux(&root),
        ["windows-check"] => docker::windows_check(&root),
        ["lsp", rest @ ..] => lsp::run(&root, rest),
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            if !msg.is_empty() {
                eprintln!("{msg}");
            }
            ExitCode::FAILURE
        }
    }
}

fn apt_repo(version: &str, folder: &str, out: &str, date: Option<&str>) -> Result<(), String> {
    for path in apt::write_repo(version, Path::new(folder), Path::new(out), date)? {
        println!("{}", path.display());
    }
    Ok(())
}

fn tasks(root: &Path) -> Result<(), String> {
    let dir = root.join("docs/tasks");
    let tasks = load_tasks(&dir).map_err(|errors| {
        let list: Vec<String> = errors.iter().map(|e| format!("  - {e}")).collect();
        format!("invalid task files:\n{}", list.join("\n"))
    })?;
    let readme = dir.join("README.md");
    let text = fs::read_to_string(&readme)
        .map_err(|e| format!("{}: {e}", readme.display()))?
        .replace("\r\n", "\n");
    let updated = splice_progress(&text, &render_progress(&tasks))
        .ok_or_else(|| format!("{} lacks the progress markers", readme.display()))?;
    if updated == text {
        println!("{} tasks valid; progress table up to date", tasks.len());
    } else {
        fs::write(&readme, updated).map_err(|e| format!("{}: {e}", readme.display()))?;
        println!("{} tasks valid; progress table updated", tasks.len());
    }
    Ok(())
}

fn write_notices(root: &Path) -> Result<(), String> {
    let (current, updated) = notices::expected(root)?;
    if current == updated {
        println!("{} is up to date", notices::NOTICES);
    } else {
        let path = root.join(notices::NOTICES);
        fs::write(&path, updated).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("updated {}", notices::NOTICES);
    }
    Ok(())
}

fn write_packages(root: &Path, version: &str, sums: &Path) -> Result<(), String> {
    let out = root.join("target/packages");
    for path in packages::write_all(root, version, sums, &out)? {
        println!("wrote {}", path.display());
    }
    Ok(())
}

fn install_hooks(root: &Path) -> Result<(), String> {
    let written = hooks::install_hooks(root).map_err(|e| format!("installing hooks: {e}"))?;
    for path in written {
        println!("wrote {}", path.display());
    }
    Ok(())
}

fn commit_msg(file: &Path) -> Result<(), String> {
    let msg = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    check_commit_msg(&msg).map_err(|e| format!("commit message rejected: {e}"))
}

fn changelog(root: &Path, version: &str, date: &str) -> Result<(), String> {
    let dir = root.join("changelog.d");
    let fragments = fragment_paths(&dir)?;
    if fragments.is_empty() {
        return Err(format!("no fragments in {}", dir.display()));
    }
    let path = root.join("CHANGELOG.md");
    let current = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let updated = try_assemble_changelog(&dir, version, date, &current)?;
    fs::write(&path, updated).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("added [{version}] - {date} to CHANGELOG.md; deleted fragments:");
    for f in fragments {
        fs::remove_file(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        println!("  {}", f.strip_prefix(root).unwrap_or(&f).display());
    }
    Ok(())
}

fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
