use std::fs;
use std::path::Path;

// The page policy run builds its own test binary only, not every test binary of the app.
#[test]
fn page_policy_run_builds_one_test_binary() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/check.rs");
    let check = fs::read_to_string(&path).unwrap();
    let at = check
        .find("fn page_policy_run(")
        .expect("check.rs has the run");
    let run = &check[at..];
    let run = &run[..run.find("\n}\n").expect("the run ends")];
    let args: Vec<&str> = run
        .lines()
        .map(str::trim)
        .filter_map(|l| l.strip_prefix('"')?.strip_suffix("\","))
        .collect();
    let test = args.iter().position(|a| *a == "--test").expect("--test");
    assert_eq!(args.get(test + 1), Some(&"page_policy"), "{args:?}");
}
