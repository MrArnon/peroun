use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_lib::viewer::limits::{
    QUERIES_MAX, QUERY_BAD_PATH, QUERY_BUSY, QUERY_BUSY_TABLE, QUERY_DOT_LINE, QUERY_ERROR_SHOWN,
    QUERY_MAX_BYTES, QUERY_MAX_ROWS, QUERY_MAX_STDERR, QUERY_MAX_STDOUT, QUERY_NO_READER,
    QUERY_NO_TOOL, QUERY_NOT_LOCKED, QUERY_SENTINEL, QUERY_TIMED_OUT, QUERY_TIMEOUT,
    QUERY_TOO_MUCH, QUERY_TOO_OLD,
};
use peroun_lib::viewer::prefs;
use peroun_lib::viewer::query::{
    QueryDeps, QueryToolState, pick_with, prelude, query_with, quote, reset_with, stop_with,
    tool_with,
};
use peroun_lib::viewer::tables::{TableFormat, TableSource, TableState};
use serde_json::Value;

const CLOSED: &str = "This table is closed";
const REFUSED: &str = "Peroun cannot open this file here";
const GONE: &str = "The file was moved or deleted";
const TOOL_FILE: &str = if cfg!(windows) {
    "duckdb.exe"
} else {
    "duckdb"
};
const RUN_WAIT: Duration = Duration::from_secs(30);
const JWT: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJmYWtlLXVzZXIifQ.ZmFrZS1zaWduYXR1cmUtMDAwMA";

fn fake_program() -> PathBuf {
    let path = std::env::var_os("PEROUN_FAKE_QUERY_TOOL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let name = if cfg!(windows) {
                "fake-query-tool.exe"
            } else {
                "fake-query-tool"
            };
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/debug")
                .join(name)
        });
    assert!(
        path.is_file(),
        "the fake query tool is missing at {}; `cargo xtask check` builds it and sets \
         PEROUN_FAKE_QUERY_TOOL",
        path.display()
    );
    path
}

/// The path the tool sees as its working folder (macOS temporary folders are behind a link).
fn real(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_path_buf()
    } else {
        std::fs::canonicalize(path).unwrap()
    }
}

fn same(answer: &Value, expected: &Path) -> bool {
    let Some(text) = answer.as_str() else {
        return false;
    };
    std::fs::canonicalize(text).ok() == std::fs::canonicalize(expected).ok()
}

fn tool_in(dir: &Path, version: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(TOOL_FILE);
    std::fs::copy(fake_program(), &path).unwrap();
    std::fs::write(path.with_extension("version"), version).unwrap();
    path
}

fn login(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

fn js(value: impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

fn bare(version: &Value) -> String {
    version
        .as_str()
        .unwrap_or_default()
        .trim_start_matches('v')
        .to_string()
}

fn count(limit: impl TryInto<u64>) -> u64 {
    limit.try_into().ok().expect("a limit that fits")
}

fn size(limit: impl TryInto<usize>) -> usize {
    limit.try_into().ok().expect("a limit that fits")
}

fn platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "osx_arm64",
        ("macos", _) => "osx_amd64",
        ("linux", "aarch64") => "linux_arm64",
        ("linux", _) => "linux_amd64",
        ("windows", "aarch64") => "windows_arm64",
        _ => "windows_amd64",
    }
}

fn install_extension(home: &Path, version: &str) {
    let dir = home
        .join(".duckdb")
        .join("extensions")
        .join(version)
        .join(platform());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("excel.duckdb_extension"), b"fake extension bytes").unwrap();
}

struct Rig {
    _dir: tempfile::TempDir,
    base: PathBuf,
    root: PathBuf,
    home: PathBuf,
    scratch: PathBuf,
    bin: PathBuf,
    log: PathBuf,
    tables: TableState,
    tool: QueryToolState,
}

impl Rig {
    fn new() -> Rig {
        Rig::with("v1.4.4 fake000000", false)
    }

    fn with(version: &str, spreadsheet: bool) -> Rig {
        let dir = tempfile::Builder::new()
            .prefix("fake-query")
            .tempdir()
            .unwrap();
        let base = real(dir.path());
        let (root, home, scratch) = (
            base.join("granted"),
            base.join("home"),
            base.join("scratch"),
        );
        for d in [&root, &home, &scratch] {
            std::fs::create_dir_all(d).unwrap();
        }
        let bin = base.join("bin");
        tool_in(&bin, version);
        if spreadsheet {
            install_extension(&home, version.split_whitespace().next().unwrap());
        }
        let tool = QueryToolState::default();
        let found = js(tool_with(&tool, &login(&[&bin]), None, &home));
        assert_eq!(found["usable"], true, "{found}");
        assert_eq!(found["spreadsheet"], spreadsheet, "{found}");
        let log = base.join("log.jsonl");
        Rig {
            _dir: dir,
            base,
            root,
            home,
            scratch,
            bin,
            log,
            tables: TableState::default(),
            tool,
        }
    }

    fn env(&self, extra: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut env = vec![
            ("PATH".to_string(), self.bin.to_string_lossy().into_owned()),
            (
                "FAKE_TOOL_LOG".to_string(),
                self.log.to_string_lossy().into_owned(),
            ),
            ("FAKE_TOOL_MODE".to_string(), "result".to_string()),
        ];
        for (name, value) in extra {
            env.retain(|(k, _)| k != name);
            env.push((name.to_string(), value.to_string()));
        }
        env
    }

    fn deps<'a>(&'a self, env: &'a [(String, String)], timeout: Duration) -> QueryDeps<'a> {
        QueryDeps {
            tables: &self.tables,
            tool: &self.tool,
            env,
            scratch: &self.scratch,
            timeout,
        }
    }

    fn ask(&self, id: &str, sql: &str, extra: &[(&str, &str)]) -> Result<Value, String> {
        let env = self.env(extra);
        query_with(&self.deps(&env, RUN_WAIT), id, sql).map(js)
    }

    fn table(&self, name: &str, body: &str) -> (String, PathBuf) {
        let path = self.root.join(name);
        std::fs::write(&path, body).unwrap();
        let path = real(&path);
        let table = peroun_tables::Table::open(&path).unwrap();
        let source = TableSource {
            path: path.clone(),
            root: self.root.clone(),
            format: TableFormat::Csv,
            delimiter: Some(','),
            header: true,
        };
        (self.tables.insert(Box::new(table), Some(source)), path)
    }

    /// A table whose source is a synthetic file of another format, served by a CSV's rows.
    fn table_as(&self, name: &str, format: TableFormat) -> String {
        let backing = self.root.join(format!("backing-{name}.csv"));
        std::fs::write(&backing, "name,n\nfig,3\n").unwrap();
        let path = self.root.join(name);
        std::fs::write(&path, b"PK\x03\x04 fake workbook bytes").unwrap();
        let table = peroun_tables::Table::open(&backing).unwrap();
        let source = TableSource {
            path: real(&path),
            root: self.root.clone(),
            format,
            delimiter: None,
            header: true,
        };
        self.tables.insert(Box::new(table), Some(source))
    }

    fn runs(&self) -> Vec<Value> {
        let text = std::fs::read_to_string(&self.log).unwrap_or_default();
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn wait_for_runs(&self, n: usize) -> Vec<Value> {
        let start = Instant::now();
        loop {
            let runs = self.runs();
            if runs.len() >= n {
                return runs;
            }
            assert!(
                start.elapsed() < RUN_WAIT,
                "{} of {n} runs started",
                runs.len()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn scratch_is_empty(&self) -> bool {
        std::fs::read_dir(&self.scratch).unwrap().next().is_none()
    }
}

fn kind(outcome: &Value) -> &str {
    outcome["kind"].as_str().unwrap_or_default()
}

fn refused(answer: Result<Value, String>) -> String {
    let outcome = answer.expect("an outcome");
    assert_eq!(kind(&outcome), "refused", "{outcome}");
    outcome["line"].as_str().unwrap().to_string()
}

/// A refusal before the tool starts, as an outcome or as the command's error.
fn refusal(answer: Result<Value, String>) -> String {
    match answer {
        Err(e) => e,
        Ok(outcome) => refused(Ok(outcome)),
    }
}

fn error_text(answer: Result<Value, String>) -> String {
    let outcome = answer.expect("an outcome");
    assert_eq!(kind(&outcome), "error", "{outcome}");
    outcome["text"].as_str().unwrap().to_string()
}

fn result(answer: Result<Value, String>) -> (String, Value, bool) {
    let outcome = answer.expect("an outcome");
    assert_eq!(kind(&outcome), "result", "{outcome}");
    let table = outcome["table"].clone();
    let id = table["tableId"].as_str().expect("a table id").to_string();
    (id, table, outcome["cut"].as_bool().expect("cut"))
}

fn columns(info: &Value) -> Vec<String> {
    info["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect()
}

fn rows(rig: &Rig, id: &str) -> Vec<Vec<Option<String>>> {
    let page = js(rig.tables.rows_with(id, 0, 500).unwrap());
    page["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let cells = row.as_array().unwrap().iter();
            cells.map(|c| c.as_str().map(str::to_string)).collect()
        })
        .collect()
}

fn empty_cell(cell: &Option<String>) -> bool {
    cell.as_deref().is_none_or(str::is_empty)
}

fn alive(pid: u64) -> bool {
    if cfg!(windows) {
        let filter = format!("PID eq {pid}");
        let out = std::process::Command::new("tasklist")
            .args(["/FI", &filter, "/NH"])
            .output()
            .unwrap();
        return String::from_utf8_lossy(&out.stdout).contains(&pid.to_string());
    }
    if cfg!(target_os = "linux") {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        let state = stat.rsplit(')').next().unwrap_or_default().trim_start();
        return !stat.is_empty() && !state.starts_with('Z');
    }
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

fn gone(pid: u64) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        if !alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

fn pid_of(run: &Value) -> u64 {
    run["pid"].as_u64().expect("the run's pid")
}

fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.trim_end_matches('\r').trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn position(lines: &[String], start: &str) -> usize {
    lines
        .iter()
        .position(|l| l.starts_with(start))
        .unwrap_or_else(|| panic!("no line starting {start:?} in {lines:#?}"))
}

fn source(path: &Path, root: &Path, format: TableFormat) -> TableSource {
    TableSource {
        path: path.to_path_buf(),
        root: root.to_path_buf(),
        format,
        delimiter: Some(','),
        header: true,
    }
}

fn q(path: &Path) -> String {
    quote(&path.to_string_lossy()).unwrap()
}

#[test]
fn the_tool_is_found_on_the_login_path() {
    let dir = tempfile::tempdir().unwrap();
    let base = real(dir.path());
    let (empty, home) = (base.join("empty"), base.join("home"));
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let program = tool_in(&base.join("bin"), "v1.4.4 fake000000");

    let found = js(tool_with(
        &QueryToolState::default(),
        &login(&[&empty, &base.join("bin")]),
        None,
        &home,
    ));
    assert_eq!(found["found"], true, "{found}");
    assert_eq!(found["usable"], true, "{found}");
    assert_eq!(found["chosen"], false, "{found}");
    assert_eq!(found["line"], Value::Null, "{found}");
    assert!(same(&found["path"], &program), "{found}");
    assert_eq!(bare(&found["version"]), "1.4.4", "{found}");

    assert_eq!(QUERY_NO_TOOL, "No query tool found");
    let none = js(tool_with(
        &QueryToolState::default(),
        &login(&[&empty]),
        None,
        &home,
    ));
    assert_eq!(none["found"], false, "{none}");
    assert_eq!(none["usable"], false, "{none}");
    assert_eq!(none["path"], Value::Null, "{none}");
    assert_eq!(none["line"], QUERY_NO_TOOL, "{none}");
}

#[test]
fn the_version_floor_is_checked() {
    let cases: [(&str, Option<&str>, bool); 9] = [
        ("v1.2.0 5f5512b827", Some("1.2.0"), true),
        ("v2.0.1 (Cyanoptera) 8d78114e90", Some("2.0.1"), true),
        ("v1.10.0 fake000000", Some("1.10.0"), true),
        ("build v1.2.0 (v0.1.0)", Some("1.2.0"), true),
        ("v1.1.3 19864453f7", Some("1.1.3"), false),
        ("v1.1.999 fake000000", Some("1.1.999"), false),
        ("v0.9.0 then v2.0.1", Some("0.9.0"), false),
        ("fake tool without a version", None, false),
        ("1.3.0 fake000000", None, false),
    ];
    for (line, version, usable) in cases {
        let dir = tempfile::tempdir().unwrap();
        let base = real(dir.path());
        std::fs::create_dir_all(base.join("home")).unwrap();
        tool_in(&base.join("bin"), line);
        let tool = js(tool_with(
            &QueryToolState::default(),
            &login(&[&base.join("bin")]),
            None,
            &base.join("home"),
        ));
        assert_eq!(tool["found"], true, "{line}: {tool}");
        assert_eq!(tool["usable"], usable, "{line}: {tool}");
        if let Some(version) = version {
            assert_eq!(bare(&tool["version"]), version, "{line}: {tool}");
            if !usable {
                assert_eq!(tool["line"], QUERY_TOO_OLD, "{line}: {tool}");
            }
        }
    }
}

fn sources(dir: &Path, into: &mut String) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|e| e == "rs") {
            into.push_str(&std::fs::read_to_string(&path).unwrap());
            into.push('\n');
        }
    }
}

fn parameters<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let needle = format!("fn {name}(");
    text.match_indices(&needle)
        .map(|(at, _)| {
            let start = at + needle.len();
            let mut depth = 1;
            let end = text[start..]
                .char_indices()
                .find(|&(_, c)| {
                    depth += match c {
                        '(' => 1,
                        ')' => -1,
                        _ => 0,
                    };
                    depth == 0
                })
                .map(|(i, _)| start + i)
                .unwrap();
            &text[start..end]
        })
        .collect()
}

fn no_command_takes_a_program_path() {
    let mut text = String::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut text,
    );
    for name in ["query_tool", "query_tool_pick", "query_tool_reset"] {
        let found = parameters(&text, name);
        assert!(!found.is_empty(), "the {name} command is defined");
        for params in found {
            for kind in ["String", "str", "Path", "OsStr"] {
                assert!(!params.contains(kind), "{name} takes {kind}: ({params})");
            }
        }
    }
}

struct Choice {
    _dir: tempfile::TempDir,
    base: PathBuf,
    home: PathBuf,
    config: PathBuf,
    on_path: PathBuf,
    picked: PathBuf,
    path: OsString,
}

fn choice() -> Choice {
    let dir = tempfile::tempdir().unwrap();
    let base = real(dir.path());
    let (home, config) = (base.join("home"), base.join("config"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&config).unwrap();
    let on_path = tool_in(&base.join("path-bin"), "v1.3.0 fake000000");
    let picked = tool_in(&base.join("picked-bin"), "v2.0.1 (Cyanoptera) 8d78114e90");
    let path = login(&[&base.join("path-bin")]);
    Choice {
        _dir: dir,
        base,
        home,
        config,
        on_path,
        picked,
        path,
    }
}

fn kept(config: &Path) -> Option<PathBuf> {
    prefs::load(config).query_tool
}

#[test]
fn the_program_comes_from_the_dialog() {
    let c = choice();
    let state = QueryToolState::default();
    let first = js(tool_with(&state, &c.path, None, &c.home));
    let untouched = js(pick_with(&state, &c.config, &c.path, &c.home, &|| None));
    assert_eq!(untouched, first, "a cancelled dialog changes nothing");
    assert!(same(&untouched["path"], &c.on_path), "{untouched}");
    assert_eq!(untouched["chosen"], false, "{untouched}");
    assert!(
        !c.config.join("viewers.json").exists(),
        "a cancelled dialog writes nothing"
    );

    let offered = c.base.join("picked-bin").join(".").join(TOOL_FILE);
    let chosen = js(pick_with(&state, &c.config, &c.path, &c.home, &|| {
        Some(offered.clone())
    }));
    assert_eq!(chosen["chosen"], true, "{chosen}");
    assert_eq!(chosen["usable"], true, "{chosen}");
    assert!(
        same(&chosen["path"], &c.picked),
        "the pick wins over the PATH: {chosen}"
    );
    assert_eq!(bare(&chosen["version"]), "2.0.1", "{chosen}");

    let canonical = std::fs::canonicalize(&c.picked).unwrap();
    let stored = kept(&c.config).expect("the pick is kept");
    if cfg!(windows) {
        assert_eq!(std::fs::canonicalize(&stored).unwrap(), canonical);
    } else {
        assert_eq!(stored, canonical, "the canonical form is kept");
    }
    let file = std::fs::read_to_string(c.config.join("viewers.json")).unwrap();
    let file: Value = serde_json::from_str(&file).unwrap();
    assert!(same(&file["queryTool"], &c.picked), "{file}");

    let next = js(tool_with(
        &QueryToolState::default(),
        &c.path,
        Some(&stored),
        &c.home,
    ));
    assert!(
        same(&next["path"], &c.picked),
        "the kept choice wins: {next}"
    );
    assert_eq!(next["chosen"], true, "{next}");
    let missing = c.base.join("gone-bin").join(TOOL_FILE);
    let fallback = js(tool_with(
        &QueryToolState::default(),
        &c.path,
        Some(&missing),
        &c.home,
    ));
    assert!(
        same(&fallback["path"], &c.on_path),
        "a missing choice gives way: {fallback}"
    );

    let bytes = std::fs::read(c.config.join("viewers.json")).unwrap();
    let again = js(pick_with(&state, &c.config, &c.path, &c.home, &|| None));
    assert_eq!(again, chosen, "a cancelled dialog changes nothing");
    assert_eq!(std::fs::read(c.config.join("viewers.json")).unwrap(), bytes);

    no_command_takes_a_program_path();
}

#[test]
fn use_found_resets_the_choice() {
    let c = choice();
    let state = QueryToolState::default();
    let picked = c.picked.clone();
    let chosen = js(pick_with(&state, &c.config, &c.path, &c.home, &|| {
        Some(picked.clone())
    }));
    assert!(same(&chosen["path"], &c.picked), "{chosen}");
    assert!(kept(&c.config).is_some());

    let reset = js(reset_with(&state, &c.config, &c.path, &c.home));
    assert_eq!(reset["chosen"], false, "{reset}");
    assert!(
        same(&reset["path"], &c.on_path),
        "the PATH's tool again: {reset}"
    );
    assert_eq!(bare(&reset["version"]), "1.3.0", "{reset}");
    assert_eq!(kept(&c.config), None, "queryTool is cleared");
    if let Ok(text) = std::fs::read_to_string(c.config.join("viewers.json")) {
        let file: Value = serde_json::from_str(&text).unwrap();
        assert!(file.get("queryTool").is_none_or(Value::is_null), "{file}");
    }
}

#[test]
fn the_spreadsheet_extension_is_found_under_home() {
    let version = "v2.0.1";
    let dir = tempfile::tempdir().unwrap();
    let base = real(dir.path());
    let path = login(&[&base.join("bin")]);
    tool_in(&base.join("bin"), "v2.0.1 (Cyanoptera) 8d78114e90");
    let (with, without, elsewhere) = (base.join("with"), base.join("without"), base.join("other"));
    for home in [&with, &without, &elsewhere] {
        std::fs::create_dir_all(home).unwrap();
    }
    install_extension(&with, version);
    install_extension(&elsewhere, version);

    let found = js(tool_with(&QueryToolState::default(), &path, None, &with));
    assert_eq!(found["spreadsheet"], true, "{found}");
    let missing = js(tool_with(&QueryToolState::default(), &path, None, &without));
    assert_eq!(
        missing["spreadsheet"], false,
        "only the given home counts: {missing}"
    );
    assert_eq!(missing["usable"], true, "{missing}");
}

#[test]
fn arguments_are_exact() {
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\npear,1\n");
    result(rig.ask(&id, "SELECT 42 AS x", &[]));
    let runs = rig.runs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    let run = &runs[0];
    let args: Vec<&str> = run["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    let cwd = PathBuf::from(run["cwd"].as_str().unwrap());
    assert_eq!(args.len(), 4, "{args:?}");
    assert_eq!(args[0], "-init");
    assert_eq!(Path::new(args[1]), cwd.join("init.sql"), "{args:?}");
    assert_eq!(&args[2..], ["-bail", "-json"]);
    assert_eq!(
        cwd.parent(),
        Some(rig.scratch.as_path()),
        "a new folder under the scratch folder"
    );
    assert_eq!(run["init"], "", "init.sql is empty: {run}");
}

#[test]
fn standard_input_is_the_locked_prelude() {
    let rig = Rig::new();
    let (id, path) = rig.table("data.csv", "name,n\nfig,3\npear,1\n");
    let sql = "SELECT name FROM t\nWHERE n > 1";
    result(rig.ask(&id, sql, &[]));
    let run = &rig.runs()[0];
    let stdin = run["stdin"].as_str().unwrap();
    let cwd = PathBuf::from(run["cwd"].as_str().unwrap());
    let source = rig.tables.source_of(&id).expect("the table's source");
    let expected = prelude(&source, &cwd, false).unwrap();
    assert_eq!(stdin, format!("{expected}\n{sql}"));

    let got = lines(&expected);
    let load = position(&got, "CREATE TABLE t AS SELECT * FROM read_csv(");
    let external = position(&got, "SET enable_external_access = false;");
    let lock = position(&got, "SET lock_configuration = true;");
    let safe = position(&got, ".safe_mode");
    let sentinel = position(&got, "SELECT 'peroun-locked' AS l;");
    assert!(
        load < external && external < lock && lock < safe && safe < sentinel,
        "{got:#?}"
    );
    assert_eq!(sentinel, got.len() - 1, "the sentinel is last");
    assert_eq!(QUERY_SENTINEL, "peroun-locked");
    if cfg!(unix) {
        let want = [
            "SET autoinstall_known_extensions = false;".to_string(),
            "SET autoload_known_extensions = false;".to_string(),
            "SET allow_community_extensions = false;".to_string(),
            format!("SET temp_directory = {};", q(&cwd.join("tmp"))),
            "SET max_temp_directory_size = '4GiB';".to_string(),
            "SET memory_limit = '2GB';".to_string(),
            "SET threads = 4;".to_string(),
            format!(
                "CREATE TABLE t AS SELECT * FROM read_csv({}, delim = ',', header = true);",
                q(&path)
            ),
            "SET enable_external_access = false;".to_string(),
            "SET lock_configuration = true;".to_string(),
            ".safe_mode".to_string(),
            "SELECT 'peroun-locked' AS l;".to_string(),
        ];
        assert_eq!(got, want);
    }
}

#[test]
fn parquet_and_xlsx_preludes() {
    let dir = tempfile::tempdir().unwrap();
    let root = real(dir.path());
    let scratch = root.join("run");
    let parquet = root.join("data.parquet");
    let got = lines(
        &prelude(
            &source(&parquet, &root, TableFormat::Parquet),
            &scratch,
            false,
        )
        .unwrap(),
    );
    let want = format!(
        "CREATE TABLE t AS SELECT * FROM read_parquet({});",
        q(&parquet)
    );
    assert_eq!(got[position(&got, "CREATE TABLE t AS")], want);
    assert!(!got.iter().any(|l| l.starts_with("LOAD")), "{got:#?}");

    for (name, format, header) in [
        ("book.xlsx", TableFormat::Xlsx, true),
        ("macro.xlsm", TableFormat::Xlsm, false),
    ] {
        let path = root.join(name);
        let mut src = source(&path, &root, format.clone());
        src.header = header;
        let got = lines(&prelude(&src, &scratch, true).unwrap());
        let load = position(&got, "LOAD excel;");
        let create = position(&got, "CREATE TABLE t AS");
        let want = format!(
            "CREATE TABLE t AS SELECT * FROM read_xlsx({}, header = {header}, ignore_errors = true);",
            q(&path)
        );
        assert_eq!(got[create], want);
        assert!(load < create, "{got:#?}");
        assert!(create < position(&got, "SET enable_external_access = false;"));
        assert_eq!(got.last().unwrap(), "SELECT 'peroun-locked' AS l;");
        let src = source(&path, &root, format);
        assert_eq!(
            prelude(&src, &scratch, false),
            Err(QUERY_NO_READER),
            "{name}"
        );
    }

    for (name, format) in [
        ("old.xls", TableFormat::Xls),
        ("binary.xlsb", TableFormat::Xlsb),
        ("open.ods", TableFormat::Ods),
    ] {
        for spreadsheet in [false, true] {
            let src = source(&root.join(name), &root, format.clone());
            assert_eq!(
                prelude(&src, &scratch, spreadsheet),
                Err(QUERY_NO_READER),
                "{name}"
            );
        }
    }

    let mut tsv = source(&root.join("data.tsv"), &root, TableFormat::Tsv);
    tsv.delimiter = Some('\t');
    let got = prelude(&tsv, &scratch, false).expect("a TSV has a reader");
    assert!(got.contains("read_csv("), "{got}");
}

#[test]
fn xlsx_needs_the_installed_extension() {
    let without = Rig::with("v2.0.1 (Cyanoptera) 8d78114e90", false);
    let book = without.table_as("book.xlsx", TableFormat::Xlsx);
    assert_eq!(
        refusal(without.ask(&book, "SELECT * FROM t", &[])),
        QUERY_NO_READER
    );
    let ods = without.table_as("open.ods", TableFormat::Ods);
    assert_eq!(
        refusal(without.ask(&ods, "SELECT * FROM t", &[])),
        QUERY_NO_READER
    );
    assert!(without.runs().is_empty(), "nothing started");

    let with = Rig::with("v2.0.1 (Cyanoptera) 8d78114e90", true);
    let ods = with.table_as("open.ods", TableFormat::Ods);
    assert_eq!(
        refusal(with.ask(&ods, "SELECT * FROM t", &[])),
        QUERY_NO_READER
    );
    assert!(with.runs().is_empty(), "nothing started");
    let book = with.table_as("book.xlsx", TableFormat::Xlsx);
    result(with.ask(&book, "SELECT * FROM t", &[]));
    let stdin = with.runs()[0]["stdin"].as_str().unwrap().to_string();
    let got = lines(&stdin);
    assert!(
        position(&got, "LOAD excel;")
            < position(&got, "CREATE TABLE t AS SELECT * FROM read_xlsx(")
    );
}

#[test]
fn a_failed_prelude_stops_the_run() {
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    let (first, _, _) = result(rig.ask(&id, "SELECT 1", &[("FAKE_TOOL_RESULT", "[{\"a\":1}]")]));

    let text = error_text(rig.ask(&id, "SELECT 1", &[("FAKE_TOOL_MODE", "fail-prelude")]));
    assert!(
        text.contains("unrecognized configuration parameter \"fake_setting\""),
        "{text}"
    );
    rig.tables
        .status_with(&first)
        .expect("no result table replaced the first");

    let leaked = [
        ("FAKE_TOOL_MODE", "no-sentinel"),
        ("FAKE_TOOL_RESULT", "[{\"leak\":\"x\"}]"),
    ];
    assert_eq!(
        error_text(rig.ask(&id, "SELECT 1", &leaked)),
        QUERY_NOT_LOCKED
    );
    rig.tables
        .status_with(&first)
        .expect("no result table replaced the first");
    assert_eq!(rig.runs().len(), 3);
}

#[test]
fn dot_lines_are_refused() {
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    for sql in [
        ".shell x",
        "  .read y",
        "SELECT 1;\n.output z",
        "SELECT 1;\r\n\t.open w",
    ] {
        assert_eq!(refused(rig.ask(&id, sql, &[])), QUERY_DOT_LINE, "{sql:?}");
    }
    assert!(rig.runs().is_empty(), "the tool never started");
    result(rig.ask(&id, "SELECT .5", &[]));
    assert_eq!(rig.runs().len(), 1);
}

#[test]
fn paths_are_quoted_and_checked() {
    let rig = Rig::new();
    let (id, path) = rig.table("al'pha.csv", "name,n\nfig,3\n");
    result(rig.ask(&id, "SELECT * FROM t", &[]));
    let stdin = rig.runs()[0]["stdin"].as_str().unwrap().to_string();
    assert!(stdin.contains("al''pha.csv'"), "{stdin}");
    assert!(stdin.contains(&format!("read_csv({}", q(&path))), "{stdin}");

    let (moved, path) = rig.table("moved.csv", "name,n\nfig,3\n");
    std::fs::rename(&path, rig.base.join("moved.csv")).unwrap();
    let line = refusal(rig.ask(&moved, "SELECT * FROM t", &[]));
    assert!(line == REFUSED || line == GONE, "{line}");
    assert_eq!(rig.runs().len(), 1, "the moved file's query never started");

    #[cfg(unix)]
    {
        let (linked, path) = rig.table("linked.csv", "name,n\nfig,3\n");
        std::fs::write(rig.base.join("outside.csv"), "name,n\nout,1\n").unwrap();
        std::fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(rig.base.join("outside.csv"), &path).unwrap();
        assert_eq!(refusal(rig.ask(&linked, "SELECT * FROM t", &[])), REFUSED);
        assert_eq!(
            rig.runs().len(),
            1,
            "a file now outside its root is never passed"
        );
    }
}

#[cfg(unix)]
#[test]
fn control_characters_in_paths_are_refused() {
    let rig = Rig::new();
    let (id, path) = rig.table("line\nbreak.csv", "name,n\nfig,3\n");
    assert_eq!(
        refusal(rig.ask(&id, "SELECT * FROM t", &[])),
        QUERY_BAD_PATH
    );
    assert!(rig.runs().is_empty(), "nothing started");
    let src = source(&path, &rig.root, TableFormat::Csv);
    assert_eq!(prelude(&src, &rig.scratch, false), Err(QUERY_BAD_PATH));
}

#[cfg(windows)]
#[test]
fn verbatim_paths_are_plain_for_the_tool() {
    let scratch = tempfile::tempdir().unwrap();
    let root = Path::new(r"\\?\C:\fake-granted");
    let drive = source(
        Path::new(r"\\?\C:\fake-granted\data.csv"),
        root,
        TableFormat::Csv,
    );
    let got = prelude(&drive, scratch.path(), false).unwrap();
    assert!(
        got.contains(r"read_csv('C:\fake-granted\data.csv'"),
        "{got}"
    );

    let share = Path::new(r"\\?\UNC\fake-server\share");
    let unc = source(
        Path::new(r"\\?\UNC\fake-server\share\data.csv"),
        share,
        TableFormat::Csv,
    );
    let got = prelude(&unc, scratch.path(), false).unwrap();
    assert!(
        got.contains(r"read_csv('\\fake-server\share\data.csv'"),
        "{got}"
    );
    assert!(!got.contains(r"\\?\"), "{got}");

    let device = Path::new(r"\\?\GLOBALROOT\Device\FakeVolume\data.csv");
    let global = source(
        device,
        Path::new(r"\\?\GLOBALROOT\Device\FakeVolume"),
        TableFormat::Csv,
    );
    assert_eq!(prelude(&global, scratch.path(), false), Err(QUERY_BAD_PATH));
}

#[test]
fn scratch_paths_are_quoted() {
    let dir = tempfile::tempdir().unwrap();
    let base = real(dir.path());
    let scratch = base.join("o'name").join("run");
    let mut src = source(&base.join("data.csv"), &base, TableFormat::Csv);
    let got = lines(&prelude(&src, &scratch, false).unwrap());
    let temp = &got[position(&got, "SET temp_directory = '")];
    assert!(temp.contains("o''name"), "{temp}");
    assert!(temp.ends_with("tmp';"), "{temp}");
    if cfg!(unix) {
        assert_eq!(
            temp,
            &format!(
                "SET temp_directory = '{}/tmp';",
                scratch.display().to_string().replace('\'', "''")
            )
        );
    }

    src.delimiter = Some('\'');
    let got = prelude(&src, &scratch, false).unwrap();
    assert!(got.contains("delim = ''''"), "{got}");

    assert_eq!(quote("al'pha"), Ok("'al''pha'".to_string()));
    assert_eq!(quote("plain"), Ok("'plain'".to_string()));
    for bad in ["nul\0here", "carriage\rreturn", "line\nbreak"] {
        assert_eq!(quote(bad), Err(QUERY_BAD_PATH), "{bad:?}");
    }

    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    let quoted = rig.base.join("o'name");
    std::fs::create_dir_all(&quoted).unwrap();
    let env = rig.env(&[("FAKE_TOOL_MODE", "spill")]);
    let deps = QueryDeps {
        scratch: &quoted,
        ..rig.deps(&env, RUN_WAIT)
    };
    let (spilled, _, _) = result(query_with(&deps, &id, "SELECT 1").map(js));
    let spill = rows(&rig, &spilled)[0][0].clone().unwrap();
    assert!(spill.contains("o'name"), "{spill}");
    assert!(
        std::fs::read_dir(&quoted).unwrap().next().is_none(),
        "the run's folder is removed"
    );
}

fn cell(text: &str) -> Option<String> {
    Some(text.to_string())
}

#[test]
fn results_become_a_table() {
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\npear,1\n");
    let answer = concat!(
        "[{\"name\":\"fig\",\"n\":3,\"price\":2.50,\"gone\":null,\"nest\":{\"a\": [1, 2]},\"ok\":true},\n",
        "{\"name\":\"pear\",\"n\":-1,\"price\":1e3,\"gone\":\"x\",\"nest\":[ ],\"ok\":false},\n",
        "{\"name\":\"plum\",\"n\":0,\"price\":0.125,\"gone\":null,\"nest\":{},\"ok\":null}]"
    );
    let (first, info, cut) =
        result(rig.ask(&id, "SELECT * FROM t", &[("FAKE_TOOL_RESULT", answer)]));
    assert!(!cut);
    assert_ne!(first, id);
    assert_eq!(columns(&info), ["name", "n", "price", "gone", "nest", "ok"]);
    assert_eq!(info["rows"], 3, "{info}");
    assert_eq!(info["note"], "Query result", "{info}");
    let got = rows(&rig, &first);
    assert_eq!(got.len(), 3);
    assert_eq!(got[0][..3], [cell("fig"), cell("3"), cell("2.50")]);
    assert!(empty_cell(&got[0][3]), "null is empty: {:?}", got[0][3]);
    assert_eq!(got[0][4..], [cell("{\"a\":[1,2]}"), cell("true")]);
    assert_eq!(
        got[1],
        [
            cell("pear"),
            cell("-1"),
            cell("1e3"),
            cell("x"),
            cell("[]"),
            cell("false")
        ]
    );
    assert_eq!(got[2][..3], [cell("plum"), cell("0"), cell("0.125")]);
    assert!(
        empty_cell(&got[2][3]) && empty_cell(&got[2][5]),
        "{:?}",
        got[2]
    );
    assert_eq!(got[2][4], cell("{}"));

    let (second, _, _) = result(rig.ask(&id, "SELECT 2", &[("FAKE_TOOL_RESULT", "[{\"b\":2}]")]));
    assert_ne!(second, first);
    assert_eq!(
        rig.tables.status_with(&first).err().as_deref(),
        Some(CLOSED)
    );
    assert_eq!(rows(&rig, &second), [vec![cell("2")]]);
    rig.tables
        .status_with(&id)
        .expect("the file's table stays open");
}

#[test]
fn results_follow_the_tools_shapes() {
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    let ask =
        |answer: &str| result(rig.ask(&id, "SELECT * FROM t", &[("FAKE_TOOL_RESULT", answer)]));

    let (split, info, _) = ask("[{\"a\":1,\"b\":\"x\"},\n{\"a\":2,\"b\":\"y\"}]");
    assert_eq!(columns(&info), ["a", "b"]);
    assert_eq!(
        rows(&rig, &split),
        [vec![cell("1"), cell("x")], vec![cell("2"), cell("y")]]
    );

    let (twice, info, _) = ask("[{\"a\":1,\"a\":2}]");
    assert_eq!(columns(&info), ["a", "a"], "duplicate names are kept");
    assert_eq!(rows(&rig, &twice), [vec![cell("1"), cell("2")]]);

    let (odd, _, _) = ask("[{\"v\":NaN},\n{\"v\":Infinity},\n{\"v\":-Infinity}]");
    assert_eq!(
        rows(&rig, &odd),
        [
            vec![cell("NaN")],
            vec![cell("Infinity")],
            vec![cell("-Infinity")]
        ]
    );

    let (big, _, _) =
        ask("[{\"big\":123456789012345678901234567890,\"dec\":0.10000000000000000001}]");
    assert_eq!(
        rows(&rig, &big),
        [vec![
            cell("123456789012345678901234567890"),
            cell("0.10000000000000000001")
        ]]
    );

    let (last, info, _) = ask("[{\"first\":1}]\n[{\"last\":2}]");
    assert_eq!(
        columns(&info),
        ["last"],
        "the last array after the sentinel's"
    );
    assert_eq!(rows(&rig, &last), [vec![cell("2")]]);

    for empty in ["", "[]"] {
        let (none, info, cut) = ask(empty);
        assert!(!cut);
        assert_eq!(info["rows"], 0, "{empty:?}: {info}");
        assert!(rows(&rig, &none).is_empty());
    }
}

#[test]
fn results_are_cut_at_the_row_limit() {
    assert_eq!(count(QUERY_MAX_ROWS), 10_000);
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    let over = (count(QUERY_MAX_ROWS) + 1).to_string();
    let (cut_id, info, cut) = result(rig.ask(&id, "SELECT * FROM t", &[("FAKE_TOOL_ROWS", &over)]));
    assert!(cut, "{info}");
    assert_eq!(info["rows"].as_u64(), Some(count(QUERY_MAX_ROWS)));
    assert_eq!(rows(&rig, &cut_id)[0], [cell("0")]);
}

#[test]
fn errors_show_their_first_characters() {
    assert_eq!(count(QUERY_ERROR_SHOWN), 2_000);
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    let body: String = (0..4_993)
        .map(|i| char::from(b'a' + (i % 26) as u8))
        .collect();
    let error = format!("Error: {body}");
    assert_eq!(error.chars().count(), 5_000);
    let stderr = format!(
        "Failed to execute query \"SET enable_external_access=false\": Invalid Input Error: fake\n\
         Failed to execute query \"SET lock_configuration=true\": Invalid Input Error: fake\n\
         hint: -agent renders errors as JSON (fake hint)\n\
         {error}\n\
         hint: -agent renders errors as JSON (fake hint)\n"
    );
    let extra = [
        ("FAKE_TOOL_MODE", "error"),
        ("FAKE_TOOL_STDERR", stderr.as_str()),
    ];
    let shown = error_text(rig.ask(&id, "SELECT nope FROM t", &extra));
    assert_eq!(shown.chars().count(), 2_000, "{shown}");
    assert_eq!(shown, error.chars().take(2_000).collect::<String>());

    let short = [
        ("FAKE_TOOL_MODE", "error"),
        ("FAKE_TOOL_ERROR", "Binder Error: fake column"),
    ];
    let shown = error_text(rig.ask(&id, "SELECT nope FROM t", &short));
    assert!(shown.contains("Binder Error: fake column"), "{shown}");
}

fn caps_stop(rig: &Rig, id: &str, mode: &str) {
    let before = rig.runs().len();
    let text = error_text(rig.ask(id, "SELECT * FROM t", &[("FAKE_TOOL_MODE", mode)]));
    assert_eq!(text, QUERY_TOO_MUCH, "{mode}");
    let run = &rig.runs()[before];
    assert!(gone(pid_of(run)), "{mode}: the process is gone");
}

#[test]
fn output_caps_stop_the_run() {
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    caps_stop(&rig, &id, "flood");
    caps_stop(&rig, &id, "flood-err");
    assert!(rig.scratch_is_empty());
}

fn hang_env(rig: &Rig) -> Vec<(String, String)> {
    let mut extra = vec![("FAKE_TOOL_MODE", "hang".to_string())];
    if cfg!(windows) {
        let pids = rig.base.join("children.txt").to_string_lossy().into_owned();
        extra.push(("FAKE_TOOL_CHILD_PIDS", pids));
    }
    let extra: Vec<(&str, &str)> = extra.iter().map(|(k, v)| (*k, v.as_str())).collect();
    rig.env(&extra)
}

fn children(rig: &Rig) -> Vec<u64> {
    let text = std::fs::read_to_string(rig.base.join("children.txt")).unwrap_or_default();
    text.lines().filter_map(|l| l.trim().parse().ok()).collect()
}

#[test]
fn queries_stop_at_the_limit() {
    assert_eq!(QUERY_TIMEOUT, Duration::from_secs(60));
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    let env = hang_env(&rig);
    let start = Instant::now();
    let answer = query_with(&rig.deps(&env, Duration::from_secs(2)), &id, "SELECT 1").map(js);
    let took = start.elapsed();
    assert_eq!(error_text(answer), QUERY_TIMED_OUT);
    assert!(took >= Duration::from_secs(2), "{took:?}");
    assert!(took < Duration::from_secs(20), "{took:?}");
    assert!(gone(pid_of(&rig.runs()[0])), "the process is gone");
    if cfg!(windows) {
        let kids = children(&rig);
        assert!(!kids.is_empty(), "the fake started its child");
        for pid in kids {
            assert!(gone(pid), "the child {pid} is gone with its tree");
        }
    }
    assert!(rig.scratch_is_empty());
}

#[test]
fn stop_ends_the_run() {
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    let env = hang_env(&rig);
    let deps = rig.deps(&env, Duration::from_secs(60));
    let start = Instant::now();
    let answer = std::thread::scope(|s| {
        let run = s.spawn(|| query_with(&deps, &id, "SELECT 1").map(js));
        rig.wait_for_runs(1);
        stop_with(&deps, &id);
        run.join().unwrap()
    });
    let outcome = answer.expect("an outcome");
    assert_eq!(kind(&outcome), "stopped", "{outcome}");
    assert!(start.elapsed() < Duration::from_secs(30));
    assert!(gone(pid_of(&rig.runs()[0])), "the process is gone");
    for pid in children(&rig) {
        assert!(gone(pid), "the child {pid} is gone");
    }
}

#[test]
fn one_query_a_table_two_at_once() {
    assert_eq!(QUERIES_MAX, 2);
    assert_eq!(
        QUERY_BUSY_TABLE,
        "A query is already running for this table"
    );
    assert_eq!(QUERY_BUSY, "Two queries are running; wait for one");
    let rig = Rig::new();
    let (a, _) = rig.table("a.csv", "name,n\nfig,3\n");
    let (b, _) = rig.table("b.csv", "name,n\npear,1\n");
    let (c, _) = rig.table("c.csv", "name,n\nplum,2\n");
    let env = hang_env(&rig);
    let deps = rig.deps(&env, Duration::from_secs(60));
    let quick = rig.env(&[]);
    let quick = rig.deps(&quick, RUN_WAIT);
    let (first, second) = std::thread::scope(|s| {
        let first = s.spawn(|| query_with(&deps, &a, "SELECT 1").map(js));
        rig.wait_for_runs(1);
        assert_eq!(
            refused(query_with(&quick, &a, "SELECT 2").map(js)),
            QUERY_BUSY_TABLE
        );
        let second = s.spawn(|| query_with(&deps, &b, "SELECT 1").map(js));
        rig.wait_for_runs(2);
        assert_eq!(
            refused(query_with(&quick, &c, "SELECT 3").map(js)),
            QUERY_BUSY
        );
        assert_eq!(rig.runs().len(), 2, "the refused queries never started");
        stop_with(&deps, &a);
        stop_with(&deps, &b);
        (first.join().unwrap(), second.join().unwrap())
    });
    assert_eq!(kind(&first.unwrap()), "stopped");
    assert_eq!(kind(&second.unwrap()), "stopped");
    result(query_with(&quick, &c, "SELECT 3").map(js));
}

#[test]
fn the_tool_environment_is_clean() {
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    let dropped = [
        ("PEROUN_X", "fake-peroun-value"),
        ("CLAUDE_CODE_USE_BEDROCK", "1"),
        ("ANTHROPIC_API_KEY", "fake-key-0000"),
        ("FAKE_SERVICE_TOKEN", "fake-token-value-0000"),
        ("FAKE_LOOKS_SECRET", JWT),
    ];
    result(rig.ask(&id, "SELECT 1", &dropped));
    let env = rig.runs()[0]["env"].as_object().unwrap().clone();
    for (name, _) in dropped {
        assert!(!env.contains_key(name), "{name} reached the tool: {env:?}");
    }
    assert_eq!(
        env.get("PATH").and_then(Value::as_str),
        Some(rig.bin.to_string_lossy().as_ref())
    );
}

#[test]
fn scratch_folders_are_removed() {
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");
    result(rig.ask(&id, "SELECT 1", &[]));
    assert!(rig.scratch_is_empty(), "after a result");
    error_text(rig.ask(&id, "SELECT 1", &[("FAKE_TOOL_MODE", "error")]));
    assert!(rig.scratch_is_empty(), "after an error");
    let env = hang_env(&rig);
    let timed = query_with(&rig.deps(&env, Duration::from_secs(2)), &id, "SELECT 1").map(js);
    assert_eq!(error_text(timed), QUERY_TIMED_OUT);
    assert!(rig.scratch_is_empty(), "after a stopped run");
    let (spilled, _, _) = result(rig.ask(&id, "SELECT 1", &[("FAKE_TOOL_MODE", "spill")]));
    let spill = PathBuf::from(rows(&rig, &spilled)[0][0].clone().unwrap());
    let cwd = PathBuf::from(rig.runs().last().unwrap()["cwd"].as_str().unwrap());
    assert!(
        spill.starts_with(&cwd),
        "the spill was under the run's folder: {spill:?}"
    );
    assert!(!spill.exists());
    assert!(rig.scratch_is_empty(), "after a spill");
    assert!(
        rig.home.read_dir().unwrap().next().is_none(),
        "the home is untouched"
    );
}

#[test]
fn query_limits_hold_at_n_and_n_plus_one() {
    assert_eq!(count(QUERY_MAX_BYTES), 64 * 1024);
    assert_eq!(count(QUERY_MAX_STDOUT), 16 * 1024 * 1024);
    assert_eq!(count(QUERY_MAX_STDERR), 64 * 1024);
    let rig = Rig::new();
    let (id, _) = rig.table("data.csv", "name,n\nfig,3\n");

    let head = "SELECT 1; -- ";
    let sql = format!("{head}{}", "x".repeat(size(QUERY_MAX_BYTES) - head.len()));
    assert_eq!(sql.len(), size(QUERY_MAX_BYTES));
    result(rig.ask(&id, &sql, &[]));
    assert_eq!(rig.runs().len(), 1);
    let over = rig.ask(&id, &format!("{sql}x"), &[]);
    if let Ok(outcome) = &over {
        assert!(["refused", "error"].contains(&kind(outcome)), "{outcome}");
    }
    assert_eq!(
        rig.runs().len(),
        1,
        "an SQL text past the limit never starts the tool"
    );

    let n = count(QUERY_MAX_ROWS).to_string();
    let (_, info, cut) = result(rig.ask(&id, "SELECT * FROM t", &[("FAKE_TOOL_ROWS", &n)]));
    assert!(!cut, "{info}");
    assert_eq!(info["rows"].as_u64(), Some(count(QUERY_MAX_ROWS)));

    let out = count(QUERY_MAX_STDOUT).to_string();
    let out_over = (count(QUERY_MAX_STDOUT) + 1).to_string();
    let at = [
        ("FAKE_TOOL_MODE", "stdout-bytes"),
        ("FAKE_TOOL_BYTES", out.as_str()),
    ];
    let (full, _, _) = result(rig.ask(&id, "SELECT * FROM t", &at));
    assert_eq!(rows(&rig, &full), [vec![cell("x")]]);
    let past = [
        ("FAKE_TOOL_MODE", "stdout-bytes"),
        ("FAKE_TOOL_BYTES", out_over.as_str()),
    ];
    assert_eq!(
        error_text(rig.ask(&id, "SELECT * FROM t", &past)),
        QUERY_TOO_MUCH
    );

    let err = count(QUERY_MAX_STDERR).to_string();
    let err_over = (count(QUERY_MAX_STDERR) + 1).to_string();
    let at = [
        ("FAKE_TOOL_MODE", "stderr-bytes"),
        ("FAKE_TOOL_BYTES", err.as_str()),
    ];
    let shown = error_text(rig.ask(&id, "SELECT * FROM t", &at));
    assert!(shown.starts_with("Error: eee"), "{shown}");
    assert_eq!(shown.chars().count(), size(QUERY_ERROR_SHOWN));
    let past = [
        ("FAKE_TOOL_MODE", "stderr-bytes"),
        ("FAKE_TOOL_BYTES", err_over.as_str()),
    ];
    assert_eq!(
        error_text(rig.ask(&id, "SELECT * FROM t", &past)),
        QUERY_TOO_MUCH
    );
    assert!(rig.scratch_is_empty());
}

fn stamp(path: &Path) -> (u64, std::time::SystemTime, Vec<u8>) {
    let meta = std::fs::metadata(path).unwrap();
    (
        meta.len(),
        meta.modified().unwrap(),
        std::fs::read(path).unwrap(),
    )
}

#[test]
#[ignore = "runs the real query tool that PEROUN_QUERY_TOOL names under /tmp"]
fn real_query_tool_lockdown() {
    let Some(program) = std::env::var_os("PEROUN_QUERY_TOOL").map(PathBuf::from) else {
        eprintln!("PEROUN_QUERY_TOOL is not set; nothing run");
        return;
    };
    let program = std::fs::canonicalize(program).expect("the real tool exists");
    let allowed = [Path::new("/tmp").to_path_buf(), std::env::temp_dir()];
    let under_tmp = allowed
        .iter()
        .filter_map(|t| std::fs::canonicalize(t).ok())
        .any(|t| program.starts_with(t));
    assert!(
        under_tmp,
        "PEROUN_QUERY_TOOL must name a program under /tmp: {program:?}"
    );

    let dir = tempfile::tempdir().unwrap();
    let base = real(dir.path());
    let (root, home, scratch) = (
        base.join("it's granted"),
        base.join("home"),
        base.join("scratch"),
    );
    for d in [&root, &home, &scratch] {
        std::fs::create_dir_all(d).unwrap();
    }
    let tool = QueryToolState::default();
    let found = js(tool_with(&tool, &OsString::new(), Some(&program), &home));
    assert_eq!(found["usable"], true, "{found}");

    let csv = real(&root).join("granted.csv");
    std::fs::write(&csv, "name,n\nfig,3\npear,1\n").unwrap();
    let other = base.join("other.csv");
    std::fs::write(&other, "name,n\nother,9\n").unwrap();
    let (written, attached) = (base.join("written.csv"), base.join("attached.db"));
    let tables = TableState::default();
    let src = TableSource {
        root: real(&root),
        ..source(&csv, &root, TableFormat::Csv)
    };
    let id = tables.insert(
        Box::new(peroun_tables::Table::open(&csv).unwrap()),
        Some(src),
    );
    let env = vec![
        ("PATH".to_string(), "/usr/bin:/bin".to_string()),
        ("HOME".to_string(), home.to_string_lossy().into_owned()),
    ];
    let deps = QueryDeps {
        tables: &tables,
        tool: &tool,
        env: &env,
        scratch: &scratch,
        timeout: QUERY_TIMEOUT,
    };
    let ask = |sql: &str| query_with(&deps, &id, sql).map(js);

    let (counted, _, _) = result(ask("SELECT count(*) AS c FROM t"));
    assert_eq!(
        js(tables.rows_with(&counted, 0, 1).unwrap())["rows"][0][0],
        "2"
    );
    let before = stamp(&csv);
    let attempts = [
        format!("COPY t TO {}", q(&csv)),
        format!("COPY t TO {}", q(&written)),
        format!("SELECT * FROM read_csv({})", q(&other)),
        format!("SELECT * FROM read_csv({})", q(&csv)),
        format!("ATTACH {} AS fake_db", q(&attached)),
        "INSTALL httpfs".to_string(),
        "LOAD httpfs".to_string(),
        "SELECT * FROM read_csv('https://example.invalid/fake.csv')".to_string(),
        "SET enable_external_access = true".to_string(),
        "RESET lock_configuration".to_string(),
        "SET threads = 1".to_string(),
    ];
    for sql in &attempts {
        let outcome = ask(sql).expect("an outcome");
        assert_eq!(kind(&outcome), "error", "{sql}: {outcome}");
    }
    assert_eq!(stamp(&csv), before, "the granted file is unchanged");
    assert!(!written.exists() && !attached.exists());
    assert!(std::fs::read_dir(&scratch).unwrap().next().is_none());
}
