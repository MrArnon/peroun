#![cfg(unix)]

use std::fs::{self, File};
use std::os::fd::AsRawFd;

use nix::sys::resource::{Resource, getrlimit};

fn highest_open() -> i32 {
    let dir = if cfg!(target_os = "linux") {
        "/proc/self/fd"
    } else {
        "/dev/fd"
    };
    let mut fds: Vec<i32> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse().ok())
        .collect();
    let listing = File::open("/dev/null").unwrap();
    fds.retain(|&fd| fd != listing.as_raw_fd());
    fds.into_iter().max().unwrap()
}

#[test]
fn the_open_file_limit_leaves_out_the_listing() {
    let mut fillers = Vec::new();
    let highest = loop {
        let highest = highest_open();
        let filler = File::open("/dev/null").unwrap();
        if filler.as_raw_fd() > highest {
            break highest;
        }
        fillers.push(filler);
    };
    assert_eq!(File::open("/dev/null").unwrap().as_raw_fd(), highest + 1);

    peroun_reader::memory::seal().unwrap();

    let open = u64::try_from(highest).unwrap() + 1;
    assert_eq!(getrlimit(Resource::RLIMIT_NOFILE).unwrap(), (open, open));
    assert!(File::open("/dev/null").is_err());
}
