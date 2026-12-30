//! Image search flows in `App`: picking or dropping a picture, mutual
//! exclusivity with typed words, running a search, re-running with
//! changed options, and pruning query thumbnails.
#![cfg(feature = "fake-embedder")]

mod common;

use std::path::Path;

use aildb_desktop::work::{self, Kind};
use aildb_desktop::{App, Message, Status};

fn send(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for m in messages {
        drop(app.update(m));
    }
}

fn indexed(top: &Path, with_projector: bool) -> std::path::PathBuf {
    let dir = top.join(if with_projector {
        "with_img"
    } else {
        "text_only"
    });
    std::fs::create_dir_all(dir.join("equipment")).unwrap();
    std::fs::write(
        dir.join("equipment/pump.png"),
        common::png(160, 120, "centrifugal pump steel flange", |_, _| {
            [40, 110, 210]
        }),
    )
    .unwrap();
    std::fs::write(
        dir.join("equipment/valve.png"),
        common::png(160, 120, "brass gate valve wheel", |_, _| [210, 170, 40]),
    )
    .unwrap();
    std::fs::write(dir.join("notes.txt"), "warehouse inventory\n").unwrap();

    let projector = with_projector.then(|| {
        let p = top.join("mmproj.gguf");
        std::fs::write(&p, b"GGUF").unwrap();
        p.display().to_string()
    });
    let options = aildb::index::Options {
        model: Some("fake:64".into()),
        projector,
        ..Default::default()
    };
    aildb::index::run(&dir, &options, &mut |_| {}).unwrap();
    dir
}

#[test]
fn pick_drop_search_and_rerun_by_picture() {
    let top = tempfile::tempdir().unwrap();
    let dir = indexed(top.path(), true);
    let text_dir = indexed(top.path(), false);

    let photo = top.path().join("field_pump.png");
    std::fs::write(
        &photo,
        common::png(180, 140, "centrifugal pump flange angle", |_, _| {
            [50, 120, 215]
        }),
    )
    .unwrap();

    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [Message::Entry(dir.display().to_string()), Message::AddEntry],
    );
    assert!(app.directory_images);

    // typing text then picking an image clears text; typing text
    // clears the attached image
    send(
        &mut app,
        [
            Message::Query("pump".into()),
            Message::PickedSearchImage(Some(photo.clone())),
        ],
    );
    assert_eq!(app.asked.query, "");
    assert_eq!(
        app.asked.image.as_ref().map(|p| p.path.as_path()),
        Some(photo.as_path())
    );
    let id1 = app.query_image_seq();
    let loaded = work::load_query_picture(&photo);
    send(&mut app, [Message::QueryImageLoaded(id1, loaded)]);
    assert!(app.query_thumb(id1).is_some());

    send(&mut app, [Message::Query("valve".into())]);
    assert_eq!(app.asked.image, None);
    assert_eq!(app.query_thumbs_held(), 0);

    // dropping a non-picture file is refused cleanly
    let txt = top.path().join("readme.txt");
    std::fs::write(&txt, b"hello").unwrap();
    send(&mut app, [Message::FileDropped(txt)]);
    assert!(matches!(app.status, Status::Failed(_)));
    assert_eq!(app.asked.image, None);

    // dropping a PNG attaches it and runs an image search
    send(&mut app, [Message::FileDropped(photo.clone())]);
    assert_eq!(
        app.asked.image.as_ref().map(|p| p.path.as_path()),
        Some(photo.as_path())
    );
    let id2 = app.query_image_seq();
    assert_ne!(id2, id1);
    let loaded = work::load_query_picture(&photo);
    send(&mut app, [Message::QueryImageLoaded(id2, loaded)]);

    send(
        &mut app,
        [Message::Filters("path^=equipment/".into()), Message::Search],
    );
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);

    assert_eq!(app.turns.len(), 1);
    assert_eq!(
        app.turns[0].image.as_ref().map(|p| p.path.as_path()),
        Some(photo.as_path())
    );
    assert_eq!(app.asked.image, None);
    assert_eq!(app.results[0].title(), "equipment/pump.png");
    assert_eq!(app.results[0].kind(), Kind::Picture);
    // thumbnail stays cached for the turn bubble
    assert!(app.query_thumb(id2).is_some());

    // submitting with an empty composer after changing options
    // re-runs the previous image turn
    send(&mut app, [Message::Limit("1".into()), Message::Search]);
    assert_eq!(
        app.asked.image.as_ref().map(|p| p.path.as_path()),
        Some(photo.as_path())
    );
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.turns.len(), 2);
    assert_eq!(app.results.len(), 1);
    assert_eq!(app.results[0].title(), "equipment/pump.png");

    // clearing the session releases query thumbnails
    send(&mut app, [Message::NewSession]);
    assert_eq!(app.query_thumbs_held(), 0);
    assert_eq!(app.asked.image, None);

    // opening a directory without a projector disables image search
    // and rejects dropped pictures
    send(
        &mut app,
        [
            Message::Entry(text_dir.display().to_string()),
            Message::AddEntry,
        ],
    );
    assert!(!app.directory_images);
    send(&mut app, [Message::FileDropped(photo)]);
    assert!(matches!(app.status, Status::Failed(ref s) if s.contains("projector")));
    assert_eq!(app.asked.image, None);
}

#[test]
fn same_path_overwritten_keeps_distinct_thumbnails_and_bytes() {
    let top = tempfile::tempdir().unwrap();
    let dir = indexed(top.path(), true);

    let shared = top.path().join("photo.png");
    let pump_bytes = common::png(180, 140, "centrifugal pump flange angle", |_, _| {
        [50, 120, 215]
    });
    let valve_bytes = common::png(180, 140, "brass gate valve wheel angle", |_, _| {
        [215, 175, 45]
    });

    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [
            Message::Entry(dir.display().to_string()),
            Message::AddEntry,
            Message::Filters("path^=equipment/".into()),
        ],
    );

    // first attachment: pump photo at photo.png; start loading it
    // off-thread and submit the search before its load completes
    std::fs::write(&shared, &pump_bytes).unwrap();
    send(&mut app, [Message::PickedSearchImage(Some(shared.clone()))]);
    let pump_id = app.query_image_seq();
    let pump_loaded = work::load_query_picture(&shared);
    send(&mut app, [Message::Search]);
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.turns.len(), 1);
    assert_eq!(app.results[0].title(), "equipment/pump.png");

    // overwrite photo.png with the valve photo and attach it again
    std::fs::write(&shared, &valve_bytes).unwrap();
    send(&mut app, [Message::PickedSearchImage(Some(shared.clone()))]);
    let valve_id = app.query_image_seq();
    assert_ne!(valve_id, pump_id);

    // deliver the newer attachment's load FIRST, then overwrite the
    // file on disk again before submitting the second search
    let valve_loaded = work::load_query_picture(&shared);
    send(
        &mut app,
        [Message::QueryImageLoaded(valve_id, valve_loaded)],
    );
    let valve_handle_before = app.query_thumb(valve_id).cloned().unwrap();
    std::fs::write(&shared, &pump_bytes).unwrap();

    send(&mut app, [Message::Search]);
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.turns.len(), 2);
    // the second search used the valve bytes captured at attach time,
    // not the pump bytes overwritten onto photo.png afterwards
    assert_eq!(app.results[0].title(), "equipment/valve.png");

    // now deliver the older pump attachment's load in reverse order
    send(&mut app, [Message::QueryImageLoaded(pump_id, pump_loaded)]);

    // both turns share the path photo.png, yet hold distinct ids,
    // distinct cached thumbnails, and their own captured bytes
    assert_eq!(app.query_thumbs_held(), 2);
    let pump_thumb = app.query_thumb(pump_id).unwrap();
    let valve_thumb = app.query_thumb(valve_id).unwrap();
    assert_eq!(valve_thumb, &valve_handle_before);
    assert_ne!(pump_thumb, valve_thumb);

    let turn0_pic = app.turns[0].image.as_ref().unwrap();
    let turn1_pic = app.turns[1].image.as_ref().unwrap();
    assert_eq!(turn0_pic.path, shared);
    assert_eq!(turn1_pic.path, shared);
    assert_eq!(turn0_pic.id, pump_id);
    assert_eq!(turn1_pic.id, valve_id);
    assert_eq!(turn0_pic.bytes.as_deref(), Some(pump_bytes.as_slice()));
    assert_eq!(turn1_pic.bytes.as_deref(), Some(valve_bytes.as_slice()));
}
