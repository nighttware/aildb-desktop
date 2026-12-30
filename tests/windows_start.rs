//! A program that the driver of a card ends whole is started again,
//! once, with the processor (`src/start.rs`). Each test runs this
//! executable again for `child`, which fails as such a driver does. It
//! writes a line for each time it is started, one when its window is
//! asked for and one when that has returned.
#![cfg(all(windows, target_arch = "x86_64"))]

use std::fs::OpenOptions;
use std::io::Write;
use std::process::Command;
use std::time::{Duration, Instant};

use aildb_desktop::start::BACKEND;
use aildb_desktop::start::system::open_with;

const LOG: &str = "AILDB_TEST_STARTS";
const WHERE: &str = "AILDB_TEST_FAULT";

/// What the renderer of Windows 10 did in a machine without a card:
/// an instruction that a program may not run, the status 0xC0000096.
fn fault() -> ! {
    // SAFETY: none: the program ends here, which is what is tested.
    unsafe { std::arch::asm!("hlt") };
    unreachable!("the instruction was run")
}

#[test]
#[ignore = "run by the tests of this file"]
fn child() {
    let Some(log) = std::env::var_os(LOG) else {
        return;
    };
    let at = std::env::var(WHERE).unwrap();
    let named = std::env::var(BACKEND).unwrap_or_else(|_| "none".to_string());
    let write = |line: &str| {
        let mut log = OpenOptions::new().append(true).open(&log).unwrap();
        writeln!(log, "{line}").unwrap();
    };
    write(&named);
    let first = named == "none";
    if !first && at == "second" {
        std::process::exit(0);
    }
    let card = || {
        assert!(first, "the card was asked for by the second start");
        if at != "window" {
            fault();
        }
        true
    };
    let window = || {
        if first && at == "window" {
            fault();
        }
        write("window");
        Ok(())
    };
    open_with("test", card, window).unwrap();
    write("opened");
}

/// What `child` wrote: the backend that each start was given, and how
/// far it came.
fn starts(at: &str) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("starts");
    std::fs::write(&log, "").unwrap();
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child", "--ignored"])
        .env(LOG, &log)
        .env(WHERE, at)
        .env_remove(BACKEND)
        .status()
        .unwrap();
    let read = || -> Vec<String> {
        let text = std::fs::read_to_string(&log).unwrap();
        text.lines().map(str::to_string).collect()
    };
    let began = Instant::now();
    while !read().iter().any(|line| line == "opened") && began.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(50));
    }
    // one more would come by now
    std::thread::sleep(Duration::from_secs(2));
    read()
}

#[test]
fn a_fault_while_the_card_is_asked_for_is_answered_by_one_start() {
    assert_eq!(starts("probe"), ["none", "tiny-skia", "window", "opened"]);
}

#[test]
fn a_fault_while_the_window_opens_is_answered_by_one_start() {
    assert_eq!(starts("window"), ["none", "tiny-skia", "window", "opened"]);
}

/// A second start that ends before its window is told from one that
/// opens it, or the two tests above would show nothing of it.
#[test]
fn a_second_start_that_opens_no_window_is_seen() {
    assert_eq!(starts("second"), ["none", "tiny-skia"]);
}
