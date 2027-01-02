#![allow(unsafe_code)]

//! The system's keep-awake call, kept by a thread of its own for as long as the hold lives.

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use windows_sys::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, EXECUTION_STATE,
    SetThreadExecutionState,
};

const THREAD: &str = "peroun-keep-awake";

static ALIVE: AtomicUsize = AtomicUsize::new(0);

fn set(flags: EXECUTION_STATE) -> io::Result<()> {
    // SAFETY: the call takes its flags by value and changes only the calling thread's state.
    if unsafe { SetThreadExecutionState(flags) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

struct Alive;

impl Alive {
    fn new() -> Alive {
        ALIVE.fetch_add(1, Ordering::SeqCst);
        Alive
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        ALIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

// Clears the state however the thread ends.
struct Clear;

impl Drop for Clear {
    fn drop(&mut self) {
        let _ = set(ES_CONTINUOUS);
    }
}

/// One keep-awake hold; the system may sleep again once it is released or dropped.
pub struct KeepAwake {
    release: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl KeepAwake {
    /// Keeps the system awake, and the display too when `display` is true; a refusal is the error.
    pub fn hold(display: bool) -> io::Result<KeepAwake> {
        let mut flags = ES_CONTINUOUS | ES_SYSTEM_REQUIRED;
        if display {
            flags |= ES_DISPLAY_REQUIRED;
        }
        let (started, answer) = mpsc::channel();
        let (release, parked) = mpsc::channel::<()>();
        let thread = thread::Builder::new()
            .name(THREAD.to_string())
            .spawn(move || {
                let _alive = Alive::new();
                if let Err(err) = set(flags) {
                    let _ = started.send(Err(err));
                    return;
                }
                let _clear = Clear;
                let _ = started.send(Ok(()));
                let _ = parked.recv();
            })?;
        let result = answer
            .recv()
            .unwrap_or_else(|_| Err(io::Error::other("the keep-awake thread ended")));
        if let Err(err) = result {
            let _ = thread.join();
            return Err(err);
        }
        Ok(KeepAwake {
            release: Some(release),
            thread: Some(thread),
        })
    }

    pub fn release(mut self) {
        self.end();
    }

    fn end(&mut self) {
        drop(self.release.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        self.end();
    }
}

/// Whether a `peroun-keep-awake` thread is running.
pub fn thread_alive() -> bool {
    ALIVE.load(Ordering::SeqCst) > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_and_drop_end_the_thread() {
        let held = KeepAwake::hold(false).expect("hold");
        assert!(thread_alive());
        held.release();
        assert!(!thread_alive());
        let held = KeepAwake::hold(true).expect("hold with the display");
        assert!(thread_alive());
        drop(held);
        assert!(!thread_alive());
    }
}
