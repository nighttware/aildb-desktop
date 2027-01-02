//! The popup that asks for the index of a repository and what the Browser view
//! does to the file of an index, drawn and pressed without a display.
//! The one test of this file draws the window (`tests/window.rs`).
#![cfg(feature = "fake-embedder")]

mod common;

use std::path::Path;

use aildb_desktop::settings::Tab;
use aildb_desktop::work::{self, Stop};
use aildb_desktop::{App, Message};
use common::repository;
use iced_test::core::Size;
use iced_test::{Simulator, selector};

fn sim(app: &App) -> Simulator<'_, Message> {
    sized(app, 1200.0, 780.0)
}

fn sized(app: &App, width: f32, height: f32) -> Simulator<'_, Message> {
    let window = Size::new(width, height);
    Simulator::with_size(aildb_desktop::theme::settings(), window, app.view())
}

/// The records of Browser and the preview of one are there to be read
/// and pressed in a small window, whatever is said over them.
fn records_in_view(app: &App) {
    let name = app.browsed.records[1].name.clone();
    for (width, height) in [(900.0, 600.0), (1024.0, 600.0)] {
        let mut ui = sized(app, width, height);
        for id in ["browser-records", "browser-preview"] {
            let seen = ui.find(selector::id(id)).unwrap().visible_bounds();
            let seen = seen.unwrap_or_else(|| panic!("{id} at {width}"));
            assert!(seen.height >= 180.0, "{id} at {width}: {seen:?}");
        }
        // and what is done to the file is over them
        ui.find(selector::id("compact")).unwrap();
        ui.click(name.as_str()).unwrap();
        let sent: Vec<Message> = ui.into_messages().collect();
        assert!(matches!(sent[..], [Message::SelectRecord(1)]), "{sent:?}");
    }
}

fn act(app: &mut App, what: impl FnOnce(&mut Simulator<'_, Message>)) -> Vec<Message> {
    let mut ui = sim(app);
    what(&mut ui);
    let messages: Vec<Message> = ui.into_messages().collect();
    for m in &messages {
        drop(app.update(m.clone()));
    }
    messages
}

fn shot(app: &App, name: &str) {
    let snapshot = sim(app).snapshot(&app.theme()).unwrap();
    if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
        let path = Path::new(&dir).join(name);
        let _ = std::fs::remove_file(path.with_extension("png"));
        snapshot.matches_image(path).unwrap();
    }
}

#[test]
fn a_repository_by_its_popup_and_its_files_restored() {
    let top = tempfile::tempdir().unwrap();
    let dir = repository(top.path());
    let out = top.path().join("books.aildb");
    let mut app = App::new(None);
    // the popup is opened by the first icon over the sources, from any
    // view, over what is there
    let sent = act(&mut app, |ui| {
        ui.click(selector::id("add-repository")).unwrap();
    });
    assert!(matches!(sent[..], [Message::OpenRepository]), "{sent:?}");
    assert_eq!(app.settings.tab, Tab::Search);
    // nothing under it is pressed
    let sent = act(&mut app, |ui| {
        ui.click("Browser").unwrap();
    });
    assert!(sent.is_empty(), "{sent:?}");
    // and it does not run before it has an address
    let sent = act(&mut app, |ui| {
        ui.click(selector::id("run-repository")).unwrap();
    });
    assert!(sent.is_empty(), "{sent:?}");
    shot(&app, "repository-empty");
    act(&mut app, |ui| {
        ui.click("https://github.com/nighttware/aildb").unwrap();
        ui.typewrite(&dir.display().to_string());
    });
    act(&mut app, |ui| {
        // the file is offered, so that the address is enough
        assert!(ui.find("/path/to/repository.aildb").is_err());
        ui.find(selector::id("run-repository")).unwrap();
    });
    drop(app.update(Message::PickedRepositoryOut(Some(out.clone()))));
    act(&mut app, |ui| {
        // a prefix is there to be read before a model is
        ui.click("search_query: ").unwrap();
        ui.typewrite("ask: ");
    });
    act(&mut app, |ui| {
        assert!(ui.find("search_query: ").is_err());
        ui.click("/path/to/model.gguf").unwrap();
        ui.typewrite("fake:32");
    });
    shot(&app, "repository-filled");
    let sent = act(&mut app, |ui| {
        ui.click(selector::id("run-repository")).unwrap();
    });
    assert!(matches!(sent[..], [Message::RunRepository]), "{sent:?}");
    act(&mut app, |ui| {
        ui.find("Stop").unwrap();
    });
    shot(&app, "repository-working");
    drop(app.update(Message::Indexed(
        app.run,
        Err("git: no such repository".into()),
    )));
    act(&mut app, |ui| {
        ui.find(selector::id("repository-failed")).unwrap();
    });
    shot(&app, "repository-failed");
    drop(app.update(Message::RunRepository));
    let stopped = work::Ran {
        repository: Some((work::Commit::default(), top.path().join("none.aildb"))),
        nothing: true,
        ..Default::default()
    };
    drop(app.update(Message::Indexed(app.run, Ok(stopped))));
    act(&mut app, |ui| {
        ui.find(selector::id("repository-stopped")).unwrap();
        assert!(ui.find(selector::id("repository-failed")).is_err());
    });
    shot(&app, "repository-stopped");
    drop(app.update(Message::RunRepository));
    let asked = app.naming.clone().unwrap();
    let done = work::index_repository(&asked.of, &asked.asked, None, &Stop::default(), &mut |_| {});
    drop(app.update(Message::Indexed(app.run, done)));
    assert_eq!(app.target(), Some(out.as_path()));
    act(&mut app, |ui| {
        assert!(ui.find(selector::id("repository")).is_err());
        ui.find("Index repository").unwrap();
        assert!(ui.find("Index directory").is_err());
    });
    shot(&app, "index-repository-done");

    act(&mut app, |ui| {
        ui.click("Browser").unwrap();
    });
    let opened = app.opened;
    drop(app.update(Message::Browsed(opened, work::browse(&out))));
    records_in_view(&app);
    let to = top.path().join("back");
    let restored = work::restore(&out, &to);
    drop(app.update(Message::PickedRestore(Some(to))));
    drop(app.update(Message::Tended(opened, false, restored)));
    act(&mut app, |ui| {
        ui.find(selector::id("tended")).unwrap();
        ui.find(selector::id("restore-files")).unwrap();
        // its files are compressed already
        assert!(ui.find(selector::id("ask-compress")).is_err());
    });
    shot(&app, "browser-restored");
    app.tended.as_mut().unwrap().missing = (0..40)
        .map(|n| format!("a/long/path/of/a/file/{n}.txt: the index keeps no bytes of it"))
        .collect();
    records_in_view(&app);
    app.ask_compress = true;
    records_in_view(&app);
    app.ask_compress = false;

    // of an index whose files are not, the question is asked first
    app.browsed.plain = true;
    let sent = act(&mut app, |ui| {
        ui.click(selector::id("ask-compress")).unwrap();
    });
    assert!(matches!(sent[..], [Message::AskCompress(true)]));
    shot(&app, "browser-compress");
    let sent = act(&mut app, |ui| {
        ui.click(selector::id("compress")).unwrap();
    });
    assert!(matches!(sent[..], [Message::Compact(true)]));
}
