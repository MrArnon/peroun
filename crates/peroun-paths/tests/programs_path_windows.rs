// Windows starts programs with the environment it was given; nothing is read or changed.
#![cfg(windows)]

use std::time::Duration;

use peroun_paths::Env;
use peroun_paths::shell::{programs_path_now, start_programs_path, use_programs_path};

#[test]
fn windows_programs_keep_the_inherited_path() {
    start_programs_path(Env::current(), Duration::from_secs(5));
    assert_eq!(programs_path_now(Duration::from_secs(5)), None);
    let mut command = std::process::Command::new("cmd.exe");
    use_programs_path(&mut command, Duration::from_secs(5));
    assert_eq!(command.get_envs().count(), 0);
}
