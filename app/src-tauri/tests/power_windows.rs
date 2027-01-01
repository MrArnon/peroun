// The real Windows hold; it runs on the hosted Windows runner only.
#![cfg(windows)]

use std::time::{Duration, Instant};

use peroun_lib::power::{keep_awake_thread_alive, system_backend};

fn within(limit: Duration, done: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    done()
}

#[test]
fn the_real_hold_holds_and_releases_twice() {
    let backend = system_backend();
    for display in [false, true] {
        backend
            .hold(display)
            .unwrap_or_else(|e| panic!("hold({display}) failed: {e}"));
        assert!(
            within(Duration::from_secs(5), keep_awake_thread_alive),
            "no keep-awake thread while held"
        );
        backend.release();
        assert!(
            within(Duration::from_secs(5), || !keep_awake_thread_alive()),
            "the keep-awake thread outlived the release"
        );
    }
}
