//! The feed of Search, one question under another with what was found
//! for it. A question that is asked is taken to the top of the feed,
//! and stays there, over its records, for as long as one of them is
//! seen under it.

use iced::advanced::widget::operation::{Operation, Outcome, Scrollable, scrollable};
use iced::advanced::widget::{Id, Tree, operate};
use iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay, renderer,
};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Task, Theme, Vector};

use crate::{FEED, theme};

/// The name of a question of the feed with what was found for it.
pub fn turn(index: usize) -> Id {
    Id::from(format!("turn-{index}"))
}

/// The feed moved so that the question is at its top. Where that is is
/// asked of the widgets as they are laid out by then. Nothing moves
/// while the feed is not drawn.
pub fn go<T: Send + 'static>(index: usize) -> Task<T> {
    operate(Go {
        turn: turn(index),
        content: None,
        top: None,
    })
}

struct Go {
    turn: Id,
    /// Where the content of the feed begins, as it is laid out: the
    /// place of a widget in it is not changed by a scroll.
    content: Option<f32>,
    top: Option<f32>,
}

impl<T: 'static> Operation<T> for Go {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _bounds: Rectangle,
        content: Rectangle,
        _translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&Id::new(FEED)) {
            self.content = Some(content.y);
        }
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.turn) {
            self.top = self.content.map(|content| bounds.y - content);
        }
    }

    fn finish(&self) -> Outcome<T> {
        match self.top {
            Some(y) => Outcome::Chain(Box::new(scrollable::scroll_to(
                Id::new(FEED),
                scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(y),
                },
            ))),
            None => Outcome::None,
        }
    }
}

/// A question over what was found for it. The question is drawn at the
/// top of the feed while the feed is scrolled past it, and leaves with
/// the last of its records.
pub struct Topic<'a, Message> {
    /// The question, then what was found.
    parts: [Element<'a, Message>; 2],
    /// The least height of the whole.
    least: f32,
}

/// `least` is the height that the topic has at the least: the last one
/// has that of the feed, so that its question can be at the top of the
/// feed however few its records are.
pub fn topic<'a, Message>(
    question: impl Into<Element<'a, Message>>,
    found: impl Into<Element<'a, Message>>,
    least: f32,
) -> Topic<'a, Message> {
    Topic {
        parts: [question.into(), found.into()],
        least,
    }
}

/// How far below its place a question is drawn, for a topic that begins
/// at `top` and is `height` high in a feed of which `seen` is in view.
/// One that would take more than a third of the feed is left in its
/// place, since it would hide what it asks for.
pub fn held(top: f32, height: f32, question: f32, seen: Rectangle) -> f32 {
    if question > seen.height / 3.0 {
        return 0.0;
    }
    (seen.y - top).min(height - question).max(0.0)
}

impl<Message> Topic<'_, Message> {
    fn held(layout: Layout<'_>, viewport: &Rectangle) -> f32 {
        let all = layout.bounds();
        let question = layout.child(0).bounds().height;
        held(all.y, all.height, question, *viewport)
    }

    /// The pointer as the records have it: over none that is under the
    /// question.
    fn under(layout: Layout<'_>, viewport: &Rectangle, cursor: mouse::Cursor) -> mouse::Cursor {
        let down = Vector::new(0.0, Self::held(layout, viewport));
        match cursor.is_over(layout.child(0).bounds() + down) {
            true => cursor.levitate(),
            false => cursor,
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Topic<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.parts);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = limits.max().width;
        let limits = layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY));
        let mut height = 0.0;
        let mut nodes = Vec::with_capacity(self.parts.len());
        for (part, tree) in self.parts.iter_mut().zip(&mut tree.children) {
            let node = part.as_widget_mut().layout(tree, renderer, &limits);
            let below = node.size().height;
            nodes.push(node.move_to(Point::new(0.0, height)));
            height += below;
        }
        layout::Node::with_children(Size::new(width, height.max(self.least)), nodes)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let cursor = Self::under(layout, viewport, cursor);
        for ((part, tree), layout) in self
            .parts
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            part.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let cursor = Self::under(layout, viewport, cursor);
        self.parts
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((part, tree), layout)| {
                part.as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let Some(seen) = layout.bounds().intersection(viewport) else {
            return;
        };
        let [question, found] = &self.parts;
        let place = layout.child(0);
        found.as_widget().draw(
            &tree.children[1],
            renderer,
            theme,
            style,
            layout.child(1),
            Self::under(layout, viewport, cursor),
            viewport,
        );
        let down = Self::held(layout, viewport);
        if down == 0.0 {
            question.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                place,
                cursor,
                viewport,
            );
            return;
        }
        let tokens = theme::tokens_of(theme);
        let up = Vector::new(0.0, -down);
        renderer.with_layer(seen, |renderer| {
            renderer.with_translation(Vector::new(0.0, down), |renderer| {
                let place_of = place.bounds();
                let quad = |bounds| renderer::Quad {
                    bounds,
                    ..renderer::Quad::default()
                };
                renderer.fill_quad(quad(place_of), tokens.canvas);
                // the records go under a rule
                renderer.fill_quad(
                    quad(Rectangle {
                        y: place_of.y + place_of.height - 1.0,
                        height: 1.0,
                        ..place_of
                    }),
                    tokens.border,
                );
                question.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    place,
                    cursor + up,
                    &(*viewport + up),
                );
            });
        });
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            for ((part, tree), layout) in self
                .parts
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                part.as_widget_mut()
                    .operate(tree, layout, renderer, operation);
            }
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(
            &mut self.parts,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Topic<'a, Message>> for Element<'a, Message> {
    fn from(topic: Topic<'a, Message>) -> Self {
        Element::new(topic)
    }
}
