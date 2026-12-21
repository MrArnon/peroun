//! Test helper: a tiny line-echo program to run inside a pseudo-terminal.
use std::io::{self, BufRead, Write};

fn main() {
    let mut out = io::stdout();
    let _ = writeln!(out, "ready");
    let _ = out.flush();
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim_end_matches('\r');
        if line == "exit" {
            break;
        }
        if line == "size" {
            match terminal_size::terminal_size() {
                Some((w, h)) => {
                    let _ = writeln!(out, "size {}x{}", w.0, h.0);
                }
                None => {
                    let _ = writeln!(out, "size unknown");
                }
            }
        } else {
            let _ = writeln!(out, "{}", line.to_uppercase());
        }
        let _ = out.flush();
    }
}
