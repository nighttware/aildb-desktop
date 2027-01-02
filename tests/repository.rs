//! What the window does with the file of an index that names its
//! model: the index of a repository of git made, searched in words and
//! refreshed, and that of a directory which was moved from it; its
//! files restored, and the index compacted and compressed. The
//! repositories are made by the test, and no network is asked.
#![cfg(feature = "fake-embedder")]

mod common;

use std::path::{Path, PathBuf};

use aildb_desktop::settings::{Model, Settings, Tab};
use aildb_desktop::work::{self, Indexing, Origin, Repository, Stop};
use aildb_desktop::{App, Message, Status, TurnOutcome};
use common::{alone, git, no_tree_above, repository};

fn send(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for m in messages {
        drop(app.update(m));
        drop(app.view());
    }
}

/// The run that a button starts, done here: that of the popup where it
/// is open, and otherwise that of the source in use.
fn run(app: &mut App) -> Result<work::Ran, String> {
    let (of, asked) = match app.naming.clone() {
        Some(n) => {
            send(app, [Message::RunRepository]);
            let n = app.naming.clone().unwrap_or(n);
            (n.of, n.asked)
        }
        None => {
            send(app, [Message::RunIndex]);
            (app.repository.clone().unwrap(), app.indexing.clone())
        }
    };
    assert!(app.busy(), "{:?}", app.status);
    let done = work::index_repository(&of, &asked, None, &Stop::default(), &mut |_| {});
    send(app, [Message::Indexed(app.run, done.clone())]);
    // Browser, where it is in view, reads the index that is there now
    if done.is_ok() && app.settings.tab == Tab::Browser {
        assert!(app.busy(), "{:?}", app.status);
        let page = work::browse(&work::file_of(app.target().unwrap()));
        send(app, [Message::Browsed(app.opened, page)]);
    }
    done
}

fn search(app: &mut App, words: &str) {
    send(app, [Message::Query(words.into()), Message::Search]);
    let target = app.target().unwrap().to_path_buf();
    let found = work::search_target(app.engines(), &target, &app.asked, None);
    let session = app.session;
    send(app, [Message::Found(session, found)]);
}

fn report(app: &App, name: &str) -> Option<String> {
    let found = app.browsed.report.iter().find(|(n, _)| n == name);
    found.map(|(_, value)| value.clone())
}

fn browse(app: &mut App) {
    send(app, [Message::Tab(Tab::Browser)]);
    let page = work::browse(&work::file_of(app.target().unwrap()));
    let opened = app.opened;
    send(app, [Message::Browsed(opened, page)]);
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
fn a_repository_indexed_searched_and_refreshed() {
    let top = tempfile::tempdir().unwrap();
    let dir = repository(top.path());
    let out = top.path().join("books.aildb");
    let settings = top.path().join("gui.json");
    let mut app = App::new(Some(settings.clone()));

    // it is asked for in a popup, from any view, and can be put away
    send(&mut app, [Message::OpenRepository]);
    let asked = app.naming.as_ref().unwrap();
    assert_eq!(asked.of, Repository::default());
    assert!(asked.other_model(), "no model is offered");
    assert_eq!(app.repository, None);
    send(&mut app, [Message::CloseRepository]);
    assert_eq!(app.naming, None);

    // the file follows the address until one is named, and again once
    // that one is taken away
    let offered = |app: &App| app.naming.as_ref().unwrap().of.out.clone();
    send(
        &mut app,
        [
            Message::OpenRepository,
            Message::RepositoryFrom("git@github.com:nighttware/aildb.git".into()),
        ],
    );
    assert_eq!(offered(&app).file_name().unwrap(), "aildb.aildb");
    send(
        &mut app,
        [
            Message::RepositoryOut("mine.aildb".into()),
            Message::RepositoryFrom("host:books".into()),
        ],
    );
    assert_eq!(offered(&app), Path::new("mine.aildb"));
    send(
        &mut app,
        [
            Message::RepositoryOut(String::new()),
            Message::RepositoryFrom("host:other".into()),
        ],
    );
    assert_eq!(offered(&app).file_name().unwrap(), "other.aildb");

    // one that lacks the model says so, writes nothing and keeps what
    // was written into it, also when its icon is pressed again
    send(
        &mut app,
        [
            Message::RepositoryFrom(dir.display().to_string()),
            Message::PickedRepositoryOut(Some(out.clone())),
        ],
    );
    let why = run(&mut app).unwrap_err();
    assert!(why.contains("needs a model"), "{why}");
    assert!(matches!(app.status, Status::Failed(_)) && !out.exists());
    send(&mut app, [Message::RepositoryModel("fake:32".into())]);
    send(&mut app, [Message::OpenRepository]);
    assert_eq!(
        app.naming.as_ref().unwrap().of.from,
        dir.display().to_string()
    );

    // while it runs it is not put away and not written into
    send(
        &mut app,
        [
            Message::PickedRepositoryOut(Some(top.path().join("let-go.aildb"))),
            Message::RunRepository,
            Message::CloseRepository,
            Message::RepositoryFrom("another".into()),
        ],
    );
    assert_eq!(
        app.naming.as_ref().unwrap().of.from,
        dir.display().to_string()
    );
    let started = app.run;
    send(
        &mut app,
        [Message::Indexed(started, Err("it ended".into()))],
    );

    send(&mut app, [Message::PickedRepositoryOut(Some(out.clone()))]);
    let ran = run(&mut app).unwrap();
    // the file is the source in use, and its run is still said
    assert_eq!(app.target(), Some(out.as_path()));
    assert_eq!((app.settings.tab, &app.naming), (Tab::Index, &None));
    assert!(matches!(app.status, Status::Done(_)), "{:?}", app.status);
    assert_eq!(app.summary.as_ref(), Some(&ran));
    let (of, file) = ran.repository.clone().unwrap();
    assert_eq!((of.commit.len(), &file), (40, &out));
    assert!(ran.sentences()[0].contains(&of.commit));
    // the index says what it is of and what it was made with
    assert_eq!(app.repository_of, Some(of.clone()));
    assert_eq!(app.repository.as_ref().unwrap().from, of.url);
    assert_eq!(app.origin, Origin::Index);
    assert_eq!(app.indexing.model, "fake:32");
    assert_eq!(
        app.settings.last.as_ref().unwrap().file,
        Path::new("fake:32")
    );

    // it is asked in words, and not refreshed by a search
    assert!(app.in_words && !app.directory_images);
    send(&mut app, [Message::Tab(Tab::Search)]);
    search(&mut app, "zebra stripes");
    assert_eq!(app.results[0].path(), Some("read.md"));
    let TurnOutcome::Results(found) = &app.turns[0].outcome else {
        panic!("{:?}", app.turns[0].outcome);
    };
    assert_eq!((found.refresh, found.wrote), (work::Refresh::Done, false));
    assert_eq!(found.model, "fake:32");

    // the browser says the repository and the commit
    browse(&mut app);
    assert_eq!(report(&app, "Repository"), Some(of.url.clone()));
    assert_eq!(report(&app, "Commit"), Some(of.commit.clone()));

    // a later commit is in the index after another run, which begins
    // from Search too; a run on the same commit changes nothing
    std::fs::write(dir.join("whales.md"), "whale plankton\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "two"]);
    let again = run(&mut app).unwrap();
    assert_eq!(again.summary.added, 1);
    assert_ne!(again.repository.as_ref().unwrap().0.commit, of.commit);
    assert_eq!(app.repository_of, Some(again.repository.unwrap().0));
    let same = run(&mut app).unwrap();
    assert_eq!((same.summary.added, same.summary.embedded), (0, 0));

    // the model of the last index is offered for another repository,
    // with its prefixes, and the index in use is as it was
    send(&mut app, [Message::OpenRepository]);
    let asked = app.naming.clone().unwrap();
    assert_eq!(
        (asked.offered.model.as_str(), asked.origin.clone()),
        ("fake:32", Origin::Last)
    );
    assert!(!asked.other_model());
    send(&mut app, [Message::RepositoryModel("fake:16".into())]);
    assert!(app.naming.as_ref().unwrap().other_model());
    assert_eq!(app.indexing.model, "fake:32");
    assert_eq!(app.repository.as_ref().unwrap().from, of.url);

    // a window that is opened again finds it as it is
    let app = App::new(Some(settings));
    assert!(app.in_words && app.repository.is_some());
    assert_eq!(app.indexing.model, "fake:32");
}

#[test]
fn an_index_of_a_repository_in_a_directory_that_is_open() {
    let Some(top) = no_tree_above("an_index_of_a_repository_in_a_directory_that_is_open") else {
        return;
    };
    let dir = repository(top.path());
    let folder = top.path().join("folder");
    std::fs::create_dir(&folder).unwrap();
    made_otherwise(&dir, &work::file_of(&folder));
    let mut app = App::new(None);
    send(&mut app, [Message::Open(folder.clone())]);
    let of = app.repository.clone().unwrap();
    assert_eq!(Path::new(&of.out), work::file_of(&folder));

    // a file of the directory is not the one of the repository that has
    // its path, and is not opened in its place
    std::fs::write(folder.join("read.md"), "another\n").unwrap();
    search(&mut app, "zebra stripes");
    send(&mut app, [Message::SelectResult(0, 0)]);
    assert_eq!(app.selected_row().unwrap().path(), Some("read.md"));
    assert!(!app.opens());

    // from Search and from the Index view
    for (begin, file) in [
        (Message::IndexAgain, "two.md"),
        (Message::RunIndex, "three.md"),
    ] {
        std::fs::write(dir.join(file), "whale plankton\n").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-qm", file]);
        send(&mut app, [Message::Tab(Tab::Search), begin]);
        assert_eq!(
            app.status,
            Status::Working("indexing the repository".into())
        );
        let (of, asked) = (app.repository.clone().unwrap(), app.indexing.clone());
        let ran = work::index_repository(&of, &asked, None, &Stop::default(), &mut |_| {});
        let ran = ran.unwrap();
        assert_eq!((ran.summary.added, ran.summary.rebuilt), (1, false));
        let run = app.run;
        send(&mut app, [Message::Indexed(run, Ok(ran.clone()))]);
        assert_eq!(app.target(), Some(folder.as_path()));
        assert_eq!(app.settings.targets.len(), 1);
        assert_eq!(app.summary, Some(ran));
    }
}

#[test]
fn a_run_of_the_popup_stopped_before_it_published() {
    let Some(top) = no_tree_above("a_run_of_the_popup_stopped_before_it_published") else {
        return;
    };
    let dir = repository(top.path());
    let project = top.path().join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("animals.txt"), "zebra giraffe\n").unwrap();
    let mut app = App::new(None);
    send(
        &mut app,
        [
            Message::Open(project.clone()),
            Message::Model("fake:32".into()),
            Message::RunIndex,
        ],
    );
    let ran = work::index(&project, &app.indexing, None, &Stop::default(), &mut |_| {});
    let run = app.run;
    send(&mut app, [Message::Indexed(run, ran.clone())]);
    let said = Some(ran.unwrap());
    assert_eq!(app.summary, said);

    // what is said of the directory in use stays, and the popup says
    // that the run was stopped
    send(
        &mut app,
        [
            Message::OpenRepository,
            Message::RepositoryFrom(dir.display().to_string()),
            Message::PickedRepositoryOut(Some(top.path().join("books.aildb"))),
            Message::RunRepository,
        ],
    );
    assert_eq!(app.summary, said);
    send(&mut app, [Message::StopIndex]);
    let n = app.naming.clone().unwrap();
    let stop = app.stop.clone().unwrap();
    let ended = work::index_repository(&n.of, &n.asked, None, &stop, &mut |_| {});
    assert!(ended.as_ref().unwrap().summary.stopped);
    let run = app.run;
    send(&mut app, [Message::Indexed(run, ended)]);
    let why = "The run was stopped before it wrote anything.";
    assert_eq!(app.status, Status::Done(why.into()));
    assert!(app.naming.is_some() && !app.busy());
    send(&mut app, [Message::CloseRepository]);
    assert_eq!((app.target(), &app.summary), (Some(&*project), &said));
    assert_eq!((&app.status, app.settings.tab), (&Status::Idle, Tab::Index));

    // the same where the file is an index already, which is as it was,
    // whether it is of the source in use or of none
    let file = top.path().join("had.aildb");
    made_otherwise(&dir, &file);
    std::fs::write(dir.join("a.md"), "whale\n").unwrap();
    // files of 600 chunks each: a part of a run is one of them
    for name in ["b.txt", "c.txt", "d.txt"] {
        let lines: String = (0..12000).map(|i| format!("{name} {i}\n")).collect();
        std::fs::write(dir.join(name), lines).unwrap();
    }
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "two"]);
    let bytes = std::fs::read(&file).unwrap();
    let asked = [
        Message::OpenRepository,
        Message::RepositoryFrom(dir.display().to_string()),
        Message::PickedRepositoryOut(Some(file.clone())),
        Message::RunRepository,
    ];
    for source in [&project, &file] {
        send(&mut app, [Message::Open(source.clone())]);
        app.summary = said.clone();
        send(&mut app, asked.clone());
        send(&mut app, [Message::StopIndex]);
        let n = app.naming.clone().unwrap();
        let stop = app.stop.clone().unwrap();
        let ended = work::index_repository(&n.of, &n.asked, None, &stop, &mut |_| {});
        assert!(ended.as_ref().unwrap().nothing);
        assert!(std::fs::read(&file).unwrap() == bytes);
        let run = app.run;
        send(&mut app, [Message::Indexed(run, ended)]);
        assert_eq!(app.status, Status::Done(why.into()));
        assert!(app.naming.is_some());
        assert_eq!((app.target(), &app.summary), (Some(&**source), &said));
        send(&mut app, [Message::CloseRepository]);
    }

    // one that was stopped after a part of it was published is the
    // source in use, and says so
    send(&mut app, [Message::Open(project.clone())]);
    send(&mut app, asked);
    let n = app.naming.clone().unwrap();
    let stop = app.stop.clone().unwrap();
    let ended = work::index_repository(&n.of, &n.asked, None, &stop, &mut |p| {
        if p.files_done > 0 {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    let ran = ended.clone().unwrap();
    assert!(ran.summary.stopped && !ran.nothing, "{ran:?}");
    assert!(std::fs::read(&file).unwrap() != bytes);
    let run = app.run;
    send(&mut app, [Message::Indexed(run, ended)]);
    assert_eq!((app.target(), &app.naming), (Some(&*file), &None));
    assert_eq!(app.summary, Some(ran));
}

#[test]
fn prefixes_written_before_the_model() {
    let top = tempfile::tempdir().unwrap();
    let dir = repository(top.path());
    let file = top.path().join("books.aildb");
    let mut app = App::new(None);
    send(
        &mut app,
        [
            Message::OpenRepository,
            Message::RepositoryFrom(dir.display().to_string()),
            Message::PickedRepositoryOut(Some(file.clone())),
        ],
    );
    let prefixes = |app: &App| {
        let asked = app.naming.clone().unwrap().asked;
        (asked.document_prefix, asked.query_prefix)
    };
    send(&mut app, [Message::RepositoryDocument("text: ".into())]);
    assert_eq!(prefixes(&app), ("text: ".into(), String::new()));
    send(&mut app, [Message::RepositoryQuery("ask: ".into())]);
    assert_eq!(prefixes(&app), ("text: ".into(), "ask: ".into()));
    send(&mut app, [Message::RepositoryModel("fake:32".into())]);
    assert_eq!(prefixes(&app), ("text: ".into(), "ask: ".into()));
    run(&mut app).unwrap();
    let made = made_with(&file);
    assert_eq!(
        (made.document_prefix, made.query_prefix),
        ("text: ".into(), "ask: ".into())
    );
}

#[test]
fn a_record_opens_a_file_as_the_index_it_was_found_in_says() {
    let name = "a_record_opens_a_file_as_the_index_it_was_found_in_says";
    let Some(top) = no_tree_above(name) else {
        return;
    };
    let dir = repository(top.path());
    let of_repository = top.path().join("books.aildb");
    made_otherwise(&dir, &of_repository);
    let folder = top.path().join("folder");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("read.md"), "hammer wrench\n").unwrap();
    indexed(&folder);
    let index = work::file_of(&folder);
    let of_folder = top.path().join("folder.aildb");
    std::fs::rename(&index, &of_folder).unwrap();
    let found = |app: &mut App, words: &str| {
        search(app, words);
        send(app, [Message::SelectResult(app.turns.len() - 1, 0)]);
        assert_eq!(app.selected_row().unwrap().path(), Some("read.md"));
    };

    // the index of the directory, and one of a repository that took its
    // place while the directory was open
    std::fs::copy(&of_folder, &index).unwrap();
    let mut app = App::new(None);
    send(&mut app, [Message::Open(folder.clone())]);
    found(&mut app, "hammer wrench");
    assert!(app.opens(), "the file of a directory is its own");
    std::fs::remove_file(&index).unwrap();
    std::fs::copy(&of_repository, &index).unwrap();
    found(&mut app, "zebra stripes");
    assert!(!app.opens());
    // the record that was found before is still of the directory
    send(&mut app, [Message::SelectResult(0, 0)]);
    assert!(app.opens());

    // and the other way, with the records kept while another source is
    // in use
    send(&mut app, [Message::SelectResult(1, 0)]);
    send(&mut app, [Message::Open(of_repository.clone())]);
    std::fs::remove_file(&index).unwrap();
    std::fs::copy(&of_folder, &index).unwrap();
    send(&mut app, [Message::Open(folder.clone())]);
    assert!(app.repository_of.is_none());
    assert_eq!(app.active_turn, Some(1));
    assert!(!app.opens());
    // the message does nothing: with the file away, one that tried to
    // open it would say that it is not there
    let (local, aside) = (folder.join("read.md"), top.path().join("aside.md"));
    std::fs::rename(&local, &aside).unwrap();
    send(&mut app, [Message::OpenFile]);
    assert_eq!(app.status, Status::Idle);
    std::fs::rename(&aside, &local).unwrap();
    found(&mut app, "hammer wrench");
    assert!(app.opens());
}

/// What the index at `file` was made with.
fn made_with(file: &Path) -> Indexing {
    let (made, origin) = Indexing::of(file, None, None);
    assert_eq!(origin, Origin::Index);
    made
}

/// The index of the repository `dir` at `file` made with other settings
/// than a new one is offered.
fn made_otherwise(dir: &Path, file: &Path) {
    let asked = Indexing {
        model: "fake:32".into(),
        query_prefix: "mine: ".into(),
        lines: "20".into(),
        bytes: "900".into(),
        store: false,
        groups: false,
        integers: true,
        ..Default::default()
    };
    let of = Repository {
        from: dir.display().to_string(),
        out: file.to_path_buf(),
    };
    work::index_repository(&of, &asked, None, &Stop::default(), &mut |_| {}).unwrap();
}

#[test]
fn an_index_that_is_named_again_keeps_what_it_was_made_with() {
    let top = tempfile::tempdir().unwrap();
    let dir = repository(top.path());
    let file = top.path().join("kept.aildb");
    made_otherwise(&dir, &file);
    let had = made_with(&file);
    assert!(!had.store && !had.groups && had.integers);

    // whether a model is offered for a new index or none is
    for offered in [None, Some("fake:16")] {
        let mut app = App::new(None);
        app.settings.model = offered.map(|m| Model {
            file: m.into(),
            query_prefix: "theirs: ".into(),
            ..Default::default()
        });
        send(
            &mut app,
            [
                Message::OpenRepository,
                Message::RepositoryFrom(dir.display().to_string()),
                Message::PickedRepositoryOut(Some(file.clone())),
            ],
        );
        let n = app.naming.as_ref().unwrap();
        assert_eq!((&n.asked, &n.origin), (&had, &Origin::Index));
        let same = run(&mut app).unwrap().summary;
        assert!(!same.rebuilt && same.embedded == 0, "{same:?}");
        assert_eq!(made_with(&file), had);
    }

    // a later commit has its new file alone embedded
    std::fs::write(dir.join("whales.md"), "whale plankton\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "two"]);
    let mut app = App::new(None);
    let asked = [
        Message::OpenRepository,
        Message::RepositoryFrom(dir.display().to_string()),
        Message::RepositoryOut(file.display().to_string()),
    ];
    send(&mut app, asked.clone());
    let later = run(&mut app).unwrap().summary;
    assert_eq!((later.rebuilt, later.added, later.embedded), (false, 1, 1));
    assert_eq!(made_with(&file), had);

    // another model is asked for by its name, and the rest stays. One
    // that was written and taken away is not asked for
    send(&mut app, asked);
    send(&mut app, [Message::RepositoryModel(" ".into())]);
    assert!(!run(&mut app).unwrap().summary.rebuilt);
    send(
        &mut app,
        [
            Message::OpenRepository,
            Message::RepositoryFrom(dir.display().to_string()),
            Message::RepositoryModel("fake:16".into()),
            Message::RepositoryOut(file.display().to_string()),
        ],
    );
    assert!(run(&mut app).unwrap().summary.rebuilt);
    let other = Indexing {
        model: "fake:16".into(),
        query_prefix: String::new(),
        ..had
    };
    assert_eq!(made_with(&file), other);
}

/// On Unix alone, where a name may end with a space and be no text.
#[cfg(target_os = "linux")]
#[test]
fn a_file_is_refreshed_by_the_name_it_has() {
    use std::os::unix::ffi::OsStrExt;
    let top = tempfile::tempdir().unwrap();
    let dir = repository(top.path());
    // the repository has a name that ends with a space too
    let spaced = top.path().join("books ");
    std::fs::rename(&dir, &spaced).unwrap();
    let trimmed = top.path().join("custom.aildb");
    made_otherwise(&spaced, &trimmed);
    for (n, name) in [&b"custom.aildb "[..], &b"custom\xff.aildb"[..]]
        .into_iter()
        .enumerate()
    {
        let file = top.path().join(std::ffi::OsStr::from_bytes(name));
        std::fs::copy(&trimmed, &file).unwrap();
        for (again, popup) in [false, true].into_iter().enumerate() {
            let other = std::fs::read(&trimmed).unwrap();
            let commit = work::taken(&file).repository.unwrap().commit;
            std::fs::write(spaced.join(format!("{n}{again}.md")), "whale\n").unwrap();
            git(&spaced, &["add", "."]);
            git(&spaced, &["commit", "-qm", "more"]);
            let mut app = App::new(None);
            if popup {
                send(
                    &mut app,
                    [
                        Message::OpenRepository,
                        Message::RepositoryFrom(spaced.display().to_string()),
                        Message::PickedRepositoryOut(Some(file.clone())),
                    ],
                );
                let offered = &app.naming.as_ref().unwrap().asked;
                assert_eq!(offered, &made_with(&trimmed));
            } else {
                send(&mut app, [Message::Open(file.clone())]);
            }
            let ran = run(&mut app).unwrap();
            assert!(!ran.summary.rebuilt && ran.summary.added >= 1);
            assert_eq!(app.target(), Some(file.as_path()));
            assert_ne!(work::taken(&file).repository.unwrap().commit, commit);
            assert!(std::fs::read(&trimmed).unwrap() == other, "another index");
        }
    }
}

#[test]
fn a_model_in_the_popup_has_its_own_projector_and_prefixes() {
    let top = tempfile::tempdir().unwrap();
    let dir = repository(top.path());
    let projector = top.path().join("projector.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let mut app = App::new(None);
    app.settings.model = Some(Model {
        file: "fake:32".into(),
        document_prefix: "passage: ".into(),
        query_prefix: "question: ".into(),
        projector: projector.display().to_string(),
        ..Default::default()
    });
    let parts = |app: &App| {
        let asked = app.naming.clone().unwrap().asked;
        [asked.projector, asked.document_prefix, asked.query_prefix]
    };
    let offered = [
        projector.display().to_string(),
        "passage: ".to_string(),
        "question: ".to_string(),
    ];
    send(
        &mut app,
        [
            Message::OpenRepository,
            Message::RepositoryFrom(dir.display().to_string()),
        ],
    );
    assert_eq!(parts(&app), offered);

    // another one, typed or picked, has what is written for it, and the
    // one that is offered what it came with
    let other = ["", "text: ", "ask: "].map(String::from);
    send(&mut app, [Message::RepositoryModel("fake:16".into())]);
    assert_eq!(parts(&app), ["", "", ""]);
    send(
        &mut app,
        [
            Message::RepositoryDocument("text: ".into()),
            Message::RepositoryQuery("ask: ".into()),
        ],
    );
    assert_eq!(parts(&app), other);
    send(
        &mut app,
        [Message::PickedRepositoryModel(Some("fake:32".into()))],
    );
    assert!(!app.naming.as_ref().unwrap().other_model());
    assert_eq!(parts(&app), offered);
    send(
        &mut app,
        [Message::PickedRepositoryModel(Some("fake:16".into()))],
    );
    assert_eq!(parts(&app), other);

    // and the index is made with just that
    for (model, file, has) in [
        ("fake:16", "text.aildb", &other),
        ("fake:32", "offered.aildb", &offered),
    ] {
        let out = top.path().join(file);
        send(
            &mut app,
            [
                Message::OpenRepository,
                Message::RepositoryFrom(dir.display().to_string()),
                Message::PickedRepositoryOut(Some(out.clone())),
                Message::RepositoryModel(model.into()),
                Message::RepositoryDocument("text: ".into()),
                Message::RepositoryQuery("ask: ".into()),
            ],
        );
        run(&mut app).unwrap();
        let made = made_with(&out);
        assert_eq!(made.model, model);
        assert_eq!(
            [made.projector, made.document_prefix, made.query_prefix],
            *has
        );
    }
}

#[test]
fn a_repository_whose_file_is_not_named() {
    let top = tempfile::tempdir().unwrap();
    let name = "a_repository_whose_file_is_not_named";
    // each system names the directory by one of these
    let data = ["XDG_DATA_HOME", "HOME", "LOCALAPPDATA"].map(|v| (v, top.path()));
    if !alone(name, &data) {
        return;
    }
    let data = PathBuf::from(std::env::var_os("XDG_DATA_HOME").unwrap());
    let dir = repository(top.path());
    let mut app = App::new(None);
    let asked = [
        Message::OpenRepository,
        Message::RepositoryFrom(dir.display().to_string()),
    ];
    send(&mut app, asked.clone());
    send(&mut app, [Message::RepositoryModel("fake:32".into())]);
    let (_, file) = run(&mut app).unwrap().repository.unwrap();
    let below = match std::env::consts::OS {
        "windows" => "Programs/aildb/repositories/books.aildb",
        "macos" => "Library/Application Support/aildb/repositories/books.aildb",
        _ => "aildb/repositories/books.aildb",
    };
    assert_eq!(file, data.join(below));
    assert_eq!(app.target(), Some(file.as_path()));

    // the address alone finds the same file again, and what it has
    made_otherwise(&dir, &file);
    let had = made_with(&file);
    let mut app = App::new(None);
    send(&mut app, asked);
    assert_eq!(app.naming.as_ref().unwrap().asked, had);
    let again = run(&mut app).unwrap().summary;
    assert!(!again.rebuilt && again.embedded == 0, "{again:?}");
    assert_eq!(made_with(&file), had);
}

#[test]
fn what_opens_a_repository_is_not_kept() {
    let top = tempfile::tempdir().unwrap();
    let settings = top.path().join("gui.json");
    let mut app = App::new(Some(settings.clone()));
    send(
        &mut app,
        [
            Message::OpenRepository,
            Message::RepositoryFrom("https://me:secret@localhost:1/books.git".into()),
            Message::RepositoryOut(top.path().join("b.aildb").display().to_string()),
            Message::RepositoryModel("fake:32".into()),
        ],
    );
    assert_eq!(app.naming.as_ref().unwrap().of.file_name(), "books.aildb");
    let why = run(&mut app).unwrap_err();
    assert!(!why.contains("secret"), "{why}");
    assert!(!format!("{:?}", app.status).contains("secret"));
    send(&mut app, [Message::Light(true)]);
    let kept = std::fs::read_to_string(settings).unwrap();
    assert!(!kept.contains("secret"), "{kept}");
}

#[test]
fn the_name_a_file_is_offered() {
    for (from, name) in [
        ("https://github.com/nighttware/aildb", "aildb.aildb"),
        ("https://github.com/nighttware/aildb.git/", "aildb.aildb"),
        ("git@github.com:nighttware/aildb.git", "aildb.aildb"),
        ("host:books", "books.aildb"),
        (r"C:\work\books", "books.aildb"),
        ("/work/books/.git", "books.aildb"),
        ("file:///work/books", "books.aildb"),
        ("https://me:secret@example.org/books.git", "books.aildb"),
        // what opens an address is in no name, whole or as it is typed
        ("https://me:secret@example.org/", "repository.aildb"),
        ("https://me:secret@example.org", "repository.aildb"),
        ("https://secret@example.org/", "repository.aildb"),
        ("https://secret@example.org", "repository.aildb"),
        ("https://me:secret", "repository.aildb"),
        ("https://example.org/?token=secret", "repository.aildb"),
        ("https://me:half/secret@example.org/", "repository.aildb"),
        ("me:secret@example.org", "repository.aildb"),
        ("ssh://me:secret@example.org/", "repository.aildb"),
        ("", "repository.aildb"),
    ] {
        let of = Repository {
            from: from.into(),
            out: PathBuf::new(),
        };
        assert_eq!(of.file_name(), name, "{from}");
    }

    // a directory of the disk may have any name
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("books@home");
    std::fs::create_dir(&dir).unwrap();
    let of = Repository {
        from: dir.display().to_string(),
        out: PathBuf::new(),
    };
    assert_eq!(of.file_name(), "books@home.aildb");

    // and the popup offers no file with what opens an address in it
    let mut app = App::new(None);
    let from = "https://me:secret@example.org/";
    send(&mut app, [Message::OpenRepository]);
    for end in from.char_indices().map(|(at, c)| at + c.len_utf8()) {
        send(&mut app, [Message::RepositoryFrom(from[..end].into())]);
        let out = app.naming.as_ref().unwrap().of.out.clone();
        if end > "https://".len() {
            assert_eq!(out.file_name().unwrap(), "repository.aildb");
        }
    }
}

#[test]
fn an_index_moved_from_its_directory_is_asked_in_words() {
    let Some(top) = no_tree_above("an_index_moved_from_its_directory_is_asked_in_words") else {
        return;
    };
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
    assert!(app.in_words && app.repository.is_none());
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

#[test]
fn a_prefix_that_begins_with_a_hyphen_given_to_a_client() {
    let top = tempfile::tempdir().unwrap();
    let dir = repository(top.path());
    let file = top.path().join("books.aildb");
    let asked = Indexing {
        model: "fake:32".into(),
        query_prefix: r"--- The question:\n".into(),
        ..Default::default()
    };
    let of = Repository {
        from: dir.display().to_string(),
        out: file.to_path_buf(),
    };
    work::index_repository(&of, &asked, None, &Stop::default(), &mut |_| {}).unwrap();

    let whole = "--query-prefix=--- The question:\n";
    let args = work::served(&file);
    assert_eq!(args[3..], ["-m", "fake:32", whole]);
    let lines = work::export(&file, Path::new("aildb"));
    assert!(
        lines[0].1.ends_with(&format!(" '{whole}'")),
        "{}",
        lines[0].1
    );
    let toml = r#", "--query-prefix=--- The question:\n"]"#;
    assert!(lines[1].1.ends_with(toml), "{}", lines[1].1);
    let json: serde_json::Value = serde_json::from_str(&lines[2].1).unwrap();
    assert_eq!(json["mcpServers"]["aildb"]["args"][5], whole);
}

#[test]
fn the_lines_of_mcp_are_read_once_for_an_index() {
    let top = tempfile::tempdir().unwrap();
    let dir = repository(top.path());
    let file = top.path().join("books.aildb");
    made_otherwise(&dir, &file);
    let mut app = App::new(None);
    send(
        &mut app,
        [Message::Open(file.clone()), Message::Tab(Tab::Mcp)],
    );
    let first = app.exports();
    assert!(first[1].1.contains("--query-prefix=mine: "));
    send(&mut app, [Message::Copy(0)]);
    assert_eq!(app.copied, Some(0));

    // the file is not read to draw them or to copy one: they are the
    // same with no index there
    let aside = top.path().join("aside");
    std::fs::rename(&file, &aside).unwrap();
    for _ in 0..3 {
        drop(app.view());
    }
    send(&mut app, [Message::Copy(1)]);
    assert_eq!((app.exports(), app.copied), (first.clone(), Some(1)));
    std::fs::rename(&aside, &file).unwrap();

    // a run that changes the prefix changes them, and none of these was
    // copied
    send(&mut app, [Message::QueryPrefix("other: ".into())]);
    assert_eq!(app.exports(), first);
    run(&mut app).unwrap();
    assert!(app.exports()[1].1.contains("--query-prefix=other: "));
    assert_eq!(app.copied, None);

    // and what another program wrote is read as the view is opened
    std::fs::remove_file(&file).unwrap();
    made_otherwise(&dir, &file);
    send(&mut app, [Message::Tab(Tab::Mcp)]);
    assert_eq!(app.exports(), first);
}

#[test]
fn the_browser_reads_again_after_a_run_it_was_opened_in() {
    let top = tempfile::tempdir().unwrap();
    let dir = repository(top.path());
    let file = top.path().join("books.aildb");
    made_otherwise(&dir, &file);
    for loaded in [true, false] {
        let mut app = App::new(None);
        send(&mut app, [Message::Open(file.clone())]);
        if loaded {
            browse(&mut app);
            send(&mut app, [Message::SelectRecord(1)]);
        }
        let chosen = |app: &App| app.record.map(|i| app.browsed.records[i].name.clone());
        let was = chosen(&app);
        assert_eq!(was.is_some(), loaded);
        send(&mut app, [Message::IndexAgain, Message::Tab(Tab::Browser)]);
        let (of, asked) = (app.repository.clone().unwrap(), app.indexing.clone());
        let done = work::index_repository(&of, &asked, None, &Stop::default(), &mut |_| {});
        let run = app.run;
        send(&mut app, [Message::Indexed(run, done)]);
        // it reads by itself, and has the record that was chosen
        assert!(app.busy(), "{:?}", app.status);
        let opened = app.opened;
        send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
        assert_eq!(app.browsed.records.len(), 2);
        assert!(!app.browsed.report.is_empty() && !app.busy());
        assert!(!loaded || chosen(&app) == was);
    }
}

#[test]
fn the_browser_reads_the_index_that_is_there_after_a_run_that_failed() {
    let top = tempfile::tempdir().unwrap();
    let dir = repository(top.path());
    let file = top.path().join("books.aildb");
    made_otherwise(&dir, &file);
    std::fs::rename(&dir, top.path().join("moved")).unwrap();
    for loaded in [true, false] {
        let mut app = App::new(None);
        send(&mut app, [Message::Open(file.clone())]);
        if loaded {
            browse(&mut app);
            send(&mut app, [Message::SelectRecord(1)]);
        }
        send(&mut app, [Message::IndexAgain, Message::Tab(Tab::Browser)]);
        let (of, asked) = (app.repository.clone().unwrap(), app.indexing.clone());
        let done = work::index_repository(&of, &asked, None, &Stop::default(), &mut |_| {});
        let why = Status::Failed(done.clone().unwrap_err());
        let run = app.run;
        send(&mut app, [Message::Indexed(run, done)]);
        // it reads by itself, and the Index view still says what failed
        assert!(app.busy(), "{:?}", app.status);
        let opened = app.opened;
        send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
        assert_eq!(app.browsed.records.len(), 2);
        assert_eq!(app.record, Some(usize::from(loaded)));
        assert!(matches!(app.shown_status(), Status::Done(_)));
        send(&mut app, [Message::Tab(Tab::Index)]);
        assert_eq!(app.shown_status(), &why);

        // also after the popup was opened, which says nothing of it,
        // and put away
        send(&mut app, [Message::OpenRepository]);
        assert_eq!(app.status, Status::Idle);
        send(&mut app, [Message::CloseRepository]);
        assert_eq!(app.shown_status(), &why);

        // until another run begins, or another source is opened
        send(&mut app, [Message::Tab(Tab::Browser), Message::RunIndex]);
        let run = app.run;
        send(&mut app, [Message::Indexed(run, Err("again".into()))]);
        let opened = app.opened;
        send(
            &mut app,
            [
                Message::Browsed(opened, work::browse(&file)),
                Message::Tab(Tab::Index),
            ],
        );
        assert_eq!(app.shown_status(), &Status::Failed("again".into()));
        send(&mut app, [Message::Remove(file.clone())]);
        assert_eq!(app.shown_status(), &Status::Idle);
    }
}

/// The files below `dir`, each with its bytes, but for those of an
/// index.
fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut all = Vec::new();
    for name in ["animals.txt", "table.csv"] {
        all.push((name.to_string(), std::fs::read(dir.join(name)).unwrap()));
    }
    all
}

#[test]
fn files_restored_and_an_index_compacted_and_compressed() {
    let Some(top) = no_tree_above("files_restored_and_an_index_compacted_and_compressed") else {
        return;
    };
    let dir = top.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    let lines: String = (0..4000).map(|i| format!("zebra,{i},stripes\n")).collect();
    std::fs::write(dir.join("animals.txt"), "zebra giraffe elephant\n").unwrap();
    std::fs::write(dir.join("table.csv"), lines).unwrap();
    std::fs::write(dir.join("empty.txt"), "").unwrap();
    indexed(&dir);
    let mut app = App::new(None);
    send(&mut app, [Message::Open(dir.clone())]);
    browse(&mut app);
    // a new index has its files compressed, and is not offered it
    assert_eq!((app.browsed.kept, app.browsed.plain), (2, false));
    assert!(
        report(&app, "Version of the format")
            .unwrap()
            .starts_with('2')
    );
    let kept = report(&app, "Files kept").unwrap();
    assert!(kept.starts_with("2, ") && kept.contains(" in "), "{kept}");

    // restored to a new directory, with what the index has no bytes of
    let to = top.path().join("back");
    send(&mut app, [Message::PickedRestore(Some(to.clone()))]);
    assert!(app.busy());
    let done = work::restore(&work::file_of(&dir), &to);
    let opened = app.opened;
    send(&mut app, [Message::Tended(opened, false, done)]);
    assert!(matches!(app.status, Status::Done(_)), "{:?}", app.status);
    let tended = app.tended.clone().unwrap();
    assert!(tended.said.starts_with("2 files, "), "{}", tended.said);
    assert_eq!(tended.missing.len(), 1);
    assert!(tended.missing[0].starts_with("empty.txt: "));
    assert_eq!(files(&to), files(&dir));
    // and to no directory that has anything in it
    let why = work::restore(&work::file_of(&dir), &to).unwrap_err();
    assert!(why.contains("status 2"), "{why}");

    // compacted: the browser reads the index that is there now
    let seen = app.index_seen();
    send(&mut app, [Message::Compact(false)]);
    let done = work::compact(&work::file_of(&dir), false);
    send(&mut app, [Message::Tended(opened, true, done)]);
    assert!(app.index_seen() > seen && app.browsed.report.is_empty());
    assert!(app.busy(), "the browser reads the file again");
    assert!(app.tended.as_ref().unwrap().said.contains("written again"));

    // what was done to a file is not said of a source opened since
    send(&mut app, [Message::Open(to)]);
    assert_eq!(app.tended, None);
    send(
        &mut app,
        [Message::Tended(opened, true, Err("late".into()))],
    );
    assert!(!matches!(app.status, Status::Failed(_)));
}

#[test]
fn a_source_removed_while_its_file_is_tended() {
    let Some(top) = no_tree_above("a_source_removed_while_its_file_is_tended") else {
        return;
    };
    let dir = top.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("animals.txt"), "zebra giraffe elephant\n").unwrap();
    indexed(&dir);
    for (begin, wrote) in [
        (Message::Compact(false), true),
        (Message::Compact(true), true),
        (Message::PickedRestore(Some(top.path().join("to"))), false),
    ] {
        for done in [
            Ok(work::Tended::default()),
            Err("it ended badly".to_string()),
        ] {
            let mut app = App::new(None);
            send(&mut app, [Message::Open(dir.clone())]);
            browse(&mut app);
            let of = app.opened;
            send(&mut app, [begin.clone()]);
            assert!(app.busy());
            send(&mut app, [Message::Remove(dir.clone())]);
            assert_eq!((app.target(), &app.status), (None, &Status::Idle));
            // the window is free for a repository at once
            send(&mut app, [Message::OpenRepository]);
            assert!(app.naming.is_some());
            send(&mut app, [Message::CloseRepository]);

            // what ends late is of no job that began since
            send(&mut app, [Message::Open(dir.clone()), Message::Browse]);
            let working = app.status.clone();
            assert!(app.busy());
            send(&mut app, [Message::Tended(of, wrote, done)]);
            assert_eq!((&app.status, &app.tended), (&working, &None));
            let page = work::browse(&work::file_of(&dir));
            let opened = app.opened;
            send(&mut app, [Message::Browsed(opened, page)]);
            assert!(matches!(app.status, Status::Done(_)), "{:?}", app.status);
        }
    }
}

/// An index of version 1, which an aildb before 0.5.0 wrote: one that
/// was begun with no files to keep stays of it once it keeps them.
fn plain(top: &Path) -> PathBuf {
    let dir = top.join("old");
    std::fs::create_dir(&dir).unwrap();
    let lines: String = (0..4000).map(|i| format!("zebra,{i},stripes\n")).collect();
    std::fs::write(dir.join("table.csv"), lines).unwrap();
    let without = Indexing {
        model: "fake:32".into(),
        store: false,
        ..Indexing::of(&dir, None, None).0
    };
    let run = |asked: &Indexing| work::index(&dir, asked, None, &Stop::default(), &mut |_| {});
    run(&without).unwrap();
    run(&Indexing {
        store: true,
        ..without
    })
    .unwrap();
    dir
}

#[test]
fn an_older_index_is_compressed_once_it_is_confirmed() {
    let Some(top) = no_tree_above("an_older_index_is_compressed_once_it_is_confirmed") else {
        return;
    };
    let dir = plain(top.path());
    let file = work::file_of(&dir);
    let mut settings = Settings::default();
    settings.open(&dir);
    let at = top.path().join("gui.json");
    settings.save(&at).unwrap();
    let mut app = App::new(Some(at));
    browse(&mut app);
    assert_eq!((app.browsed.kept, app.browsed.plain), (1, true));
    send(&mut app, [Message::AskCompress(true)]);
    assert!(app.ask_compress && !app.busy());
    send(&mut app, [Message::AskCompress(false)]);
    assert!(!app.ask_compress);

    let before = std::fs::metadata(&file).unwrap().len();
    send(
        &mut app,
        [Message::AskCompress(true), Message::Compact(true)],
    );
    assert!(!app.ask_compress && app.busy());
    let done = work::compact(&file, true);
    let opened = app.opened;
    send(&mut app, [Message::Tended(opened, true, done)]);
    let page = work::browse(&file).unwrap();
    assert!(!page.plain && page.kept == 1);
    assert!(std::fs::metadata(&file).unwrap().len() < before);
}
