//! The Search view around a search: what a source says before anything
//! is asked of it, the buttons it has there, and the columns of the
//! records under a question. With the engine of the tests. It is a file
//! of its own for the reason that `tests/window_score.rs` gives.
#![cfg(feature = "fake-embedder")]

use std::path::Path;

use aildb_desktop::settings::Tab;
use aildb_desktop::work::{self, Indexing};
use aildb_desktop::{App, Message, Status};
use iced_test::core::{Rectangle, Size};
use iced_test::{Simulator, selector};

const WINDOW: Size = Size::new(1200.0, 780.0);

fn put(dir: &Path, path: &str, bytes: &[u8]) {
    let at = dir.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, bytes).unwrap();
}

fn sim(app: &App) -> Simulator<'_, Message> {
    Simulator::with_size(aildb_desktop::theme::settings(), WINDOW, app.view())
}

/// What the user does to the window as it is drawn now, and the
/// messages that came of it given to the state.
fn act(app: &mut App, what: impl FnOnce(&mut Simulator<'_, Message>)) -> Vec<Message> {
    let mut ui = sim(app);
    what(&mut ui);
    let messages: Vec<Message> = ui.into_messages().collect();
    for m in &messages {
        drop(app.update(m.clone()));
    }
    messages
}

/// The view as it is now, drawn, and where pictures are kept
/// (`AILDB_GUI_SHOTS`) written in both palettes: under `name` in the
/// one the window has, and under `name-light` or `name-dark` in the
/// other, so that whoever shows a view beside a light page and beside
/// a dark one has the same view for both.
fn shot(app: &mut App, name: &str) {
    draw(app, name);
    if std::env::var_os("AILDB_GUI_SHOTS").is_some() {
        let other = if app.settings.light { "dark" } else { "light" };
        app.settings.light = !app.settings.light;
        draw(app, &format!("{name}-{other}"));
        app.settings.light = !app.settings.light;
    }
}

fn draw(app: &App, name: &str) {
    let mut ui = sim(app);
    // the view is drawn whole, whether or not it is kept
    let snapshot = ui.snapshot(&app.theme()).unwrap();
    if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
        let path = Path::new(&dir).join(name);
        let _ = std::fs::remove_file(path.with_extension("png"));
        snapshot.matches_image(path).unwrap();
    }
}

/// Where a text is drawn.
fn place(app: &App, said: &str) -> Rectangle {
    let mut ui = sim(app);
    ui.find(said)
        .unwrap_or_else(|e| panic!("{said}: {e}"))
        .bounds()
}

#[test]
fn a_source_before_and_after_a_question() {
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("project");
    put(&dir, "notes/fruit.md", b"# Fruit\n\napple banana cherry\n");
    put(&dir, "animals.txt", b"zebra giraffe elephant\nlion tiger\n");
    let model = Indexing {
        model: "fake:32".into(),
        ..Indexing::default()
    };
    work::index(&dir, &model, None, &work::Stop::default(), &mut |_| {}).unwrap();
    let mut app = App::new(None);
    for m in [
        Message::Entry(dir.display().to_string()),
        Message::AddEntry,
        Message::Tab(Tab::Search),
    ] {
        drop(app.update(m));
    }

    // no figure is said of a file that was not read
    assert!(sim(&app).find("Search project").is_ok());
    assert!(sim(&app).find("Records").is_err());
    let sent = act(&mut app, |ui| {
        ui.click("Browse the records").unwrap();
    });
    assert!(matches!(sent[..], [Message::Tab(Tab::Browser)]));
    let browsed = work::browse(&work::file_of(&dir));
    let opened = app.opened;
    drop(app.update(Message::Browsed(opened, browsed)));
    drop(app.update(Message::Tab(Tab::Search)));
    for name in ["Records", "Model", "Scores", "Size"] {
        assert!(sim(&app).find(name).is_ok(), "{name}");
    }
    assert!(sim(&app).find("fake:32").is_ok());
    shot(&mut app, "search-start");

    // what is typed goes to the input, and the search is under way
    act(&mut app, |ui| {
        ui.click(selector::id("composer-input")).unwrap();
        ui.typewrite("apple banana cherry");
    });
    act(&mut app, |ui| {
        ui.click(selector::id("send-query")).unwrap();
    });
    assert!(app.busy());
    assert!(sim(&app).find("Searching...").is_ok());
    shot(&mut app, "search-searching");
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    drop(app.update(Message::Found(session, found)));
    drop(app.update(Message::ClosePreview));

    // the ranks begin under one another, and the scores end so
    let question = place(&app, "apple banana cherry");
    let (first, second) = (app.results[0].clone(), app.results[1].clone());
    let score = |app: &App, row: &work::Row| place(app, &work::score_text(row.score, None));
    let (one, two) = (place(&app, "1"), place(&app, "2"));
    assert_eq!(one.x, two.x);
    assert_eq!(one.x, question.x);
    let (above, under) = (score(&app, &first), score(&app, &second));
    assert_eq!(above.x + above.width, under.x + under.width);
    assert!(question.y < one.y && one.y < two.y);
    assert!(place(&app, "2 matching records").y < one.y);

    // a new search is the view of the source again
    let sent = act(&mut app, |ui| {
        ui.click(selector::id("new-search")).unwrap();
    });
    assert!(matches!(sent[..], [Message::NewSession]));
    assert!(app.turns.is_empty());
    assert!(sim(&app).find("Search project").is_ok());

    // a run that is begun from here is seen in its view
    let sent = act(&mut app, |ui| {
        ui.click("Index again").unwrap();
    });
    assert!(matches!(sent[..], [Message::IndexAgain]));
    assert_eq!(app.settings.tab, Tab::Index);
    assert!(app.busy(), "{:?}", app.status);
    assert!(matches!(app.status, Status::Working(_)));
}
