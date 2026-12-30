//! A failure is said whole in the view it is of: what a person typed
//! or a long path comes before the cause, which has to be read. It is a
//! file of its own for the reason that `tests/window_score.rs` gives.

use std::path::Path;

use aildb_desktop::settings::Tab;
use aildb_desktop::work;
use aildb_desktop::{App, Message, Status, theme};
use iced_test::Simulator;
use iced_test::core::Size;

const WINDOW: Size = Size::new(1200.0, 780.0);

fn sim(app: &App) -> Simulator<'_, Message> {
    Simulator::with_size(theme::settings(), WINDOW, app.view())
}

/// A build that failed for its dimension, as the view of it is then.
fn failed(dimension: &str) -> (App, String) {
    let mut app = App::new(None);
    for m in [
        Message::Tab(Tab::Build),
        Message::BuildRecords("/records.jsonl".into()),
        Message::BuildOut("/index.aildb".into()),
        Message::BuildDimension(dimension.into()),
        Message::RunBuild,
    ] {
        drop(app.update(m));
    }
    let ended = work::build(&app.building).map(|said| ("/index.aildb".into(), said));
    drop(app.update(Message::Built(ended)));
    let Status::Failed(why) = app.shown_status() else {
        panic!("{:?}", app.shown_status());
    };
    let why = why.clone();
    assert!(why.contains("is no dimension"), "{why}");
    (app, why)
}

#[test]
fn the_cause_of_a_failure_is_read_whole() {
    let (mut app, why) = failed(&"1234567890".repeat(40));
    let mut ui = sim(&app);
    let said = ui.find(why.as_str()).unwrap();
    // in the view with its last line, on more than one
    let (all, seen) = (said.bounds(), said.visible_bounds().unwrap());
    assert!((all.height - seen.height).abs() < 0.01, "{all:?} {seen:?}");
    assert!(all.height > 30.0 && all.x + all.width <= WINDOW.width);
    if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
        let path = Path::new(&dir).join("build-failed");
        ui.snapshot(&app.theme())
            .unwrap()
            .matches_image(path)
            .unwrap();
    }
    drop(ui);

    // it is of its view, and leaves with the next
    drop(app.update(Message::Tab(Tab::Mcp)));
    assert!(sim(&app).find(why.as_str()).is_err());

    // one that is longer than its place is scrolled there, and the
    // button of the form stays in view
    let (app, why) = failed(&"1234567890".repeat(400));
    let mut ui = sim(&app);
    let said = ui.find(why.as_str()).unwrap();
    let (all, seen) = (said.bounds(), said.visible_bounds().unwrap());
    assert!(all.height > seen.height && seen.height <= 132.0);
    let button = ui.find("Build index").unwrap();
    assert_eq!(
        button.visible_bounds().map(|b| b.y),
        Some(button.bounds().y)
    );
}
