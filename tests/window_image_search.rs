//! The Search view drawn with a query picture attached to the composer
//! and with a completed image-search turn, using the simulator of iced
//! and the engine of the tests.
//!
//! With `AILDB_GUI_SHOTS=DIRECTORY` in the environment each view is
//! written there as a PNG file.
//!
//! Standalone file so only one renderer exists in the process.
#![cfg(feature = "fake-embedder")]

mod common;

use std::path::Path;

use aildb_desktop::work::{self, Kind};
use aildb_desktop::{App, Message};
use iced_test::Simulator;
use iced_test::core::{Settings as CoreSettings, Size};

const WINDOW: Size = Size::new(1200.0, 780.0);

fn sim(app: &App) -> Simulator<'_, Message> {
    Simulator::with_size(CoreSettings::default(), WINDOW, app.view())
}

fn send(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for m in messages {
        drop(app.update(m));
    }
}

fn shot(app: &App, name: &str) {
    let mut ui = sim(app);
    drop(ui.snapshot(&app.theme()).unwrap());
    std::thread::sleep(std::time::Duration::from_millis(300));
    let snapshot = ui.snapshot(&app.theme()).unwrap();
    if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
        let path = Path::new(&dir).join(name);
        let _ = std::fs::remove_file(path.with_extension("png"));
        snapshot.matches_image(path).unwrap();
    }
}

#[test]
fn search_by_picture_drawn() {
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("catalog");
    std::fs::create_dir_all(dir.join("equipment/pump-x200")).unwrap();
    std::fs::create_dir_all(dir.join("equipment/valve-v10")).unwrap();
    std::fs::write(
        dir.join("equipment/pump-x200/front.png"),
        common::png(320, 240, "centrifugal pump steel flange", |x, y| {
            [
                30,
                ((x / 2) as u8).saturating_add(60),
                (y as u8).saturating_add(80),
            ]
        }),
    )
    .unwrap();
    std::fs::write(
        dir.join("equipment/valve-v10/side.png"),
        common::png(320, 240, "brass gate valve wheel", |x, y| {
            [
                ((x / 2) as u8).saturating_add(120),
                ((y / 2) as u8).saturating_add(100),
                30,
            ]
        }),
    )
    .unwrap();

    let projector = top.path().join("mmproj.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let options = aildb::index::Options {
        model: Some("fake:64".into()),
        projector: Some(projector.display().to_string()),
        ..Default::default()
    };
    aildb::index::run(&dir, &options, &mut |_| {}).unwrap();

    let query = top.path().join("field_photo.png");
    std::fs::write(
        &query,
        common::png(240, 180, "centrifugal pump flange angle", |x, y| {
            [
                35,
                ((x / 2) as u8).saturating_add(70),
                (y as u8).saturating_add(90),
            ]
        }),
    )
    .unwrap();

    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [
            Message::Entry(dir.display().to_string()),
            Message::AddEntry,
            Message::PickedSearchImage(Some(query.clone())),
        ],
    );
    let seq = app.query_image_seq();
    let thumb = work::query_picture(&query);
    send(
        &mut app,
        [Message::QueryImageLoaded(seq, query.clone(), thumb)],
    );

    // composer shows the attached picture chip
    assert!(sim(&app).find("field_photo.png").is_ok());
    shot(&app, "search-image-composer");

    // submit the image search and render results with thumbnails
    send(&mut app, [Message::Search]);
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    let small = work::thumbs(&work::file_of(&dir), &app.thumbs_asked());
    let seen = app.index_seen();
    send(&mut app, [Message::Thumbs(seen, small)]);
    let of = app.previewing().unwrap().clone();
    let row = app.previewed_row().unwrap().clone();
    let shown = work::shown(&work::file_of(&dir), &row);
    send(&mut app, [Message::Previewed(of, shown)]);

    assert_eq!(app.selected_row().unwrap().kind(), Kind::Picture);
    let mut ui = sim(&app);
    assert!(ui.find("field_photo.png").is_ok());
    assert!(ui.find("equipment/pump-x200/front.png").is_ok());
    drop(ui);
    shot(&app, "search-image-results");
}
