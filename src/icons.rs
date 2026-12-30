//! Minimalist vector icons drawn on a 24x24 coordinate grid with iced's canvas.

use iced::widget::canvas::{self, Canvas, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};

use crate::theme::tokens_of;

/// The icon set used across the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Brand,
    PanelLeft,
    Plus,
    Search,
    ArrowUp,
    Sliders,
    Folder,
    FolderPlus,
    Database,
    FilePlus,
    Pin,
    PinFilled,
    Close,
    /// What goes into an index.
    Index,
    List,
    Hammer,
    Plug,
    Sun,
    Moon,
    Copy,
    Check,
    Play,
    Stop,
    Refresh,
    ChevronLeft,
    ChevronRight,
    Terminal,
    Alert,
    Image,
    /// Filled geometric shapes for shape + text status indicators
    /// (no enclosing badge or pill).
    Dot,
    Square,
    Triangle,
    Diamond,
}

/// How an icon chooses its stroke color from the active theme.
#[derive(Clone, Copy, Debug)]
pub enum Tone {
    Primary,
    Secondary,
    Muted,
    Accent,
    OnAccent,
    Success,
    Danger,
}

impl Tone {
    fn color(self, theme: &Theme) -> Color {
        let t = tokens_of(theme);
        match self {
            Tone::Primary => t.text,
            Tone::Secondary => t.text_secondary,
            Tone::Muted => t.text_muted,
            Tone::Accent => t.accent,
            Tone::OnAccent => t.accent_text,
            Tone::Success => t.success,
            Tone::Danger => t.danger,
        }
    }
}

/// The most points a side at which the mark is drawn as a small one.
const SMALL: f32 = 20.0;

struct Glyph {
    icon: Icon,
    tone: Tone,
}

/// Render an icon at `size` logical pixels in the given tone.
pub fn icon<'a, Message: 'a>(kind: Icon, size: f32, tone: Tone) -> Element<'a, Message> {
    Canvas::new(Glyph { icon: kind, tone })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

impl<Message> canvas::Program<Message> for Glyph {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let color = self.tone.color(theme);
        let scale = bounds.width.min(bounds.height) / 24.0;
        let stroke = Stroke::default()
            .with_color(color)
            .with_width((1.8 * scale).max(1.1))
            .with_line_cap(LineCap::Square)
            .with_line_join(LineJoin::Miter);

        let pt = |x: f32, y: f32| Point::new(x * scale, y * scale);
        let line = |frame: &mut Frame, x1: f32, y1: f32, x2: f32, y2: f32| {
            frame.stroke(&Path::line(pt(x1, y1), pt(x2, y2)), stroke);
        };
        let poly = |frame: &mut Frame, pts: &[(f32, f32)], close: bool| {
            let path = Path::new(|b| {
                if let Some(&(x, y)) = pts.first() {
                    b.move_to(pt(x, y));
                    for &(nx, ny) in &pts[1..] {
                        b.line_to(pt(nx, ny));
                    }
                    if close {
                        b.close();
                    }
                }
            });
            frame.stroke(&path, stroke);
        };

        match self.icon {
            Icon::Brand => {
                // a sheet with the record that was found, over a
                // second sheet. Where it is small it has that record
                // alone, larger: the other is lost there. The points
                // are those of tools/icons.py
                let small = bounds.width <= SMALL;
                let round = Stroke::default()
                    .with_color(color)
                    .with_width(if small { 2.0 } else { 1.9 } * scale)
                    .with_line_cap(LineCap::Round)
                    .with_line_join(LineJoin::Round);
                let shape = |pts: &[(f32, f32)], close: bool| {
                    Path::new(|b| {
                        for (i, &(x, y)) in pts.iter().enumerate() {
                            match i {
                                0 => b.move_to(pt(x, y)),
                                _ => b.line_to(pt(x, y)),
                            }
                        }
                        if close {
                            b.close();
                        }
                    })
                };
                if small {
                    let sheet = [(12.0, 2.0), (22.0, 8.0), (12.0, 14.0), (2.0, 8.0)];
                    let found = [(12.9, 5.6), (17.0, 8.0), (12.9, 10.4), (8.8, 8.0)];
                    let under = [(2.0, 15.0), (12.0, 21.0), (22.0, 15.0)];
                    frame.stroke(&shape(&sheet, true), round);
                    frame.fill(&shape(&found, true), color);
                    frame.stroke(&shape(&under, false), round);
                } else {
                    let sheet = [(12.0, 2.5), (21.5, 8.0), (12.0, 13.5), (2.5, 8.0)];
                    let found = [(14.3, 6.0), (17.8, 8.0), (14.3, 10.0), (10.8, 8.0)];
                    let other = [(8.3, 6.9), (10.2, 8.0), (8.3, 9.1), (6.4, 8.0)];
                    let under = [(2.5, 14.5), (12.0, 20.0), (21.5, 14.5)];
                    frame.stroke(&shape(&sheet, true), round);
                    frame.fill(&shape(&found, true), color);
                    frame.fill(&shape(&other, true), Color { a: 0.5, ..color });
                    frame.stroke(&shape(&under, false), round);
                }
            }
            Icon::PanelLeft => {
                let rect = Path::rounded_rectangle(
                    pt(3.0, 3.0),
                    Size::new(18.0 * scale, 18.0 * scale),
                    0.0.into(),
                );
                frame.stroke(&rect, stroke);
                line(&mut frame, 9.0, 3.0, 9.0, 21.0);
            }
            Icon::Plus => {
                line(&mut frame, 12.0, 5.0, 12.0, 19.0);
                line(&mut frame, 5.0, 12.0, 19.0, 12.0);
            }
            Icon::Search => {
                frame.stroke(&Path::circle(pt(10.8, 10.8), 6.8 * scale), stroke);
                line(&mut frame, 15.8, 15.8, 20.8, 20.8);
            }
            Icon::ArrowUp => {
                line(&mut frame, 12.0, 19.0, 12.0, 5.0);
                poly(&mut frame, &[(6.0, 11.0), (12.0, 5.0), (18.0, 11.0)], false);
            }
            Icon::Sliders => {
                line(&mut frame, 4.0, 7.0, 9.0, 7.0);
                line(&mut frame, 13.0, 7.0, 20.0, 7.0);
                frame.stroke(&Path::circle(pt(11.0, 7.0), 2.0 * scale), stroke);
                line(&mut frame, 4.0, 17.0, 13.0, 17.0);
                line(&mut frame, 17.0, 17.0, 20.0, 17.0);
                frame.stroke(&Path::circle(pt(15.0, 17.0), 2.0 * scale), stroke);
            }
            Icon::Folder => {
                poly(
                    &mut frame,
                    &[
                        (3.0, 6.5),
                        (9.5, 6.5),
                        (11.5, 9.0),
                        (21.0, 9.0),
                        (21.0, 19.0),
                        (3.0, 19.0),
                    ],
                    true,
                );
            }
            Icon::FolderPlus => {
                poly(
                    &mut frame,
                    &[
                        (3.0, 6.5),
                        (9.5, 6.5),
                        (11.5, 9.0),
                        (21.0, 9.0),
                        (21.0, 19.0),
                        (3.0, 19.0),
                    ],
                    true,
                );
                line(&mut frame, 12.0, 11.5, 12.0, 16.5);
                line(&mut frame, 9.5, 14.0, 14.5, 14.0);
            }
            Icon::Database => {
                let top = Path::new(|b| {
                    b.move_to(pt(4.5, 6.5));
                    b.quadratic_curve_to(pt(12.0, 3.0), pt(19.5, 6.5));
                    b.quadratic_curve_to(pt(12.0, 10.0), pt(4.5, 6.5));
                });
                frame.stroke(&top, stroke);
                line(&mut frame, 4.5, 6.5, 4.5, 17.5);
                line(&mut frame, 19.5, 6.5, 19.5, 17.5);
                let mid = Path::new(|b| {
                    b.move_to(pt(4.5, 12.0));
                    b.quadratic_curve_to(pt(12.0, 15.5), pt(19.5, 12.0));
                });
                frame.stroke(&mid, stroke);
                let bot = Path::new(|b| {
                    b.move_to(pt(4.5, 17.5));
                    b.quadratic_curve_to(pt(12.0, 21.0), pt(19.5, 17.5));
                });
                frame.stroke(&bot, stroke);
            }
            Icon::FilePlus => {
                poly(
                    &mut frame,
                    &[
                        (6.0, 3.0),
                        (14.0, 3.0),
                        (19.0, 8.0),
                        (19.0, 21.0),
                        (6.0, 21.0),
                    ],
                    true,
                );
                poly(&mut frame, &[(14.0, 3.0), (14.0, 8.0), (19.0, 8.0)], false);
                line(&mut frame, 12.5, 11.5, 12.5, 17.5);
                line(&mut frame, 9.5, 14.5, 15.5, 14.5);
            }
            Icon::Pin | Icon::PinFilled => {
                let head = Path::new(|b| {
                    b.move_to(pt(9.0, 4.5));
                    b.line_to(pt(15.0, 4.5));
                    b.line_to(pt(14.5, 10.5));
                    b.line_to(pt(17.5, 14.0));
                    b.line_to(pt(6.5, 14.0));
                    b.line_to(pt(9.5, 10.5));
                    b.close();
                });
                if self.icon == Icon::PinFilled {
                    frame.fill(&head, color);
                }
                frame.stroke(&head, stroke);
                line(&mut frame, 12.0, 14.0, 12.0, 20.5);
            }
            Icon::Close => {
                line(&mut frame, 6.5, 6.5, 17.5, 17.5);
                line(&mut frame, 17.5, 6.5, 6.5, 17.5);
            }
            Icon::Index => {
                line(&mut frame, 12.0, 3.5, 12.0, 13.0);
                poly(&mut frame, &[(7.5, 8.8), (12.0, 13.3), (16.5, 8.8)], false);
                poly(
                    &mut frame,
                    &[(3.5, 13.5), (12.0, 18.5), (20.5, 13.5)],
                    false,
                );
            }
            Icon::List => {
                for y in [6.5, 12.0, 17.5] {
                    frame.fill(&Path::circle(pt(5.0, y), 1.3 * scale), color);
                    line(&mut frame, 9.0, y, 20.0, y);
                }
            }
            Icon::Hammer => {
                poly(
                    &mut frame,
                    &[(4.0, 17.5), (13.5, 8.0), (16.0, 10.5), (6.5, 20.0)],
                    true,
                );
                poly(
                    &mut frame,
                    &[(11.5, 6.0), (15.5, 3.5), (20.5, 8.5), (18.0, 12.5)],
                    true,
                );
            }
            Icon::Plug => {
                line(&mut frame, 9.0, 4.0, 9.0, 8.5);
                line(&mut frame, 15.0, 4.0, 15.0, 8.5);
                poly(
                    &mut frame,
                    &[(6.5, 8.5), (17.5, 8.5), (16.0, 14.5), (8.0, 14.5)],
                    true,
                );
                line(&mut frame, 12.0, 14.5, 12.0, 20.5);
            }
            Icon::Sun => {
                frame.stroke(&Path::circle(pt(12.0, 12.0), 4.0 * scale), stroke);
                for (x1, y1, x2, y2) in [
                    (12.0, 3.0, 12.0, 5.2),
                    (12.0, 18.8, 12.0, 21.0),
                    (3.0, 12.0, 5.2, 12.0),
                    (18.8, 12.0, 21.0, 12.0),
                    (5.6, 5.6, 7.2, 7.2),
                    (16.8, 16.8, 18.4, 18.4),
                    (18.4, 5.6, 16.8, 7.2),
                    (7.2, 16.8, 5.6, 18.4),
                ] {
                    line(&mut frame, x1, y1, x2, y2);
                }
            }
            Icon::Moon => {
                let crescent = Path::new(|b| {
                    b.move_to(pt(14.5, 4.0));
                    b.quadratic_curve_to(pt(5.0, 5.0), pt(5.0, 13.0));
                    b.quadratic_curve_to(pt(5.5, 20.5), pt(14.5, 20.0));
                    b.quadratic_curve_to(pt(19.0, 19.5), pt(20.5, 15.5));
                    b.quadratic_curve_to(pt(14.0, 16.5), pt(11.8, 12.2));
                    b.quadratic_curve_to(pt(10.0, 8.5), pt(14.5, 4.0));
                });
                frame.stroke(&crescent, stroke);
            }
            Icon::Copy => {
                let front = Path::rounded_rectangle(
                    pt(9.0, 9.0),
                    Size::new(11.0 * scale, 11.0 * scale),
                    0.0.into(),
                );
                frame.stroke(&front, stroke);
                poly(
                    &mut frame,
                    &[
                        (6.0, 15.0),
                        (4.5, 15.0),
                        (4.5, 4.5),
                        (15.0, 4.5),
                        (15.0, 6.0),
                    ],
                    false,
                );
            }
            Icon::Check => {
                poly(&mut frame, &[(5.0, 12.5), (10.0, 17.5), (19.5, 7.0)], false);
            }
            Icon::Play => {
                let tri = Path::new(|b| {
                    b.move_to(pt(7.0, 5.0));
                    b.line_to(pt(19.0, 12.0));
                    b.line_to(pt(7.0, 19.0));
                    b.close();
                });
                frame.fill(&tri, color);
            }
            Icon::Stop => {
                let sq = Path::rounded_rectangle(
                    pt(6.0, 6.0),
                    Size::new(12.0 * scale, 12.0 * scale),
                    0.0.into(),
                );
                frame.fill(&sq, color);
            }
            Icon::Refresh => {
                let arc1 = Path::new(|b| {
                    b.move_to(pt(5.0, 11.0));
                    b.quadratic_curve_to(pt(6.0, 4.5), pt(13.0, 4.8));
                    b.quadratic_curve_to(pt(17.5, 5.0), pt(19.0, 9.0));
                });
                frame.stroke(&arc1, stroke);
                poly(&mut frame, &[(16.0, 9.0), (19.2, 9.2), (19.2, 5.8)], false);
                let arc2 = Path::new(|b| {
                    b.move_to(pt(19.0, 13.0));
                    b.quadratic_curve_to(pt(18.0, 19.5), pt(11.0, 19.2));
                    b.quadratic_curve_to(pt(6.5, 19.0), pt(5.0, 15.0));
                });
                frame.stroke(&arc2, stroke);
                poly(&mut frame, &[(8.0, 15.0), (4.8, 14.8), (4.8, 18.2)], false);
            }
            Icon::ChevronLeft => {
                poly(&mut frame, &[(15.0, 6.0), (9.0, 12.0), (15.0, 18.0)], false);
            }
            Icon::ChevronRight => {
                poly(&mut frame, &[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)], false);
            }
            Icon::Terminal => {
                poly(&mut frame, &[(5.0, 8.0), (10.5, 12.5), (5.0, 17.0)], false);
                line(&mut frame, 12.5, 17.0, 19.5, 17.0);
            }
            Icon::Alert => {
                frame.stroke(&Path::circle(pt(12.0, 12.0), 8.5 * scale), stroke);
                line(&mut frame, 12.0, 8.0, 12.0, 12.8);
                frame.fill(&Path::circle(pt(12.0, 16.0), 1.1 * scale), color);
            }
            Icon::Image => {
                let rect = Path::rounded_rectangle(
                    pt(3.5, 4.5),
                    Size::new(17.0 * scale, 15.0 * scale),
                    0.0.into(),
                );
                frame.stroke(&rect, stroke);
                frame.stroke(&Path::circle(pt(8.5, 9.5), 1.6 * scale), stroke);
                poly(
                    &mut frame,
                    &[
                        (4.5, 17.5),
                        (9.5, 12.5),
                        (13.0, 16.0),
                        (16.0, 13.0),
                        (19.5, 17.5),
                    ],
                    false,
                );
            }
            Icon::Dot => {
                frame.fill(&Path::circle(pt(12.0, 12.0), 7.5 * scale), color);
            }
            Icon::Square => {
                let rect = Path::rounded_rectangle(
                    pt(5.0, 5.0),
                    Size::new(14.0 * scale, 14.0 * scale),
                    0.0.into(),
                );
                frame.fill(&rect, color);
            }
            Icon::Triangle => {
                let tri = Path::new(|b| {
                    b.move_to(pt(12.0, 4.0));
                    b.line_to(pt(20.5, 19.0));
                    b.line_to(pt(3.5, 19.0));
                    b.close();
                });
                frame.fill(&tri, color);
            }
            Icon::Diamond => {
                let dia = Path::new(|b| {
                    b.move_to(pt(12.0, 3.5));
                    b.line_to(pt(20.5, 12.0));
                    b.line_to(pt(12.0, 20.5));
                    b.line_to(pt(3.5, 12.0));
                    b.close();
                });
                frame.fill(&dia, color);
            }
        }

        vec![frame.into_geometry()]
    }
}
