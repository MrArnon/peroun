//! The request loop: one answer a request, until standard input closes.

use std::io::{self, BufRead, Write};

use peroun_reader_protocol::limits::{Limits, READER_LIMITS_ENV};
use peroun_reader_protocol::{Answer, LineError, read_request, write_answer};

use crate::NOT_AVAILABLE;
use crate::alloc::Bounded;

/// The program's entry: `--serve` alone, else status 2.
pub fn main(alloc: &'static Bounded) -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args != ["--serve"] {
        return 2;
    }
    let limits = Limits::from_env(std::env::var(READER_LIMITS_ENV).ok().as_deref());
    if crate::memory::apply(alloc, &limits).is_err() {
        return 1;
    }
    serve(io::stdin().lock(), io::stdout().lock(), &limits)
}

pub fn serve(mut input: impl BufRead, mut output: impl Write, limits: &Limits) -> i32 {
    loop {
        match read_request(&mut input, limits.line) {
            Ok(None) => return 0,
            Ok(Some(request)) => {
                let answer = Answer::Err {
                    id: request.id,
                    err: NOT_AVAILABLE.to_string(),
                };
                if write_answer(&mut output, &answer).is_err() {
                    return 1;
                }
            }
            Err(LineError::TooLong | LineError::NotJson) => {}
            Err(LineError::Io) => return 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static ALLOC: Bounded = Bounded::new();

    #[test]
    fn the_program_wants_its_one_argument() {
        assert_eq!(main(&ALLOC), 2);
    }

    #[test]
    fn unreadable_lines_are_passed_over() {
        let input = b"not json\n{\"id\":2,\"op\":\"info\"}\n";
        let mut output = Vec::new();
        assert_eq!(serve(&input[..], &mut output, &Limits::default()), 0);
        assert!(String::from_utf8(output).unwrap().contains("\"id\":2"));
    }

    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("fake closed"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_closed_output_ends_the_loop() {
        let input = b"{\"id\":2,\"op\":\"info\"}\n";
        assert_eq!(serve(&input[..], Closed, &Limits::default()), 1);
    }
}
