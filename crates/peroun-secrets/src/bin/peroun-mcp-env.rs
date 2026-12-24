//! Hands an MCP server its saved secrets: `run` starts a local server program with its
//! environment, `headers` prints the headers for the agent's `headersHelper`.

use std::ffi::OsString;
use std::io::Write;
use std::process::{Command, ExitCode};

use peroun_secrets::{KeyringStore, McpSecrets, SecretStore, is_mcp_entry_id, load_mcp};

const USAGE: &str = "usage: peroun-mcp-env run <entry> -- <program> [args…] | headers <entry>";

enum Request {
    Run {
        entry: OsString,
        program: OsString,
        args: Vec<OsString>,
    },
    Headers {
        entry: OsString,
    },
}

fn parse(mut args: Vec<OsString>) -> Option<Request> {
    match args.first()?.to_str()? {
        "headers" if args.len() == 2 => Some(Request::Headers { entry: args.pop()? }),
        "run" if args.len() >= 4 && args[2] == "--" => {
            let mut rest = args.split_off(3).into_iter();
            Some(Request::Run {
                entry: args.swap_remove(1),
                program: rest.next()?,
                args: rest.collect(),
            })
        }
        _ => None,
    }
}

/// Reads the keychain; debug builds can point it at a test file instead.
struct Source;

impl SecretStore for Source {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        #[cfg(debug_assertions)]
        if let Some(path) = std::env::var_os("PEROUN_KEY_TEST_STORE") {
            return peroun_secrets::file_secret(std::path::Path::new(&path), id);
        }
        KeyringStore.get(id)
    }

    fn set(&self, _: &str, _: &str) -> Result<(), String> {
        Err("read only".to_string())
    }

    fn delete(&self, _: &str) -> Result<(), String> {
        Err("read only".to_string())
    }
}

fn fail(message: &str, code: u8) -> ExitCode {
    eprintln!("{message}");
    ExitCode::from(code)
}

fn load(entry: &OsString) -> Result<McpSecrets, ExitCode> {
    let Some(id) = entry.to_str().filter(|id| is_mcp_entry_id(id)) else {
        return Err(fail("invalid entry id", 2));
    };
    match load_mcp(&Source, id) {
        Ok(Some(secrets)) if secrets.env.keys().all(|k| usable_name(k)) => Ok(secrets),
        Ok(Some(_)) => Err(fail("could not read the keychain", 1)),
        Ok(None) => Err(fail("no secrets saved for this server", 1)),
        Err(_) => Err(fail("could not read the keychain", 1)),
    }
}

fn usable_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['=', '\0'])
}

fn main() -> ExitCode {
    let Some(request) = parse(std::env::args_os().skip(1).collect()) else {
        return fail(USAGE, 2);
    };
    match request {
        Request::Headers { entry } => match load(&entry) {
            Ok(secrets) => print_headers(&secrets),
            Err(code) => code,
        },
        Request::Run {
            entry,
            program,
            args,
        } => match load(&entry) {
            Ok(secrets) => {
                let mut command = Command::new(program);
                command.args(args).envs(secrets.env);
                start(command)
            }
            Err(code) => code,
        },
    }
}

fn print_headers(secrets: &McpSecrets) -> ExitCode {
    let Ok(mut text) = serde_json::to_string(&secrets.headers) else {
        return ExitCode::FAILURE;
    };
    text.push('\n');
    let mut out = std::io::stdout();
    if out.write_all(text.as_bytes()).is_err() || out.flush().is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

const NOT_STARTED: &str = "could not start the server program";

#[cfg(unix)]
fn start(mut command: Command) -> ExitCode {
    use std::os::unix::process::CommandExt;
    let _ = command.exec();
    fail(NOT_STARTED, 127)
}

#[cfg(not(unix))]
fn start(mut command: Command) -> ExitCode {
    let status = match command.spawn() {
        Ok(mut child) => child.wait(),
        Err(_) => return fail(NOT_STARTED, 127),
    };
    let code = status.ok().and_then(|s| s.code()).unwrap_or(1);
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn parse_shapes() {
        let Some(Request::Run {
            entry,
            program,
            args: rest,
        }) = parse(args(&["run", "e", "--", "p", "a", "--", "b"]))
        else {
            panic!("run");
        };
        assert_eq!(entry, "e");
        assert_eq!(program, "p");
        assert_eq!(rest, args(&["a", "--", "b"]));
        assert!(matches!(
            parse(args(&["headers", "e"])),
            Some(Request::Headers { entry }) if entry == "e"
        ));
        for bad in [
            &[][..],
            &["headers", "e", "x"],
            &["run", "e", "-", "p"],
            &["Run", "e", "--", "p"],
        ] {
            assert!(parse(args(bad)).is_none(), "{bad:?}");
        }
    }
}
