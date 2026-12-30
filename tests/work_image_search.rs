//! Searching an indexed directory by a picture in `work`, with the
//! engine of the tests (`fake-embedder`).
#![cfg(feature = "fake-embedder")]

mod common;

use aildb_desktop::work::{self, Asked, Engines};

#[test]
fn search_directory_by_picture_and_check_capabilities() {
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("catalog");
    std::fs::create_dir_all(dir.join("equipment/pump")).unwrap();
    std::fs::create_dir_all(dir.join("equipment/valve")).unwrap();
    std::fs::create_dir_all(dir.join("other")).unwrap();

    assert!(!work::directory_images(&dir));

    let pump = common::png(160, 120, "centrifugal pump steel flange", |_, _| {
        [40, 100, 200]
    });
    let valve = common::png(160, 120, "brass gate valve wheel", |_, _| [200, 160, 40]);
    let poster = common::png(160, 120, "centrifugal pump steel flange poster", |_, _| {
        [40, 100, 200]
    });
    std::fs::write(dir.join("equipment/pump/front.png"), &pump).unwrap();
    std::fs::write(dir.join("equipment/valve/side.png"), &valve).unwrap();
    std::fs::write(dir.join("other/poster.png"), &poster).unwrap();

    let projector = top.path().join("mmproj.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let options = aildb::index::Options {
        model: Some("fake:64".into()),
        projector: Some(projector.display().to_string()),
        ..Default::default()
    };
    aildb::index::run(&dir, &options, &mut |_| {}).unwrap();
    assert!(work::directory_images(&dir));

    // a different picture sharing visual words finds the matching
    // equipment picture when filtered to equipment/
    let query_path = top.path().join("user_pump.png");
    let query_bytes = common::png(200, 150, "centrifugal pump flange angle", |_, _| {
        [45, 105, 205]
    });
    std::fs::write(&query_path, &query_bytes).unwrap();

    // thumbnail decoding respects THUMB and rejects non-images
    let thumb = work::query_picture(&query_path).unwrap();
    assert!(thumb.width <= work::THUMB && thumb.height <= work::THUMB);
    let bad_file = top.path().join("notes.txt");
    std::fs::write(&bad_file, b"not a picture").unwrap();
    assert!(work::query_picture(&bad_file).is_err());

    let engines = Engines::default();
    let mut asked = Asked {
        image: Some(query_path.clone()),
        filters: "path^=equipment/".into(),
        limit: "2".into(),
        ..Asked::default()
    };
    let found = work::search_directory(&engines, &dir, &asked, None).unwrap();
    assert_eq!(found.rows.len(), 2);
    assert_eq!(found.rows[0].title(), "equipment/pump/front.png");

    // clearing options keeps the attached picture
    asked.clear();
    assert_eq!(asked.image.as_deref(), Some(query_path.as_path()));
    assert!(asked.filters.is_empty());

    // least score filters out low-scoring matches
    let strict = Asked {
        image: Some(query_path.clone()),
        filters: "path^=equipment/".into(),
        least: "0.999".into(),
        ..Asked::default()
    };
    let found = work::search_directory(&engines, &dir, &strict, None).unwrap();
    assert!(found.rows.is_empty());
    assert!(!found.below.is_empty());

    // missing or unreadable image fails with its status
    let missing = Asked {
        image: Some(top.path().join("absent.png")),
        ..Asked::default()
    };
    assert!(
        work::search_directory(&engines, &dir, &missing, None)
            .unwrap_err()
            .contains("status 4")
    );
    let bad = Asked {
        image: Some(bad_file),
        ..Asked::default()
    };
    assert!(
        work::search_directory(&engines, &dir, &bad, None)
            .unwrap_err()
            .contains("status 3")
    );

    // a directory indexed without a projector reports false and
    // refuses image search with status 7
    let text_dir = top.path().join("text_only");
    std::fs::create_dir_all(&text_dir).unwrap();
    std::fs::write(text_dir.join("a.txt"), b"hello world\n").unwrap();
    let text_opts = aildb::index::Options {
        model: Some("fake:32".into()),
        ..Default::default()
    };
    aildb::index::run(&text_dir, &text_opts, &mut |_| {}).unwrap();
    assert!(!work::directory_images(&text_dir));
    let err = work::search_directory(
        &engines,
        &text_dir,
        &Asked {
            image: Some(query_path.clone()),
            ..Asked::default()
        },
        None,
    )
    .unwrap_err();
    assert!(err.contains("status 7"), "{err}");

    // a concurrent rebuild with a same-dimension text-only model
    // between embedding and scoring is refused instead of scoring the
    // replacement index under the previous model's name
    let swap_dir = dir.clone();
    let err = work::search_directory_with(
        &engines,
        &dir,
        &Asked {
            image: Some(query_path),
            stale: true,
            ..Asked::default()
        },
        None,
        move || {
            std::fs::write(swap_dir.join("new.txt"), b"only in replacement\n").unwrap();
            let text_only = aildb::index::Options {
                model: Some("fake:64".into()),
                ..Default::default()
            };
            aildb::index::run(&swap_dir, &text_only, &mut |_| {}).unwrap();
        },
    )
    .unwrap_err();
    assert!(
        err.contains("rebuilt with another model") && err.contains("status 3"),
        "{err}"
    );
}
