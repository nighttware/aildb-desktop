//! The light that passes over a word: where it is at each moment, and
//! when the widget needs another frame.

use std::time::Duration;

use aildb_desktop::glow::{Pace, glow, light};
use aildb_desktop::theme;
use iced_test::Simulator;
use iced_test::core::{Event, Size, window};

const MS: fn(u64) -> Duration = Duration::from_millis;

/// The places of a word, from its left to its right.
fn places() -> impl Iterator<Item = f32> {
    (0..=20).map(|i| i as f32 / 20.0)
}

#[test]
fn the_light_goes_from_the_left_to_the_right() {
    // it comes from outside and leaves the word whole
    for x in places() {
        assert_eq!(light(x, 0.0), (0.0, 0.0), "{x} at the beginning");
        assert_eq!(light(x, 1.0), (0.0, 0.0), "{x} at the end");
    }
    // the place that has the most of it, at each moment
    let most = |pass: f32| {
        places()
            .max_by(|a, b| light(*a, pass).1.total_cmp(&light(*b, pass).1))
            .unwrap()
    };
    assert_eq!(most(0.25), 0.0);
    assert_eq!(most(0.5), 0.5);
    assert_eq!(most(0.75), 1.0);
    // the accent is around it and wider
    let (accent, bright) = light(0.75, 0.5);
    assert!(accent > 0.0 && bright == 0.0);
    assert_eq!(light(0.5, 0.5), (1.0, 1.0));
}

#[test]
fn a_frame_is_asked_for_only_while_the_light_is_there() {
    // a job: the light passes again and again
    for at in [0, 900, 1799, 1800, 60_000] {
        let (pass, next) = Pace::Busy.at(MS(at));
        assert!(pass.is_some(), "{at}");
        assert!(next.unwrap() < MS(40), "{at}");
    }
    assert_eq!(Pace::Busy.at(MS(900)).0, Some(0.5));
    // once in a while: one frame, when the next pass begins
    assert_eq!(Pace::Idle.at(MS(0)), (None, Some(MS(12_200))));
    assert_eq!(Pace::Idle.at(MS(12_000)), (None, Some(MS(200))));
    assert_eq!(Pace::Idle.at(MS(13_100)).0, Some(0.5));
    assert_eq!(Pace::Idle.at(MS(14_000)), (None, Some(MS(12_200))));
    // and never where no movement was asked for
    for at in [0, 900, 13_100] {
        assert_eq!(Pace::Still.at(MS(at)), (None, None));
    }
}

/// The next frame that a word asks for, after what comes to its window,
/// each at its time since the first frame.
fn asked(pace: Pace, events: &[(u64, Event)]) -> window::RedrawRequest {
    use iced_test::core::{clipboard, mouse, renderer::Headless as _};
    use iced_test::runtime::{UserInterface, user_interface};
    let mut renderer = iced_test::futures::futures::executor::block_on(iced::Renderer::new(
        theme::SANS,
        16.0.into(),
        None,
    ))
    .unwrap();
    let mut ui: UserInterface<'_, (), _, _> = UserInterface::build(
        glow("Light mode", 14.0, pace),
        Size::new(160.0, 40.0),
        user_interface::Cache::default(),
        &mut renderer,
    );
    let first = std::time::Instant::now();
    let mut last = window::RedrawRequest::Wait;
    for (at, event) in [(0, frame())].iter().chain(events) {
        // the frame is of its time
        let event = match event {
            Event::Window(window::Event::RedrawRequested(_)) => {
                Event::Window(window::Event::RedrawRequested(first + MS(*at)))
            }
            other => other.clone(),
        };
        let (state, _) = ui.update(
            &[event],
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
        if let user_interface::State::Updated { redraw_request, .. } = state {
            last = redraw_request;
        }
    }
    last
}

fn frame() -> Event {
    Event::Window(window::Event::RedrawRequested(std::time::Instant::now()))
}

/// What says nothing does not move in a window that nobody uses, and a
/// job is said in any.
fn a_window_that_is_left_is_still_but_for_a_job() {
    use iced_test::core::mouse;
    use window::RedrawRequest::{At, NextFrame, Wait};
    let away = || Event::Window(window::Event::Unfocused);
    let back = || Event::Window(window::Event::Focused);
    let moved = || {
        Event::Mouse(mouse::Event::CursorMoved {
            position: iced::Point::ORIGIN,
        })
    };
    let idle = |events: &[(u64, Event)]| asked(Pace::Idle, events);
    assert!(matches!(idle(&[(13_000, frame())]), At(_)));
    // another window has the keys
    assert_eq!(idle(&[(1, away()), (13_000, frame())]), Wait);
    assert_eq!(idle(&[(1, away()), (2, back())]), NextFrame);
    assert!(matches!(
        idle(&[(1, away()), (2, back()), (13_000, frame())]),
        At(_)
    ));
    // the mouse and the keys are left for more than a minute
    assert_eq!(idle(&[(61_000, frame())]), Wait);
    assert!(matches!(
        idle(&[(50_000, moved()), (50_001, frame()), (61_000, frame())]),
        At(_)
    ));
    // and used again
    assert_eq!(idle(&[(61_000, frame()), (90_000, moved())]), NextFrame);
    assert!(matches!(
        idle(&[(61_000, frame()), (90_000, moved()), (90_001, frame())]),
        At(_)
    ));
    let left = [(1, away()), (90_000, frame())];
    assert!(matches!(asked(Pace::Busy, &left), At(_)));
    assert_eq!(asked(Pace::Still, &[(13_000, frame())]), Wait);
}

/// A word in the middle of a pass is another picture than the word at
/// rest, and one that is still is the same at any time. The two that
/// make a renderer are one test, so that no process has two at a time.
#[test]
fn the_light_is_drawn() {
    a_window_that_is_left_is_still_but_for_a_job();
    for light in [false, true] {
        let name = |what: &str| format!("glow-{what}-{}", if light { "light" } else { "dark" });
        let drawn = |pace: Pace, wait: u64, name: &str| {
            let mut ui: Simulator<'_, ()> = Simulator::with_size(
                theme::settings(),
                Size::new(160.0, 40.0),
                glow("Searching...", 24.0, pace),
            );
            // the word was there for `wait` when it is drawn
            let first = std::time::Instant::now() - MS(wait);
            let _ = ui.simulate([iced_test::core::Event::Window(
                window::Event::RedrawRequested(first),
            )]);
            let picture = ui.snapshot(&theme::iced_theme(light)).unwrap();
            if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
                let path = std::path::Path::new(&dir).join(name);
                let _ = std::fs::remove_file(path.with_extension("png"));
                picture.matches_image(path).unwrap();
            }
            picture
        };
        let dir = tempfile::tempdir().unwrap();
        let rest = dir.path().join("rest");
        let still = drawn(Pace::Still, 0, &name("rest"));
        assert!(still.matches_hash(&rest).unwrap());
        assert!(
            drawn(Pace::Still, 900, &name("still"))
                .matches_hash(&rest)
                .unwrap()
        );
        assert!(
            !drawn(Pace::Busy, 900, &name("half"))
                .matches_hash(&rest)
                .unwrap()
        );
    }
}
