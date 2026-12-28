use std::fs;
use std::path::{Path, PathBuf};

use xtask::llvm_cov::{export_args, name_pattern, object_files, response_file, target_names};

fn names() -> Vec<String> {
    let metadata = serde_json::json!({
        "workspace_members": ["a", "b"],
        "packages": [
            {"id": "a", "name": "peroun-cli", "targets": [
                {"name": "peroun_cli", "kind": ["lib"]},
                {"name": "cli_fake", "kind": ["bin"]},
                {"name": "run", "kind": ["test"]},
                {"name": "build-script-build", "kind": ["custom-build"]},
            ]},
            {"id": "b", "name": "peroun", "targets": [
                {"name": "peroun_lib", "kind": ["staticlib", "cdylib", "rlib"]},
            ]},
            {"id": "dep", "name": "serde", "targets": [{"name": "serde", "kind": ["lib"]}]},
        ]
    });
    target_names(&metadata)
}

#[test]
fn target_names_cover_members_and_skip_build_scripts_and_dependencies() {
    assert_eq!(
        names(),
        [
            "cli_fake",
            "peroun",
            "peroun-cli",
            "peroun_cli",
            "peroun_lib",
            "run"
        ]
    );
}

#[test]
fn the_name_pattern_matches_hashed_and_library_stems() {
    let re = name_pattern(&names());
    for stem in [
        "run-0123abcd",
        "cli_fake",
        "peroun_cli-89ab",
        "peroun-cli",
        "libperoun_lib",
        "peroun",
    ] {
        assert!(re.is_match(stem), "{stem}");
    }
    for stem in [
        "serde-0123",
        "build_script_build-0123",
        "run-xyz",
        "runner",
        "cli-fake",
    ] {
        assert!(!re.is_match(stem), "{stem}");
    }
}

fn touch(path: &Path, exec: bool) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"x").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = if exec { 0o755 } else { 0o644 };
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }
    #[cfg(not(unix))]
    let _ = exec;
}

fn rel(root: &Path, files: Vec<PathBuf>) -> Vec<String> {
    files
        .iter()
        .map(|f| {
            f.strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

#[cfg(unix)]
#[test]
fn objects_follow_the_cargo_build_dir_layout() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    for (f, exec) in [
        ("cli_fake", true),
        ("peroun", true),
        ("peroun.d", true),
        ("build/run/0123abcd/out/run-0123abcd", true),
        ("build/run/0123abcd/out/run-0123abcd.d", false),
        ("build/run/0123abcd/fingerprint/run-0123abcd", true),
        ("build/peroun-cli/4567/out/peroun_cli-4567", true),
        ("build/peroun-cli/4567/out/libperoun_cli-4567.rlib", true),
        ("build/peroun-cli/89ab/run/.keep", false),
        ("build/peroun-cli/89ab/out/peroun_cli-89ab", true),
        ("build/peroun-cli-cdef/out/peroun_cli-cdef", true),
        ("build/peroun/aaaa/out/libperoun_lib.dylib", true),
        ("build/peroun/aaaa/out/libperoun_lib.a", false),
        ("build/serde/bbbb/out/serde-bbbb", true),
        ("incremental/run-0123/run-0123abcd", true),
        ("examples/peroun_cli", true),
    ] {
        touch(&d.join(f), exec);
    }
    let found = rel(d, object_files(d, &name_pattern(&names()), false));
    assert_eq!(
        found,
        [
            "build/peroun-cli/4567/out/peroun_cli-4567",
            "build/peroun/aaaa/out/libperoun_lib.dylib",
            "build/run/0123abcd/out/run-0123abcd",
            "cli_fake",
            "examples/peroun_cli",
            "peroun",
        ]
    );
}

#[test]
fn windows_objects_are_exe_and_dll_files() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    for f in [
        "cli_fake.exe",
        "cli_fake.pdb",
        "build/run/0123abcd/out/run-0123abcd.exe",
        "build/run/0123abcd/out/run-0123abcd.pdb",
        "build/peroun/aaaa/out/peroun_lib.dll",
        "build/peroun/aaaa/out/peroun_lib.lib",
    ] {
        touch(&d.join(f), false);
    }
    let found = rel(d, object_files(d, &name_pattern(&names()), true));
    assert_eq!(
        found,
        [
            "build/peroun/aaaa/out/peroun_lib.dll",
            "build/run/0123abcd/out/run-0123abcd.exe",
            "cli_fake.exe",
        ]
    );
}

#[test]
fn the_response_file_quotes_each_object_for_its_os() {
    let windows = response_file(&[PathBuf::from(r"D:\a\my repo\target\run-1.exe")], true);
    assert_eq!(windows, "-object\n\"D:\\a\\my repo\\target\\run-1.exe\"\n");
    let unix = response_file(
        &[PathBuf::from("/a b/run-1"), PathBuf::from("/q\"\\/x")],
        false,
    );
    assert_eq!(unix, "-object\n\"/a b/run-1\"\n-object\n\"/q\\\"\\\\/x\"\n");
}

#[test]
fn the_export_command_line_does_not_grow_with_the_objects() {
    let args = export_args(Path::new("t/coverage.profdata"), Path::new("t/objects.rsp"));
    let args: Vec<_> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        args,
        [
            "export",
            "-format=text",
            "-summary-only",
            "-instr-profile=t/coverage.profdata",
            "@t/objects.rsp",
        ]
    );
}
