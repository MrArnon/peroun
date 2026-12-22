//! Prints the secret for a profile id; used as the agent's `apiKeyHelper`.

use std::io::Write;
use std::process::ExitCode;

use peroun_secrets::{KeyringStore, SecretStore};

fn lookup(id: &str) -> Result<Option<String>, String> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("PEROUN_KEY_TEST_STORE") {
        return peroun_secrets::file_secret(std::path::Path::new(&path), id);
    }
    KeyringStore.get(id)
}

fn main() -> ExitCode {
    let Some(id) = std::env::args().nth(1) else {
        eprintln!("usage: peroun-key <profile id>");
        return ExitCode::FAILURE;
    };
    match lookup(&id) {
        Ok(Some(secret)) => {
            let mut out = std::io::stdout();
            if out.write_all(secret.as_bytes()).is_err() || out.flush().is_err() {
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Ok(None) => {
            eprintln!("no key saved for profile {id}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("could not read the key: {e}");
            ExitCode::FAILURE
        }
    }
}
