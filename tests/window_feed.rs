//! Where the feed of Search goes when a question is asked: the tasks
//! that the state gives are done on the widgets as the program does
//! them, so that what is scrolled is the feed itself. With the engine
//! of the tests. It is a file of its own for the reason that
//! `tests/window_score.rs` gives.
#![cfg(feature = "fake-embedder")]

use std::collections::VecDeque;

use aildb_desktop::settings::Tab;
use aildb_desktop::work::{self, Indexing};
use aildb_desktop::{App, Message, TurnOutcome, theme};
use iced_test::core::renderer::Headless as _;
use iced_test::core::widget::operation::{Operation as _, Outcome};
use iced_test::core::{Event, Point, Size, clipboard, mouse, window};
use iced_test::futures::futures::{StreamExt as _, executor::block_on};
use iced_test::runtime::user_interface::{Cache, UserInterface};
use iced_test::runtime::{Action, Task, task};
use iced_test::selector::Selector;

const WINDOW: Size = Size::new(1200.0, 780.0);

struct Window {
    app: App,
    renderer: iced::Renderer,
    /// What the widgets keep from one view to the next: how far the
    /// feed is scrolled.
    cache: Cache,
    /// What is done only when it is asked for: a search that ended.
    held: Vec<Message>,
    hold: bool,
}

impl Window {
    /// What the task asks of the widgets is asked of the view as it is
    /// by then, and what it says is given to the state.
    fn done(&mut self, first: Task<Message>) {
        let mut tasks = VecDeque::from([first]);
        while let Some(next) = tasks.pop_front() {
            let Some(mut stream) = task::into_stream(next) else {
                continue;
            };
            while let Some(action) = block_on(stream.next()) {
                match action {
                    Action::Output(m) if self.hold && matches!(m, Message::Found(..)) => {
                        self.held.push(m);
                    }
                    Action::Output(m) => tasks.push_back(self.app.update(m)),
                    Action::Widget(operation) => {
                        let mut operation = Some(operation);
                        self.with(|ui, renderer| {
                            while let Some(mut asked) = operation.take() {
                                ui.operate(renderer, asked.as_mut());
                                if let Outcome::Chain(next) = asked.finish() {
                                    operation = Some(next);
                                }
                            }
                        });
                    }
                    _ => {}
                }
            }
            // the feed says where it is with the next frame
            for m in self.frame() {
                tasks.push_back(self.app.update(m));
            }
        }
    }

    fn with<T>(
        &mut self,
        what: impl FnOnce(
            &mut UserInterface<'_, Message, iced::Theme, iced::Renderer>,
            &mut iced::Renderer,
        ) -> T,
    ) -> T {
        let cache = std::mem::take(&mut self.cache);
        let mut ui = UserInterface::build(self.app.view(), WINDOW, cache, &mut self.renderer);
        let gave = what(&mut ui, &mut self.renderer);
        self.cache = ui.into_cache();
        gave
    }

    fn frame(&mut self) -> Vec<Message> {
        self.with(|ui, renderer| {
            let mut messages = Vec::new();
            let _ = ui.update(
                &[Event::Window(window::Event::RedrawRequested(
                    std::time::Instant::now(),
                ))],
                mouse::Cursor::Unavailable,
                renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            messages
        })
    }

    fn send(&mut self, message: Message) {
        let task = self.app.update(message);
        self.done(task);
    }

    fn ask(&mut self, question: &str) {
        self.send(Message::Query(question.into()));
        self.send(Message::Search);
    }

    /// What the mouse does at a place, and what the state is told.
    fn mouse(&mut self, at: Point, events: &[mouse::Event]) {
        let events: Vec<Event> = events.iter().copied().map(Event::Mouse).collect();
        let messages = self.with(|ui, renderer| {
            let mut messages = Vec::new();
            let _ = ui.update(
                &events,
                mouse::Cursor::Available(at),
                renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            messages
        });
        for m in messages {
            self.send(m);
        }
        for m in self.frame() {
            self.send(m);
        }
    }

    /// The window as it is drawn, a line of its pixels after another.
    fn drawn(&mut self) -> Vec<Vec<u8>> {
        let theme = self.app.theme();
        let style = iced_test::core::renderer::Style::default();
        let size = Size::new(WINDOW.width as u32, WINDOW.height as u32);
        let all = self.with(|ui, renderer| {
            ui.draw(renderer, &theme, &style, mouse::Cursor::Unavailable);
            renderer.screenshot(size, 1.0, iced::Color::BLACK)
        });
        all.chunks(4 * size.width as usize)
            .map(<[u8]>::to_vec)
            .collect()
    }

    /// Where the title of a question is seen, by its top; nothing for
    /// one that is scrolled out of view.
    fn seen(&mut self, question: &str) -> Option<f32> {
        let mut find = Selector::find(question);
        self.with(|ui, renderer| {
            ui.operate(
                renderer,
                &mut iced_test::core::widget::operation::black_box(&mut find),
            );
        });
        match find.finish() {
            Outcome::Some(found) => found
                .and_then(|text| text.visible_bounds())
                .map(|seen| seen.y),
            _ => panic!("{question} is not looked for"),
        }
    }
}

#[test]
fn a_question_is_shown_when_it_is_asked() {
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("project");
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..14 {
        std::fs::write(
            dir.join(format!("note-{i}.txt")),
            format!("apple banana {i}\ncherry {i}\n"),
        )
        .unwrap();
    }
    let model = Indexing {
        model: "fake:32".into(),
        ..Indexing::default()
    };
    work::index(&dir, &model, None, &work::Stop::default(), &mut |_| {}).unwrap();
    let mut w = Window {
        app: App::new(None),
        renderer: block_on(iced::Renderer::new(theme::SANS, 16.0.into(), None)).unwrap(),
        cache: Cache::default(),
        held: Vec::new(),
        hold: false,
    };
    // the fonts of the window
    let _ = iced_test::Simulator::with_size(theme::settings(), WINDOW, w.app.view());
    w.send(Message::Entry(dir.display().to_string()));
    w.send(Message::AddEntry);
    w.send(Message::Tab(Tab::Search));

    w.ask("first question");
    let at = w.seen("first question").unwrap();
    let place = w.app.place.expect("the records are more than the window");
    assert_eq!(place.offset, 0.0);
    assert!(place.content > place.height + 100.0, "{place:?}");

    // the first is read from its top, where the feed was left, and the
    // second is asked: it is seen while it is searched, and at the top
    // once it is found
    w.hold = true;
    w.ask("second question");
    assert!(matches!(w.app.turns[1].outcome, TurnOutcome::Searching));
    assert!(w.seen("second question").is_some());
    w.hold = false;
    for found in std::mem::take(&mut w.held) {
        w.send(found);
    }
    let second = w.seen("second question").unwrap();
    assert!((second - at).abs() < 2.0, "{second} and {at}");
    assert_eq!(w.seen("first question"), None);

    // and so is the third, for a person who went back to the first
    w.send(Message::Scrolled(aildb_desktop::Place {
        offset: 0.0,
        ..w.app.place.unwrap()
    }));
    w.send(Message::Tab(Tab::Build));
    w.send(Message::Tab(Tab::Search));
    assert!(w.seen("first question").is_some());
    w.ask("third question");
    let third = w.seen("third question").unwrap();
    assert!((third - at).abs() < 2.0, "{third} and {at}");

    // a search that ended while another tool was in view is shown when
    // Search is opened, once
    w.hold = true;
    w.ask("fourth question");
    w.send(Message::Tab(Tab::Build));
    w.hold = false;
    for found in std::mem::take(&mut w.held) {
        w.send(found);
    }
    w.send(Message::Tab(Tab::Search));
    let fourth = w.seen("fourth question").unwrap();
    assert!((fourth - at).abs() < 2.0, "{fourth} and {at}");
    w.send(Message::Scrolled(aildb_desktop::Place {
        offset: 0.0,
        ..w.app.place.unwrap()
    }));
    w.send(Message::Tab(Tab::Build));
    w.send(Message::Tab(Tab::Search));
    assert!(w.seen("first question").is_some());

    // one that has a record alone is at the top too
    w.send(Message::Limit("1".into()));
    w.ask("fifth question");
    let fifth = w.seen("fifth question").unwrap();
    assert!((fifth - at).abs() < 2.0, "{fifth} and {at}");
    w.send(Message::Limit(String::new()));

    // the question stays where it is while its records are scrolled,
    // with the pointer over it
    w.ask("last question");
    let top = w.seen("last question").unwrap() as usize;
    let before = w.drawn();
    let over = Point::new(300.0, top as f32 + 10.0);
    let down = mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -90.0 },
    };
    let offset = w.app.place.unwrap().offset;
    w.mouse(over, &[down]);
    assert_eq!(w.app.place.unwrap().offset, offset + 90.0);
    let after = w.drawn();
    // the letters of the title, left of the scroll bar and right of
    // the sidebar
    let title = |lines: &[Vec<u8>]| -> Vec<Vec<u8>> {
        lines[top..top + 24]
            .iter()
            .map(|line| line[4 * 250..4 * 500].to_vec())
            .collect()
    };
    assert!(title(&before) == title(&after), "the question moved");
    assert!(before[top + 60..top + 200] != after[top + 60..top + 200]);

    // and what is under it is not pressed through it
    let selected = w.app.selected;
    w.mouse(
        over,
        &[
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ],
    );
    assert_eq!(w.app.selected, selected);
    w.mouse(
        Point::new(300.0, top as f32 + 200.0),
        &[
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ],
    );
    assert_ne!(w.app.selected, selected);
}

/// A question is held while its records are in view, and leaves with
/// the last of them; one that would hide them is not held.
#[test]
fn where_a_question_is_held() {
    use aildb_desktop::feed::held;
    let seen = |y| iced::Rectangle {
        x: 0.0,
        y,
        width: 800.0,
        height: 600.0,
    };
    // a topic from 1000 to 1900 whose question is 50 high
    assert_eq!(held(1000.0, 900.0, 50.0, seen(700.0)), 0.0);
    assert_eq!(held(1000.0, 900.0, 50.0, seen(1000.0)), 0.0);
    assert_eq!(held(1000.0, 900.0, 50.0, seen(1300.0)), 300.0);
    assert_eq!(held(1000.0, 900.0, 50.0, seen(1880.0)), 850.0);
    assert_eq!(held(1000.0, 900.0, 250.0, seen(1300.0)), 0.0);
}
