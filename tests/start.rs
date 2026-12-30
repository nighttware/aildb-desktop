//! With what a window is drawn, and when one that failed is started
//! again (`src/start.rs`).

use std::ffi::OsStr;
use std::time::Duration;

use aildb_desktop::start::{Drawing, OPENING, again, drawing};

#[test]
fn without_a_card_the_processor_draws() {
    assert_eq!(drawing(None, || true), Drawing::Card);
    assert_eq!(drawing(None, || false), Drawing::Processor);
    assert_eq!(drawing(Some(OsStr::new("")), || false), Drawing::Processor);
}

#[test]
fn what_the_variable_names_is_taken_and_no_card_is_asked_for() {
    for name in ["wgpu", "tiny-skia"] {
        let drawing = drawing(Some(OsStr::new(name)), || panic!("the card was asked for"));
        assert_eq!(drawing, Drawing::Named);
    }
}

#[test]
fn only_a_window_of_the_card_that_fails_as_it_opens_is_started_again() {
    assert!(again(Drawing::Card, Duration::ZERO));
    assert!(!again(Drawing::Card, OPENING));
    // the driver that is asked may take its time before it fails
    assert!(again(Drawing::Asked, OPENING));
    assert!(!again(Drawing::Processor, Duration::ZERO));
    assert!(!again(Drawing::Named, Duration::ZERO));
}
