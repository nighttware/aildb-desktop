//! The window of the installer drawn without a display, by the
//! simulator of iced: the widgets are found by their text or ID and
//! clicked, and the messages they give are what the state is changed
//! by.
//!
//! With `AILDB_GUI_SHOTS=DIRECTORY` in the environment each step is
//! also written there as a PNG file, for a person to look at.
#![cfg(all(feature = "window", target_os = "linux"))]

mod common;

use std::fs;
use std::path::Path;

use aildb_installer::detect::{Card, Device, Found};
use aildb_installer::fetch::Remote;
use aildb_installer::install::Said;
use aildb_installer::model::{self, Offered};
use aildb_installer::payload::Payload;
use aildb_installer::system::{self, Env};
use aildb_installer::wizard::{Chosen, Kind, Message, Other, Setup, Step, WINDOW, Wizard};
use common::{CARD, CLIENT, PROCESSOR, aildb, payload_of};
use iced_test::{Simulator, selector};

fn sim(w: &Wizard) -> Simulator<'_, Message> {
    Simulator::with_size(aildb_desktop::theme::settings(), WINDOW, w.view())
}

/// What the user does to the window as it is drawn now, and the
/// messages that came of it given to the state.
fn act(w: &mut Wizard, what: impl FnOnce(&mut Simulator<'_, Message>)) -> Vec<Message> {
    let mut ui = sim(w);
    what(&mut ui);
    let messages: Vec<Message> = ui.into_messages().collect();
    for m in &messages {
        drop(w.update(m.clone()));
    }
    messages
}

/// The step as it is now, drawn, and where pictures are kept
/// (`AILDB_GUI_SHOTS`) written in both palettes: under `name` in the
/// one the window has, and under `name-light` or `name-dark` in the
/// other, as the window of aildb-desktop has its views.
fn shot(w: &mut Wizard, name: &str) {
    draw(w, name);
    if std::env::var_os("AILDB_GUI_SHOTS").is_some() {
        let other = if w.light { "dark" } else { "light" };
        w.light = !w.light;
        draw(w, &format!("{name}-{other}"));
        w.light = !w.light;
    }
}

fn draw(w: &Wizard, name: &str) {
    let mut ui = sim(w);
    // the step is drawn whole, whether or not it is kept
    let snapshot = ui.snapshot(&w.theme()).unwrap();
    if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
        // the file gets the name of the renderer after its own, and
        // one that is there is compared with and not written
        for old in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let file = old.file_name().to_string_lossy().into_owned();
            if file.starts_with(&format!("{name}-")) && file.ends_with(".png") {
                let _ = fs::remove_file(old.path());
            }
        }
        snapshot.matches_image(Path::new(&dir).join(name)).unwrap();
    }
}

fn setup(top: &Path) -> Setup {
    let home = top.join("home");
    fs::create_dir_all(home.join(".local/bin")).unwrap();
    let kept = |name: &str, lines: &[&str]| {
        let path = top.join(name);
        fs::write(&path, payload_of(&aildb(lines))).unwrap();
        Payload::File(path)
    };
    let path = home.join(".local/bin");
    for client in ["claude", "codex"] {
        fs::write(path.join(client), CLIENT).unwrap();
    }
    let env = Env::of(&[("HOME", home.as_path()), ("PATH", path.as_path())]);
    Setup {
        settings: system::settings(&env),
        env,
        payloads: vec![
            ("cpu".to_string(), kept("cpu.tar.gz", &[PROCESSOR])),
            (
                "vulkan".to_string(),
                kept("vulkan.tar.gz", &[PROCESSOR, CARD]),
            ),
        ],
        cuda: Some(Remote {
            url: "http://127.0.0.1:1/cuda".to_string(),
            sha256: "0".repeat(64),
            bytes: 729_000_000,
        }),
        model: Offered {
            remote: Remote {
                url: "http://127.0.0.1:1/model".to_string(),
                sha256: "0".repeat(64),
                bytes: 84_106_624,
            },
            ..model::nomic()
        },
        card_model: Offered {
            remote: Remote {
                url: "http://127.0.0.1:1/card-model".to_string(),
                sha256: "0".repeat(64),
                bytes: 639_150_592,
            },
            ..model::qwen3()
        },
        // the sizes are those of the files that are offered
        speech_model: aildb_installer::model::speech(),
        speech_card_model: aildb_installer::model::speech_card(),
        picture_model: Offered {
            remote: Remote {
                url: "http://127.0.0.1:1/picture-model".to_string(),
                ..model::picture_remote()
            },
            projector: Some((
                model::PICTURE_PROJECTOR.to_string(),
                Remote {
                    url: "http://127.0.0.1:1/projector".to_string(),
                    ..model::picture_projector_remote()
                },
            )),
            ..model::pictures()
        },
        uninstaller: None,
        dir: None,
    }
}

#[test]
fn the_steps_clicked_through() {
    let top = tempfile::tempdir().unwrap();
    let home = top.path().join("home");
    let mut w = Wizard::new(setup(top.path()), false);
    shot(&mut w, "installer-welcome");
    let sent = act(&mut w, |ui| {
        ui.click(selector::id("theme")).unwrap();
    });
    assert!(matches!(sent[..], [Message::Theme]));
    assert!(w.light);
    shot(&mut w, "installer-welcome-light");
    drop(w.update(Message::Theme));

    act(&mut w, |ui| {
        ui.click("Begin").unwrap();
    });
    assert_eq!(w.step, Step::Licences);
    shot(&mut w, "installer-licences");
    // without the agreement the button gives no message
    let sent = act(&mut w, |ui| {
        ui.click("Next").unwrap();
    });
    assert!(sent.is_empty());
    assert_eq!(w.step, Step::Licences);
    // a licence of the list is shown by a click on it
    act(&mut w, |ui| {
        ui.click("llama.cpp, the embedding engine").unwrap();
    });
    assert_eq!(w.shown, 1);
    shot(&mut w, "installer-licences-llama");
    let sent = act(&mut w, |ui| {
        ui.click("I have read and agree to these licences").unwrap();
    });
    assert!(matches!(sent[..], [Message::Agree(true)]));
    act(&mut w, |ui| {
        ui.click("Next").unwrap();
    });
    assert_eq!(w.step, Step::Card);
    shot(&mut w, "installer-card-looking");

    // a machine with a card of NVIDIA, which Vulkan lists too
    let found = Found {
        offered: Vec::new(),
        vulkan: Some(Ok(vec![Device {
            name: "Vulkan0".to_string(),
            kind: "gpu".to_string(),
            description: "NVIDIA GeForce RTX 3050 Laptop GPU".to_string(),
            memory: 4 << 30,
        }])),
        nvidia: vec![Card {
            name: "NVIDIA GeForce RTX 3050 Laptop GPU".to_string(),
            memory: 4 << 30,
        }],
    };
    drop(w.update(Message::Found(Ok(found))));
    assert_eq!(w.variant, "cuda");
    shot(&mut w, "installer-card-cuda");
    // the box of its text takes the room of the step, and what is
    // under it is seen without a scroll
    let agree = sim(&w)
        .find("I have read and agree to the licence of NVIDIA for these libraries")
        .unwrap();
    // but for the rounding of the sums
    let seen = agree.visible_bounds().unwrap();
    assert!((seen.height - agree.bounds().height).abs() < 0.01);
    // the licence of NVIDIA is asked for where its variant is chosen
    let sent = act(&mut w, |ui| {
        ui.click("Next").unwrap();
    });
    assert!(sent.is_empty());
    act(&mut w, |ui| {
        ui.click(selector::id("variant-vulkan")).unwrap();
    });
    assert_eq!(w.variant, "vulkan");
    shot(&mut w, "installer-card-vulkan");
    act(&mut w, |ui| {
        ui.click("Next").unwrap();
    });
    assert_eq!(w.step, Step::Models);

    // the model is asked for as what will be indexed: texts and
    // documents always, and pictures as a question that nothing
    // answers at first. What either answer fetches is said, and why
    // the button gives nothing
    assert_eq!(w.chosen(), None);
    shot(&mut w, "installer-models");
    let sent = act(&mut w, |ui| {
        ui.find("What will you index?").unwrap();
        ui.find("Texts and documents").unwrap();
        ui.find("text, PDF, Excel and Word").unwrap();
        ui.find("Pictures and videos").unwrap();
        ui.find("PNG, JPEG, MP4, MOV, MKV and WebM").unwrap();
        ui.find(
            "Without pictures and videos: Qwen3-Embedding-0.6B, about 0.6 GB. With them: \
             Qwen3-VL-Embedding-2B, about 1.9 GB, in two files.",
        )
        .unwrap();
        ui.find("Say whether you will index pictures and videos, or take another model.")
            .unwrap();
        assert!(ui.find("I agree to the licence of the model").is_err());
        ui.click("Next").unwrap();
    });
    assert!(sent.is_empty());

    // what is taken in the place of an answer, and the way back
    let sent = act(&mut w, |ui| {
        ui.click("fetch no model now").unwrap();
    });
    assert!(matches!(sent[..], [Message::Other(Some(Other::Nothing))]));
    shot(&mut w, "installer-models-no-model");
    // the question is put aside: its buttons give nothing
    let sent = act(&mut w, |ui| {
        ui.click(selector::id("pictures-yes")).unwrap();
    });
    assert!(sent.is_empty());
    act(&mut w, |ui| {
        ui.click("use a model file that is on this disk").unwrap();
    });
    assert_eq!(w.chosen(), Some(Chosen::File));
    act(&mut w, |ui| {
        ui.find("Name the model file.").unwrap();
        ui.click("/path/to/model.gguf").unwrap();
        ui.typewrite("/models/m.gguf");
    });
    assert_eq!(w.model_file, "/models/m.gguf");
    shot(&mut w, "installer-models-file");
    let sent = act(&mut w, |ui| {
        ui.click("back to the question").unwrap();
    });
    assert!(matches!(sent[..], [Message::Other(None)]));
    assert_eq!(w.chosen(), None);

    // the line of speech has its own answer, and says what a yes
    // fetches until it has one
    let sent = act(&mut w, |ui| {
        ui.find("Speech").unwrap();
        ui.find("what is said in WAV, MP3, FLAC, M4A, Ogg and in videos")
            .unwrap();
        ui.find("With speech: Whisper large-v3-turbo, about 0.6 GB.")
            .unwrap();
        ui.click(selector::id("speech-yes")).unwrap();
    });
    assert!(matches!(sent[..], [Message::Answer(Kind::Speech, true)]));
    // yes: what is fetched, its agreement and its note
    shot(&mut w, "installer-models-speech");
    let sent = act(&mut w, |ui| {
        ui.find("Download: Whisper large-v3-turbo, about 0.6 GB.")
            .unwrap();
        ui.click("I agree to the licence of the model of speech")
            .unwrap();
    });
    assert!(matches!(sent[..], [Message::AgreeSpeech(true)]));
    assert!(w.agreed.speech && w.speech_note().contains("MIT License"));
    // with the model of pictures too, the step at its longest: the
    // two agreements and the two notes
    act(&mut w, |ui| {
        ui.click(selector::id("pictures-yes")).unwrap();
    });
    shot(&mut w, "installer-models-both");
    // and the question of the pictures as it was, with no answer
    w.answers[0].1 = None;
    assert_eq!((w.chosen(), w.agreed.speech), (None, true));
    // no: nothing of it is fetched, and nothing is said of it
    let sent = act(&mut w, |ui| {
        ui.click(selector::id("speech-no")).unwrap();
    });
    assert!(matches!(sent[..], [Message::Answer(Kind::Speech, false)]));
    assert!(!w.agreed.speech && w.speech_line().is_none());

    // yes: the model that embeds pictures, with about what is fetched
    let sent = act(&mut w, |ui| {
        ui.click(selector::id("pictures-yes")).unwrap();
    });
    assert!(matches!(sent[..], [Message::Answer(Kind::Pictures, true)]));
    assert_eq!(w.chosen(), Some(Chosen::Pictures));
    shot(&mut w, "installer-models-pictures");
    act(&mut w, |ui| {
        ui.find(
            "Download: Qwen3-VL-Embedding-2B, about 1.9 GB, in two files. It embeds texts \
             too, and is larger and slower than the model of texts.",
        )
        .unwrap();
        ui.find("Agree to the licence of the model.").unwrap();
        ui.click("I agree to the licence of the model").unwrap();
    });
    assert!(w.agreed.model && w.can_next());
    // no: the model of texts of the variant, and the agreement was
    // to the licence of the other
    act(&mut w, |ui| {
        ui.click(selector::id("pictures-no")).unwrap();
    });
    assert!(w.chosen() == Some(Chosen::Fetch) && !w.agreed.model && !w.can_next());
    shot(&mut w, "installer-models-texts");
    act(&mut w, |ui| {
        ui.find("Download: Qwen3-Embedding-0.6B, about 0.6 GB.")
            .unwrap();
        ui.click("I agree to the licence of the model").unwrap();
    });
    assert!(w.agreed.model && w.can_next());
    let sent = act(&mut w, |ui| {
        ui.click("Next").unwrap();
    });
    assert!(matches!(sent[..], [Message::Next]));
    assert_eq!(w.step, Step::Options);

    // the options: where, and the server of MCP. A program of the
    // name of the command is said, with its choice
    fs::write(home.join(".local/bin/aildb"), b"another").unwrap();
    shot(&mut w, "installer-options");
    act(&mut w, |ui| {
        ui.find("Where").unwrap();
        ui.find("MCP server").unwrap();
        assert!(ui.find("What will you index?").is_err());
    });
    // back is to the models, with what was answered there
    act(&mut w, |ui| {
        ui.click("Back").unwrap();
    });
    assert_eq!((w.step, w.chosen()), (Step::Models, Some(Chosen::Fetch)));
    act(&mut w, |ui| {
        ui.click("Next").unwrap();
    });
    let sent = act(&mut w, |ui| {
        ui.click(selector::id("install")).unwrap();
    });
    assert!(matches!(sent[..], [Message::Next]));
    assert_eq!(w.step, Step::Installing);
    drop(w.update(Message::Said(Said::Part("Fetching the model"))));
    drop(w.update(Message::Said(Said::Fetched {
        done: 31_000_000,
        of: 84_106_624,
    })));
    shot(&mut w, "installer-installing");
    let sent = act(&mut w, |ui| {
        ui.click("Skip the model").unwrap();
    });
    assert!(matches!(sent[..], [Message::Stop]));
    // the projector of a model is skipped as the model is
    drop(w.update(Message::Said(Said::Part(
        "Fetching the projector of the model",
    ))));
    drop(w.update(Message::Said(Said::Fetched {
        done: 1_000_000,
        of: 819_395_200,
    })));
    let sent = act(&mut w, |ui| {
        ui.click("Skip the model").unwrap();
    });
    assert!(matches!(sent[..], [Message::Stop]));

    // the end, as the thread of the window brings it: here the
    // model was not asked for, so that no server is
    drop(w.update(Message::Other(Some(Other::Nothing))));
    let done = w.perform(&mut |_| {});
    drop(w.update(Message::Installed(done.map(Box::new))));
    assert_eq!(w.step, Step::Done, "{:?}", w.error);
    shot(&mut w, "installer-done");
    // every step is ticked: none has its number
    for n in 1..=6 {
        assert!(sim(&w).find(n.to_string().as_str()).is_err(), "{n}");
    }

    drop(
        w.update(Message::Installed(Err(
            "cannot write /home/a/.local/share/aildb/aildb: No space left on device (os error 28)"
                .to_string(),
        ))),
    );
    shot(&mut w, "installer-failed");
    // the last one is where it ended
    assert!(sim(&w).find("5").is_err());
    assert!(sim(&w).find("6").is_ok());

    // the removal
    let mut remove = Wizard::new(setup(top.path()), true);
    shot(&mut remove, "installer-remove");
    let sent = act(&mut remove, |ui| {
        ui.click("Uninstall").unwrap();
    });
    assert!(matches!(sent[..], [Message::Remove]));
    assert_eq!(remove.step, Step::Removing);
    let left = remove.remove();
    drop(remove.update(Message::Removed(left)));
    shot(&mut remove, "installer-removed");
    assert!(!home.join(".local/share/aildb").exists());

    // who asked the window for no movement has none here
    assert!(!remove.still);
    let asked = setup(top.path());
    let file = asked.settings.clone().unwrap();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"{\"still\":true}").unwrap();
    assert!(Wizard::new(asked, false).still);
}
