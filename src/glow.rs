//! A light that passes over a word, from its left to its right: what
//! says that a job goes on, and what keeps the first view from being
//! still. It is a widget of its own and no state of the window: it asks
//! for the next frame itself, and for none while nothing moves.

use std::time::Duration;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::Style;
use iced::advanced::text::{Paragraph as _, Renderer as _};
use iced::advanced::widget::{self, Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::time::Instant;
use iced::{Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, mouse, window};

use crate::theme::{Tokens, tokens_of};

/// How often a light passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Again and again, over what is being done.
    Busy,
    /// Once in a while, in a window that has the keys and is used.
    Idle,
    /// Never: for who asked for no movement (`still` of `gui.json`).
    Still,
}

impl Pace {
    /// How long a pass takes, and how long it is from the beginning of
    /// one to that of the next.
    fn times(self) -> Option<(Duration, Duration)> {
        match self {
            Pace::Busy => Some((Duration::from_millis(1800), Duration::from_millis(1800))),
            Pace::Idle => Some((Duration::from_millis(1800), Duration::from_secs(14))),
            Pace::Still => None,
        }
    }

    /// How far a pass is, from 0 to 1, `since` the text was first
    /// drawn, and how long it is until another frame is needed. A light
    /// that passes once in a while waits before its first pass too.
    pub fn at(self, since: Duration) -> (Option<f32>, Option<Duration>) {
        let Some((pass, whole)) = self.times() else {
            return (None, None);
        };
        let wait = whole - pass;
        let into = Duration::from_nanos((since.as_nanos() % whole.as_nanos()) as u64);
        match into.checked_sub(wait) {
            None => (None, Some(wait - into)),
            Some(gone) => (Some(gone.as_secs_f32() / pass.as_secs_f32()), Some(FRAME)),
        }
    }
}

/// The time between two frames of a pass: thirty in a second are
/// enough for a light this soft.
const FRAME: Duration = Duration::from_millis(33);

/// How long after the mouse or a key was used last a light still passes
/// once in a while. A window that is left alone asks for no frame: each
/// one after a pause wakes a graphics card that the system had put to
/// sleep, which on a laptop took a second of the processor.
const REST: Duration = Duration::from_secs(60);

/// How many slices a text is drawn in while the light is on it.
const SLICES: usize = 28;

/// How much of the accent, and then of the light, a place of the text
/// has while a pass is at `pass`: `x` is that place, from 0 at the left
/// of the text to 1 at its right. The light comes from outside of the
/// text and leaves it whole.
pub fn light(x: f32, pass: f32) -> (f32, f32) {
    const NEAR: f32 = 0.18;
    const FAR: f32 = 0.45;
    let away = (x - (2.0 * pass - 0.5)).abs();
    let accent = ((FAR - away) / (FAR - NEAR)).clamp(0.0, 1.0);
    let light = (1.0 - away / NEAR).clamp(0.0, 1.0);
    (accent, light)
}

/// The color of the letters at the place `x` of a text while a pass is
/// at `pass`.
pub fn color(t: &Tokens, x: f32, pass: f32) -> Color {
    let (accent, light) = light(x, pass);
    mix(mix(t.text_secondary, t.accent, accent), t.glow, light)
}

fn mix(from: Color, to: Color, much: f32) -> Color {
    let between = |a: f32, b: f32| a + (b - a) * much;
    Color {
        r: between(from.r, to.r),
        g: between(from.g, to.g),
        b: between(from.b, to.b),
        a: between(from.a, to.a),
    }
}

type Paragraph = <Renderer as iced::advanced::text::Renderer>::Paragraph;

/// The text and what it has of time.
#[derive(Default)]
struct State {
    paragraph: widget::text::State<Paragraph>,
    first: Option<Instant>,
    pass: Option<f32>,
    /// Whether another window has the keys: a light that says nothing
    /// does not pass then.
    away: bool,
    /// When the mouse or a key was used last, by the frame after it,
    /// and whether one was since that frame.
    used: Option<Instant>,
    touched: bool,
}

/// A word that a light passes over.
struct Glow {
    word: String,
    size: f32,
    pace: Pace,
}

/// `word`, in the second color of the texts, with a light that passes
/// over it at `pace`.
pub fn glow<'a, Message: 'a>(
    word: impl Into<String>,
    size: f32,
    pace: Pace,
) -> Element<'a, Message> {
    Element::new(Glow {
        word: word.into(),
        size,
        pace,
    })
}

impl<Message> Widget<Message, Theme, Renderer> for Glow {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        widget::text::layout(
            &mut state.paragraph,
            renderer,
            limits,
            &self.word,
            widget::text::Format {
                size: Some(self.size.into()),
                wrapping: iced::advanced::text::Wrapping::None,
                ..Default::default()
            },
        )
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => now,
            Event::Window(window::Event::Unfocused) => {
                state.away = true;
                return;
            }
            Event::Window(window::Event::Focused) => {
                // the wait for the next pass begins again
                state.away = false;
                state.first = None;
                state.touched = true;
                shell.request_redraw();
                return;
            }
            Event::Mouse(_) | Event::Keyboard(_) | Event::Touch(_) => {
                // a light that rests is asked for once
                if !state.touched && state.used.is_none() {
                    shell.request_redraw();
                }
                state.touched = true;
                return;
            }
            _ => return,
        };
        if self.pace == Pace::Idle {
            if state.touched || state.first.is_none() {
                state.touched = false;
                // after a rest the wait begins again
                if state.used.is_none() {
                    state.first = None;
                }
                state.used = Some(*now);
            }
            let rests = state
                .used
                .is_none_or(|used| now.saturating_duration_since(used) > REST);
            if state.away || rests {
                state.used = None;
                state.pass = None;
                return;
            }
        }
        let first = *state.first.get_or_insert(*now);
        let (pass, next) = self.pace.at(now.saturating_duration_since(first));
        state.pass = pass;
        if let Some(next) = next {
            // nor is one asked for to find that the light rests by then
            let idle = self.pace == Pace::Idle && pass.is_none();
            if idle && state.used.is_none_or(|used| *now + next > used + REST) && !state.touched {
                state.used = None;
                return;
            }
            shell.request_redraw_at(*now + next);
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let t = tokens_of(theme);
        let bounds = layout.bounds();
        let Some(seen) = bounds.intersection(viewport) else {
            return;
        };
        let paragraph = state.paragraph.raw();
        let Some(pass) = state.pass else {
            renderer.fill_paragraph(paragraph, bounds.position(), t.text_secondary, seen);
            return;
        };
        // the whole text once for each slice, of which the slice alone
        // is drawn: its letters keep the places they have in the word
        let width = paragraph.min_bounds().width.max(1.0);
        let slice = width / SLICES as f32;
        for i in 0..SLICES {
            let color = color(&t, (i as f32 + 0.5) / SLICES as f32, pass);
            let part = Rectangle {
                x: bounds.x + slice * i as f32,
                width: slice,
                ..bounds
            };
            if let Some(part) = part.intersection(&seen) {
                renderer.fill_paragraph(paragraph, bounds.position(), color, part);
            }
        }
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.text(None, layout.bounds(), &self.word);
    }
}
