#![allow(dead_code)]

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use peroun_git::step::StepOutput;
use peroun_git::{GitError, git_program};

pub const SEP: char = '\u{1f}';
pub const END: char = '\u{1e}';

// A temporary home and git configuration; on Unix `git` is a wrapper that keeps git inside them
// and records every argument list the code under test passes.
pub struct Sandbox {
    _tmp: tempfile::TempDir,
    pub root: PathBuf,
    pub real_git: PathBuf,
    pub git: PathBuf,
    pub log: PathBuf,
    home: PathBuf,
    xdg: PathBuf,
    global: PathBuf,
}

pub struct Call {
    pub stdin_tty: bool,
    pub dev_tty: bool,
    pub askpass_require: String,
    pub terminal_prompt: String,
    pub args: Vec<String>,
}

impl Call {
    pub fn sub(&self) -> Option<&str> {
        let mut it = self.args.iter();
        while let Some(a) = it.next() {
            if a == "-c" || a == "-C" {
                it.next();
            } else if !a.starts_with('-') {
                return Some(a.as_str());
            }
        }
        None
    }
}

pub fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

pub fn fixture() -> serde_json::Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/release-1-1/git-failures.json");
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

pub fn fixture_lines(case: &str) -> Vec<String> {
    fixture_list(case, "lines")
}

pub fn fixture_list(case: &str, key: &str) -> Vec<String> {
    fixture()["cases"][case][key]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap().to_string())
        .collect()
}

pub fn hook(dir: &Path, name: &str, body: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    runnable(&path);
    path
}

pub fn runnable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(not(unix))]
    let _ = path;
}

impl Sandbox {
    pub fn new() -> Sandbox {
        Sandbox::with_env(&[])
    }

    // `extra` reaches git only through the Unix wrapper.
    pub fn with_env(extra: &[(&str, &str)]) -> Sandbox {
        let path: Vec<PathBuf> =
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
        let real_git = git_program(&path).expect("git not found");
        let tmp = tempfile::tempdir().unwrap();
        let root = plain(fs::canonicalize(tmp.path()).unwrap());
        let home = root.join("home");
        let xdg = root.join("xdg");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&xdg).unwrap();
        let global = root.join("gitconfig");
        fs::write(
            &global,
            "[user]\n\tname = Fake Person\n\temail = fake@example.invalid\n\
             [commit]\n\tgpgsign = false\n[core]\n\tautocrlf = false\n\
             [init]\n\tdefaultBranch = main\n[advice]\n\tdetachedHead = false\n",
        )
        .unwrap();
        let log = root.join("calls.log");
        let git = wrapper(&root, &real_git, &home, &xdg, &global, &log, extra);
        Sandbox {
            _tmp: tmp,
            root,
            real_git,
            git,
            log,
            home,
            xdg,
            global,
        }
    }

    pub fn run(&self, dir: &Path, args: &[&str]) -> Output {
        self.command(dir, args).output().expect("git runs")
    }

    pub fn run_input(&self, dir: &Path, args: &[&str], input: &str) -> Output {
        let mut child = self
            .command(dir, args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("git runs");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    pub fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut cmd = Command::new(&self.real_git);
        cmd.args(args)
            .current_dir(dir)
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.xdg)
            .env("GIT_CONFIG_GLOBAL", &self.global)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env_remove("GIT_ASKPASS")
            .env_remove("SSH_ASKPASS")
            .env_remove("GIT_SSH")
            .env_remove("GIT_SSH_COMMAND");
        cmd
    }

    pub fn ok(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.run(dir, args);
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn local_config(&self, repo: &Path) {
        for (k, v) in [
            ("user.name", "Fake Person"),
            ("user.email", "fake@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.autocrlf", "false"),
        ] {
            self.ok(repo, &["config", k, v]);
        }
    }

    pub fn repo(&self, name: &str) -> PathBuf {
        let repo = self.root.join(name);
        fs::create_dir_all(&repo).unwrap();
        self.ok(&repo, &["init", "-q", "-b", "main"]);
        self.local_config(&repo);
        repo
    }

    pub fn commit_file(&self, repo: &Path, file: &str, text: &str, message: &str) -> String {
        let path = repo.join(file);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&path, text).unwrap();
        self.ok(repo, &["add", "-A"]);
        self.ok(repo, &["commit", "-q", "--no-verify", "-m", message]);
        self.ok(repo, &["rev-parse", "HEAD"])
    }

    pub fn head(&self, repo: &Path) -> String {
        self.ok(repo, &["rev-parse", "HEAD"])
    }

    pub fn bare(&self, name: &str) -> PathBuf {
        let bare = self.root.join(name);
        fs::create_dir_all(&bare).unwrap();
        self.ok(&bare, &["init", "-q", "--bare", "-b", "main"]);
        bare
    }

    pub fn clone_of(&self, bare: &Path, name: &str) -> PathBuf {
        let url = bare.to_string_lossy().into_owned();
        self.ok(&self.root, &["clone", "-q", &url, name]);
        let repo = self.root.join(name);
        self.local_config(&repo);
        repo
    }

    // A bare remote with one commit on `main` and a clone of it tracking `origin/main`.
    pub fn tracked(&self) -> (PathBuf, PathBuf) {
        let bare = self.bare("remote.git");
        let seed = self.clone_of(&bare, "seed");
        self.commit_file(&seed, "o.txt", "one\n", "first");
        self.ok(&seed, &["push", "-q", "origin", "HEAD:refs/heads/main"]);
        let work = self.clone_of(&bare, "work");
        (bare, work)
    }

    // Another clone adds commits to the remote's branch.
    pub fn advance_remote(&self, bare: &Path, branch: &str, count: usize) -> String {
        let name = format!("other-{}", self.root.read_dir().unwrap().count());
        let other = self.clone_of(bare, &name);
        let target = format!("origin/{branch}");
        self.ok(&other, &["checkout", "-q", "-B", branch, &target]);
        for i in 0..count {
            self.commit_file(
                &other,
                &format!("{name}-{i}.txt"),
                "r\n",
                &format!("remote {i}"),
            );
        }
        let refspec = format!("HEAD:refs/heads/{branch}");
        self.ok(&other, &["push", "-q", "origin", &refspec]);
        self.head(&other)
    }

    pub fn remote_ref(&self, bare: &Path, branch: &str) -> Option<String> {
        let out = self.run(
            bare,
            &[
                "rev-parse",
                "--verify",
                "-q",
                &format!("refs/heads/{branch}"),
            ],
        );
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    pub fn calls(&self) -> Vec<Call> {
        let text = fs::read_to_string(&self.log).unwrap_or_default();
        text.split(END)
            .filter(|c| !c.trim().is_empty())
            .map(|c| {
                let fields: Vec<&str> = c.trim_start_matches('\n').split(SEP).collect();
                let sep = fields.iter().position(|f| *f == "--").unwrap();
                let probe = |key: &str| {
                    fields[..sep]
                        .iter()
                        .find_map(|f| f.strip_prefix(key))
                        .unwrap_or("")
                        .to_string()
                };
                Call {
                    stdin_tty: probe("tty0=") == "yes",
                    dev_tty: probe("devtty=") == "yes",
                    askpass_require: probe("askpass="),
                    terminal_prompt: probe("prompt="),
                    args: fields[sep + 1..fields.len() - 1]
                        .iter()
                        .map(|f| f.to_string())
                        .collect(),
                }
            })
            .collect()
    }

    pub fn clear_calls(&self) {
        let _ = fs::remove_file(&self.log);
    }
}

fn quoted(path: &Path) -> String {
    sh(&path.to_string_lossy())
}

pub fn sh(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(unix)]
fn wrapper(
    root: &Path,
    real: &Path,
    home: &Path,
    xdg: &Path,
    global: &Path,
    log: &Path,
    extra: &[(&str, &str)],
) -> PathBuf {
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let mut script = format!(
        "#!/bin/sh\nHOME={}\nXDG_CONFIG_HOME={}\nGIT_CONFIG_GLOBAL={}\nGIT_CONFIG_NOSYSTEM=1\n\
         export HOME XDG_CONFIG_HOME GIT_CONFIG_GLOBAL GIT_CONFIG_NOSYSTEM\n\
         unset GIT_ASKPASS SSH_ASKPASS GIT_SSH GIT_SSH_COMMAND\n",
        quoted(home),
        quoted(xdg),
        quoted(global)
    );
    for (k, v) in extra {
        script.push_str(&format!("{k}={}\nexport {k}\n", quoted(Path::new(v))));
    }
    script.push_str(&format!(
        "if [ -t 0 ]; then t0=yes; else t0=no; fi\n\
         if (: </dev/tty) 2>/dev/null; then dt=yes; else dt=no; fi\n\
         {{\n\
         printf 'tty0=%s\\037devtty=%s\\037askpass=%s\\037prompt=%s\\037--\\037' \
         \"$t0\" \"$dt\" \"${{SSH_ASKPASS_REQUIRE-}}\" \"${{GIT_TERMINAL_PROMPT-}}\"\n\
         for a in \"$@\"; do printf '%s\\037' \"$a\"; done\n\
         printf '\\036'\n\
         }} >> {}\n\
         exec {} \"$@\"\n",
        quoted(log),
        quoted(real)
    ));
    let git = bin.join("git");
    fs::write(&git, script).unwrap();
    runnable(&git);
    git
}

#[cfg(not(unix))]
fn wrapper(
    _root: &Path,
    real: &Path,
    _home: &Path,
    _xdg: &Path,
    _global: &Path,
    _log: &Path,
    _extra: &[(&str, &str)],
) -> PathBuf {
    real.to_path_buf()
}

// An HTTP server on 127.0.0.1 that answers every request with 401 and a Basic challenge.
pub fn refusing_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
            let mut seen = Vec::new();
            let mut buf = [0u8; 1024];
            while !seen.windows(4).any(|w| w == b"\r\n\r\n") && seen.len() < 65_536 {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => seen.extend_from_slice(&buf[..n]),
                }
            }
            let _ = stream.write_all(
                b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"fake\"\r\n\
                  Content-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });
    format!("http://127.0.0.1:{port}/sample.git")
}

pub fn done(result: Result<StepOutput, GitError>) -> StepOutput {
    let out = result.expect("the step runs");
    assert!(out.success, "the step failed: {}", out.output);
    assert!(!out.timed_out && !out.cancelled);
    out
}

// A refused or failed step: the crate's error or git's own failure.
pub fn not_done(result: Result<StepOutput, GitError>) -> String {
    match result {
        Ok(out) => {
            assert!(!out.success, "the step succeeded: {}", out.output);
            out.output
        }
        Err(e) => format!("{e:?}"),
    }
}
