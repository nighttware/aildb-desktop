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
    assert_eq!(app.asked.image.as_deref(), Some(photo.as_path()));
    let seq = app.query_image_seq();
    let thumb = work::query_picture(&photo);
    send(
        &mut app,
        [Message::QueryImageLoaded(seq, photo.clone(), thumb)],
    );
    assert!(app.query_thumb(&photo).is_some());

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
    assert_eq!(app.asked.image.as_deref(), Some(photo.as_path()));
    let seq = app.query_image_seq();
    let thumb = work::query_picture(&photo);
    send(
        &mut app,
        [Message::QueryImageLoaded(seq, photo.clone(), thumb)],
    );

    send(
        &mut app,
        [Message::Filters("path^=equipment/".into()), Message::Search],
    );
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);

    assert_eq!(app.turns.len(), 1);
    assert_eq!(app.turns[0].image.as_deref(), Some(photo.as_path()));
    assert_eq!(app.asked.image, None);
    assert_eq!(app.results[0].title(), "equipment/pump.png");
    assert_eq!(app.results[0].kind(), Kind::Picture);
    // thumbnail stays cached for the turn bubble
    assert!(app.query_thumb(&photo).is_some());

    // submitting with an empty composer after changing options
    // re-runs the previous image turn
    send(&mut app, [Message::Limit("1".into()), Message::Search]);
    assert_eq!(app.asked.image.as_deref(), Some(photo.as_path()));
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
