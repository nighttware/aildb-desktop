//! What the window does with the file of an index that names its
//! model: that of a directory which was moved from it.
#![cfg(feature = "fake-embedder")]

use std::path::Path;

use aildb_desktop::settings::Tab;
use aildb_desktop::work::{self, Indexing, Stop};
use aildb_desktop::{App, Message, TurnOutcome};

fn send(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for m in messages {
        drop(app.update(m));
        drop(app.view());
    }
}

fn search(app: &mut App, words: &str) {
    send(app, [Message::Query(words.into()), Message::Search]);
    let target = app.target().unwrap().to_path_buf();
    let found = work::search_target(app.engines(), &target, &app.asked, None);
    let session = app.session;
    send(app, [Message::Found(session, found)]);
}

/// The index of the directory `dir`, made with the engine of the tests.
fn indexed(dir: &Path) {
    let asked = Indexing {
        model: "fake:32".into(),
        ..Indexing::of(dir, None, None).0
    };
    work::index(dir, &asked, None, &Stop::default(), &mut |_| {}).unwrap();
}

#[test]
fn an_index_moved_from_its_directory_is_asked_in_words() {
    let top = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("GIT_CEILING_DIRECTORIES", top.path()) };
    let dir = top.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("animals.txt"), "zebra giraffe elephant\n").unwrap();
    std::fs::write(dir.join("tools.txt"), "hammer wrench pliers\n").unwrap();
    indexed(&dir);
    let moved = top.path().join("moved.aildb");
    std::fs::copy(work::file_of(&dir), &moved).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let mut app = App::new(None);
    send(&mut app, [Message::Open(moved.clone())]);
    assert!(app.in_words && app.repository_of.is_none());
    assert_eq!(app.settings.tab, Tab::Search);
    search(&mut app, "wrench pliers");
    assert_eq!(app.results[0].path(), Some("tools.txt"));

    // the numbers of a vector are still one, if they are as many as
    // the vectors of the index have
    let vector = vec!["0.5"; 32].join(",");
    search(&mut app, &vector);
    let TurnOutcome::Results(found) = &app.turns[1].outcome else {
        panic!("{:?}", app.turns[1].outcome);
    };
    assert_eq!((found.rows.len(), found.model.as_str()), (2, ""));

    // a client of MCP is given the model, and asks in words too
    let args = work::served(&moved);
    assert_eq!(
        args[..3],
        ["mcp".to_string(), "-s".into(), moved.display().to_string()]
    );
    assert_eq!(args[3..], ["-m", "fake:32"]);
    let lines = work::export(&moved, Path::new("aildb"));
    assert!(lines[1].1.contains(r#""-m", "fake:32"]"#), "{}", lines[1].1);
    let json: serde_json::Value = serde_json::from_str(&lines[2].1).unwrap();
    assert_eq!(json["mcpServers"]["aildb"]["args"][4], "fake:32");
}
