//! The reader's memory bounds and the seal after the first open.

use std::io;

use peroun_reader_protocol::limits::Limits;

use crate::alloc::Bounded;

pub fn apply(_alloc: &'static Bounded, _limits: &Limits) -> io::Result<()> {
    Ok(())
}

/// After the first open; only Unix does work.
pub fn seal() -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    static ALLOC: Bounded = Bounded::new();

    #[test]
    fn the_stubs_change_nothing() {
        assert!(apply(&ALLOC, &Limits::default()).is_ok());
        assert!(seal().is_ok());
    }
}
