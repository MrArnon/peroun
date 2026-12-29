#![cfg(unix)]

use process_wrap::std::{CommandWrap, ProcessSession};
use std::process::Command;

#[test]
fn network_steps_can_run_in_a_new_session() {
    let mut wrap = CommandWrap::from(Command::new("true"));
    wrap.wrap(ProcessSession);
    let mut child = wrap.spawn().expect("spawn in a new session");
    assert!(child.wait().expect("wait").success());
}
