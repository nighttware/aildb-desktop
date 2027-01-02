//! The views of the window: the tools and the sources at the left, what
//! is in use over the view, and the views of Search, Index, Browser,
//! Build and MCP. What is of one thing is parted by a rule, and a frame
//! is of what is pressed or typed into.

use iced::widget::{
    Column, Id, button, checkbox, column, container, image, mouse_area, opaque, pick_list,
    progress_bar, responsive, row, scrollable, space, stack, text, text_input, tooltip,
};
use iced::{Alignment, Element, Length, Padding};

use crate::feed;
use crate::glow::{Pace, glow};
use crate::icons::{Icon, Tone, icon};
use crate::settings::Tab;
use crate::theme::{self, BannerKind};
use crate::work::{self, Found, MEASURES, Refresh, Row, Shown};
use crate::{
    App, COMPOSER, FEED, FEED_END, FEED_GAP, Message, Naming, Place, REPOSITORY, Status, Turn,
    TurnOutcome,
};

type El<'a> = Element<'a, Message>;

/// Compact icon button with a hover tooltip and a stable widget ID for tests.
fn icon_btn<'a>(
    kind: Icon,
    size: f32,
    tone: Tone,
    tip: &'a str,
    id: impl Into<Id>,
    active: bool,
    msg: Option<Message>,
) -> El<'a> {
    let btn = button(icon(kind, size, tone))
        .padding(7)
        .style(theme::ghost_button(active))
        .on_press_maybe(msg);
    let wrapped = container(btn).id(id);
    tooltip(
        wrapped,
        container(text(tip).size(12))
            .padding([5, 9])
            .style(theme::tooltip_box),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .into()
}

/// Danger-hovered icon button (used for removing targets).
fn danger_icon_btn<'a>(
    kind: Icon,
    size: f32,
    tip: &'a str,
    id: impl Into<Id>,
    msg: Message,
) -> El<'a> {
    let btn = button(icon(kind, size, Tone::Muted))
        .padding(6)
        .style(theme::danger_ghost_button)
        .on_press(msg);
    let wrapped = container(btn).id(id);
    tooltip(
        wrapped,
        container(text(tip).size(12))
            .padding([5, 9])
            .style(theme::tooltip_box),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .into()
}

/// A labeled input field for forms and options.
fn field<'a>(
    label: &'a str,
    hint: &'a str,
    value: &'a str,
    on: impl Fn(String) -> Message + 'a,
) -> Column<'a, Message> {
    column![
        text(label).size(13).style(theme::secondary_text),
        text_input(hint, value)
            .on_input(on)
            .padding([9, 11])
            .size(13)
            .style(theme::field_input),
    ]
    .spacing(6)
}

fn check<'a>(label: &'a str, on: bool, f: impl Fn(bool) -> Message + 'a) -> El<'a> {
    checkbox(on)
        .label(label)
        .text_size(14)
        .size(17)
        .spacing(9)
        .style(theme::check)
        .on_toggle(f)
        .into()
}

fn h_rule<'a>() -> El<'a> {
    container(space().height(1))
        .width(Length::Fill)
        .style(theme::hairline)
        .into()
}

/// The rule over what is docked at the bottom of a view.
fn strong_rule<'a>() -> El<'a> {
    container(space().height(1))
        .width(Length::Fill)
        .style(theme::strong_hairline)
        .into()
}

fn v_rule<'a>() -> El<'a> {
    container(space().width(1))
        .height(Length::Fill)
        .style(theme::hairline)
        .into()
}

/// A title, in the weight of titles.
fn title<'a>(said: impl text::IntoFragment<'a>, size: f32) -> iced::widget::Text<'a> {
    text(said).size(size).font(theme::MEDIUM)
}

/// What a button has: its icon and its words.
fn face<'a>(kind: Icon, tone: Tone, label: impl text::IntoFragment<'a>) -> El<'a> {
    row![
        icon(kind, 14.0, tone),
        text(label)
            .size(13)
            .font(theme::MEDIUM)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// What a person has to know of what is under it: a triangle and the
/// words, with no box.
fn notice<'a>(said: impl text::IntoFragment<'a>, kind: BannerKind) -> El<'a> {
    container(
        row![
            container(icon(Icon::Triangle, 11.0, Tone::Danger)).padding(Padding::ZERO.top(3)),
            text(said)
                .size(13)
                .line_height(1.4)
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Length::Fill),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .style(move |t| theme::status_banner(t, kind))
    .into()
}

/// Short display name for a path.
fn target_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.display().to_string())
}

/// First couple of non-empty lines of a record's text for card previews.
fn snippet(raw: &str) -> String {
    let mut out = String::new();
    let mut lines = 0;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if lines > 0 {
            out.push('\n');
        }
        out.push_str(trimmed);
        lines += 1;
        if lines == 2 || out.len() >= 150 {
            break;
        }
    }
    if out.chars().count() > 160 {
        let cut: String = out.chars().take(157).collect();
        format!("{cut}...")
    } else {
        out
    }
}

/// What a file has, a name and its value, in two columns of lines
/// that a rule parts.
fn stats_grid<'a>(items: &'a [(String, String)]) -> El<'a> {
    let mut lines = column![];
    for pair in items.chunks(2) {
        let mut line = row![].spacing(20).padding([8, 0]);
        for (name, value) in pair {
            line = line.push(
                row![
                    text(name).size(13).style(theme::secondary_text).width(150),
                    text(value)
                        .font(theme::MONO)
                        .size(12)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .width(Length::Fill),
                ]
                .spacing(8)
                .width(Length::Fill),
            );
        }
        if pair.len() == 1 {
            line = line.push(space().width(Length::Fill));
        }
        lines = lines.push(h_rule()).push(line);
    }
    container(lines)
        .padding(Padding {
            top: 0.0,
            right: SIDE,
            bottom: 14.0,
            left: SIDE,
        })
        .width(Length::Fill)
        .into()
}

/// The title of a view, and at its right what is of the whole of it.
/// The bar over it has the source already.
fn page_header<'a>(said: &'a str, about: Option<String>, trailing: Option<El<'a>>) -> El<'a> {
    let about = about.map(|about| {
        text(about)
            .size(13)
            .line_height(1.4)
            .style(theme::secondary_text)
    });
    container(
        row![
            column![title(said, 20.0)]
                .push(about)
                .spacing(4)
                .width(Length::Fill)
        ]
        .push(trailing)
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 18.0,
        right: SIDE,
        bottom: 16.0,
        left: SIDE,
    })
    .into()
}

/// A part of a form: its title at the left and its inputs beside it,
/// under a rule.
fn section<'a>(said: &'a str, inputs: impl Into<El<'a>>) -> Column<'a, Message> {
    column![
        h_rule(),
        row![
            title(said, 14.0).width(150),
            container(inputs).width(Length::Fill),
        ]
        .spacing(SIDE)
        .padding([18.0, SIDE]),
    ]
}

/// An input that names a file, and the button that chooses it.
fn file_field<'a>(
    label: &'a str,
    hint: &'a str,
    value: &'a str,
    on: impl Fn(String) -> Message + 'a,
    pick: Message,
    id: &'static str,
) -> El<'a> {
    row![
        field(label, hint, value, on).width(Length::Fill),
        container(
            button(title("Browse", 13.0))
                .padding([9, 14])
                .style(theme::secondary_button)
                .on_press(pick),
        )
        .id(Id::new(id)),
    ]
    .spacing(8)
    .align_y(Alignment::End)
    .into()
}

/// How far a run of the index is.
fn counted<'a>(p: work::Progress) -> Column<'a, Message> {
    let done = match p.transcribed_ms {
        0 => format!(
            "{} / {} files  \u{b7}  {} chunks",
            p.files_done, p.files, p.embedded
        ),
        // it goes on while a long recording is heard, where
        // the others stay
        heard => format!(
            "{} / {} files  \u{b7}  {} chunks  \u{b7}  {} of audio",
            p.files_done,
            p.files,
            p.embedded,
            work::lasting(heard)
        ),
    };
    column![
        text(done).size(13).style(theme::secondary_text),
        progress_bar(0.0..=p.files.max(1) as f32, p.files_done as f32)
            .girth(4)
            .style(theme::progress),
    ]
    .spacing(7)
    .width(Length::Fill)
}

/// A form, which is scrolled, over the bar of its buttons, which is
/// not: what runs it is in view wherever the form is.
fn form<'a>(parts: Column<'a, Message>, bar: El<'a>) -> El<'a> {
    column![
        scrollable(parts.width(Length::Fill))
            .height(Length::Fill)
            .width(Length::Fill)
            .style(theme::subtle_scrollable),
        strong_rule(),
        container(bar)
            .padding([14.0, SIDE])
            .width(Length::Fill)
            .style(theme::composer),
    ]
    .into()
}

/// Inline metadata items separated by middots (`·`), without boxes or pills.
/// Each item after the first is grouped with its leading middot so wrapping
/// never leaves a trailing middot dangling at the end of a line.
fn inline_meta<'a>(
    items: impl IntoIterator<Item = String>,
    size: f32,
) -> iced::widget::Row<'a, Message> {
    let mut line = row![].spacing(6).align_y(Alignment::Center);
    for (i, item) in items.into_iter().enumerate() {
        if i == 0 {
            line = line.push(text(item).size(size).style(theme::secondary_text));
        } else {
            line = line.push(
                row![
                    text("\u{b7}").size(size).style(theme::muted_text),
                    text(item).size(size).style(theme::secondary_text),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
    }
    line
}

/// A button with an icon and a word, for the preview.
fn action<'a>(kind: Icon, label: &'a str, active: bool, id: &'static str, msg: Message) -> El<'a> {
    let tone = match active {
        true => Tone::Accent,
        false => Tone::Secondary,
    };
    container(
        button(face(kind, tone, label))
            .padding([6, 11])
            .style(theme::toggle_button(active))
            .on_press(msg),
    )
    .id(Id::new(id))
    .into()
}

/// What the preview of a result of a search has beside the record.
#[derive(Clone, Copy, Default)]
struct Evidence<'a> {
    /// Whether the record was copied.
    copied: bool,
    /// Whether the record names a file that the system can open.
    opens: bool,
    /// The pages of that file that the index has not.
    unread: Option<&'a [u64]>,
    /// The least score that its search was asked for.
    least: Option<f32>,
}

/// What the preview of a record has that is read from the index.
#[derive(Clone, Copy, Default)]
struct Read<'a> {
    /// Whether it is being read.
    reading: bool,
    /// What was read.
    shown: Option<&'a Shown>,
    /// The picture that was read, as the renderer takes it, and
    /// whether it is zoomed and panned.
    picture: Option<&'a image::Handle>,
    zoomed: bool,
    /// The cell of a grid whose whole text is shown under it.
    cell: Option<(u64, usize)>,
}

/// The most height of the list of the files that a run could not
/// read, which is scrolled where they are more.
const UNREAD: f32 = 168.0;

/// What the Index view says under its inputs of what this
/// executable does not read of a recording or a video, for the
/// parts it was built without; nothing for one that has both.
fn media_note() -> Option<String> {
    let speech = "This aildb-desktop was built without the engine of speech: what is said in a \
                  recording or a video is not indexed.";
    let scenes = "This aildb-desktop was built without the decoders of video: it indexes no \
                  scene of one.";
    match (work::hears(), work::sees()) {
        (true, true) => None,
        (false, true) => Some(speech.to_string()),
        (true, false) => Some(scenes.to_string()),
        (false, false) => Some(format!("{speech} {scenes}")),
    }
}

/// The files that could not be read, each a line of its path and
/// why, in a list of `UNREAD` points at the most.
fn unread_list<'a>(unread: Vec<String>, id: &'static str) -> El<'a> {
    let mut lines = column![].spacing(4).padding(Padding::ZERO.right(14));
    for line in unread {
        lines = lines.push(
            text(line)
                .size(12)
                .line_height(1.4)
                .style(theme::secondary_text),
        );
    }
    container(
        scrollable(lines)
            .width(Length::Fill)
            .style(theme::subtle_scrollable)
            .id(Id::new(id)),
    )
    .max_height(UNREAD)
    .into()
}

/// The space between a side of the view and what it says, in every view.
const SIDE: f32 = 24.0;
/// The height of the bar over the view and of the one over the sidebar.
const BAR: f32 = 56.0;
/// The most height of what failed over a view, which is scrolled where
/// it says more.
const FAILURE: f32 = 132.0;
/// The most of the height of Browser that what is said of the whole
/// file has, over its records.
const ABOUT: f32 = 0.45;
/// The width of the sidebar.
const SIDEBAR: f32 = 236.0;

/// The width of a cell of a grid and of the number of its row.
const CELL: f32 = 150.0;
const GUTTER: f32 = 46.0;
/// The most width of the tip of a cell, in which its text is wrapped.
const TIP_WIDTH: f32 = 420.0;
/// The most height of the text of a cell that was pressed, under its
/// grid, which is scrolled where the cell says more.
const WHOLE: f32 = 180.0;
/// The height of a line of a grid, whatever its cells say.
const LINE: f32 = 26.0;

/// The cells of a sheet or of a table: the letters of the columns
/// and the headings, which stay in view, over the rows, which are
/// scrolled, those of the record marked. The whole is scrolled
/// sideways, so the headings stay over their columns. A cell that may
/// be cut says its beginning under the pointer, and a press of it has
/// its whole text under the grid, in a pane that is scrolled.
fn grid_view<'a>(grid: &'a work::Grid, pressed: Option<(u64, usize)>) -> El<'a> {
    let wide = grid
        .head
        .iter()
        .map(|(_, cells)| cells.len())
        .chain(grid.rows.iter().map(|(_, cells)| cells.len()))
        .chain([grid.columns.len()])
        .max()
        .unwrap_or(0);
    let total = GUTTER + CELL * wide as f32;
    // a line of the grid: what is at its left, its cells, and how
    // they are drawn
    let line = |number: Option<u64>, cells: &'a [String], head: bool, marked: bool| -> El<'a> {
        let left = number.map(|n| n.to_string()).unwrap_or_default();
        let style = move |t: &iced::Theme| match (head, marked) {
            (true, _) => theme::grid_head(t),
            (false, true) => theme::grid_marked(t),
            (false, false) => container::Style::default(),
        };
        let mut line = row![
            container(text(left).font(theme::MONO).size(11).style(if marked {
                theme::secondary_text
            } else {
                theme::muted_text
            }))
            .width(Length::Fixed(GUTTER))
            .height(Length::Fixed(LINE))
            .align_y(Alignment::Center)
            .padding([0, 8])
            .style(style)
        ];
        for i in 0..wide {
            let said = cells.get(i).map(String::as_str).unwrap_or("");
            let cell: El<'a> = container(text(said).size(12).wrapping(text::Wrapping::None))
                .width(Length::Fixed(CELL))
                .height(Length::Fixed(LINE))
                .align_y(Alignment::Center)
                .padding([0, 8])
                .clip(true)
                .style(style)
                .into();
            // a cell that may be cut says the whole of it under the
            // pointer
            line = line.push(match (work::tip(said), number) {
                (Some(begins), Some(number)) => mouse_area(tooltip(
                    cell,
                    container(text(begins).size(12).wrapping(text::Wrapping::WordOrGlyph))
                        .max_width(TIP_WIDTH)
                        .padding([5, 9])
                        .style(theme::tooltip_box),
                    tooltip::Position::FollowCursor,
                ))
                .interaction(iced::mouse::Interaction::Pointer)
                .on_press(Message::Cell(number, i))
                .into(),
                _ => cell,
            });
        }
        line.into()
    };
    let mut over = column![];
    if !grid.columns.is_empty() {
        over = over.push(line(None, &grid.columns, true, false));
    }
    if let Some((number, cells)) = &grid.head {
        let marked = (grid.marked.0..=grid.marked.1).contains(number);
        over = over.push(line(Some(*number), cells, !marked, marked));
    }
    let mut rows = column![];
    for (number, cells) in &grid.rows {
        let marked = (grid.marked.0..=grid.marked.1).contains(number);
        rows = rows.push(line(Some(*number), cells, false, marked));
    }
    let table = column![
        over,
        container(space().height(1))
            .width(Length::Fixed(total))
            .style(theme::hairline),
        scrollable(rows)
            .width(Length::Fixed(total))
            .height(Length::Fill)
            .style(theme::subtle_scrollable)
            .id(Id::new("grid-rows")),
    ]
    .width(Length::Fixed(total));
    let mut all = column![
        text(&grid.title).size(13).style(theme::secondary_text),
        scrollable(table)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::default()
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::subtle_scrollable)
            .id(Id::new("grid")),
    ]
    .spacing(8)
    .height(Length::Fill);
    // the whole text of the cell that was pressed, which a tip has
    // no room for and does not scroll
    let whole = pressed.and_then(|(row, column)| Some((row, column, grid.cell(row, column)?)));
    if let Some((row, column, said)) = whole {
        all = all.push(
            container(
                column![
                    row![
                        text(grid.named(row, column))
                            .size(12)
                            .style(theme::secondary_text),
                        space().width(Length::Fill),
                        button(text("Close cell").size(11))
                            .padding([2, 8])
                            .style(theme::ghost_button(false))
                            .on_press(Message::CloseCell),
                    ]
                    .align_y(Alignment::Center),
                    container(
                        scrollable(
                            container(text(said).size(12).wrapping(text::Wrapping::WordOrGlyph))
                                .width(Length::Fill)
                                .padding(Padding::ZERO.right(14)),
                        )
                        .width(Length::Fill)
                        .style(theme::subtle_scrollable)
                        .id(Id::new("grid-cell")),
                    )
                    .max_height(WHOLE),
                ]
                .spacing(6),
            )
            .padding([8, 12])
            .width(Length::Fill)
            .style(theme::card),
        );
    }
    if grid.cut {
        all = all.push(
            text("The file has more rows or columns than are shown here.")
                .size(11)
                .style(theme::muted_text),
        );
    }
    all.into()
}

/// Full document preview pane used in both Search and Browser views.
fn document_preview<'a>(
    record: Option<&'a Row>,
    closable: bool,
    show_score: bool,
    evidence: Option<Evidence<'a>>,
    read: Read<'a>,
) -> El<'a> {
    let body: El = match record {
        None => container(
            column![
                icon(Icon::List, 24.0, Tone::Muted),
                text("Select a record to inspect its contents.")
                    .size(13)
                    .style(theme::muted_text),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into(),
        Some(r) => {
            let mut head = row![
                title(r.title(), 16.0)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if show_score {
                head = head.push(
                    text(work::score_text(
                        r.score,
                        evidence.as_ref().and_then(|e| e.least),
                    ))
                    .font(theme::MONO)
                    .size(13)
                    .style(theme::accent_text),
                );
            }
            if closable {
                head = head.push(icon_btn(
                    Icon::Close,
                    15.0,
                    Tone::Secondary,
                    "Close preview",
                    "close-preview",
                    false,
                    Some(Message::ClosePreview),
                ));
            }

            let tags = r.tags();
            // metadata items wrap cleanly as plain text separated by middots,
            // so only real action buttons have frames
            let meta_items = inline_meta(tags.iter().take(6).cloned(), 13.0);
            let mut acts = row![].spacing(6).align_y(Alignment::Center);
            // a picture is zoomed in either view; the excerpt and the
            // file are of a search
            let zoom = read.picture.is_some().then(|| {
                action(
                    Icon::Search,
                    if read.zoomed { "Fit" } else { "Zoom" },
                    read.zoomed,
                    "zoom-picture",
                    Message::Zoom(!read.zoomed),
                )
            });
            if evidence.is_none()
                && let Some(zoom) = zoom
            {
                acts = acts.push(zoom);
            } else if let Some(e) = evidence {
                if r.text.is_some() {
                    acts = acts.push(action(
                        if e.copied { Icon::Check } else { Icon::Copy },
                        if e.copied { "Copied" } else { "Copy" },
                        e.copied,
                        "copy-excerpt",
                        Message::CopyExcerpt,
                    ));
                }
                if let Some(zoom) = zoom {
                    acts = acts.push(zoom);
                }
                if e.opens {
                    acts = acts.push(action(
                        Icon::Folder,
                        "Open file",
                        false,
                        "open-file",
                        Message::OpenFile,
                    ));
                }
            }
            let meta = row![container(meta_items.wrap()).width(Length::Fill), acts]
                .spacing(6)
                .align_y(Alignment::Center);

            // prose is wrapped at the width of the pane, and any
            // other text has its lines as its file has them, which
            // the pane scrolls sideways for
            let grid = match read.shown {
                Some(Shown::Grid(grid)) => Some(grid),
                _ => None,
            };
            let content: El = match (read.picture, r.shown()) {
                // the cells of a sheet or of a table, once they
                // were read: the text of the record until then
                _ if grid.is_some() => {
                    grid.map_or_else(|| space().into(), |g| grid_view(g, read.cell))
                }
                // a passage of a document under its heading, its
                // paragraphs wrapped at the width of the pane
                _ if r.passage().is_some() => {
                    let (heading, body) = r.passage().unwrap_or_default();
                    let mut passage = column![].spacing(10);
                    if !heading.is_empty() {
                        passage = passage.push(
                            text(heading.to_string())
                                .size(17)
                                .wrapping(text::Wrapping::WordOrGlyph),
                        );
                    }
                    for paragraph in body.lines().filter(|l| !l.trim().is_empty()) {
                        passage =
                            passage.push(text(paragraph.to_string()).size(14).line_height(1.5));
                    }
                    scrollable(container(passage).padding(Padding {
                        top: 4.0,
                        right: 14.0,
                        bottom: 4.0,
                        left: 0.0,
                    }))
                    .height(Length::Fill)
                    .width(Length::Fill)
                    .style(theme::subtle_scrollable)
                    .id(Id::new("passage"))
                    .into()
                }
                // a picture fitted to the pane with its proportions,
                // or zoomed by the wheel and panned by the pointer
                (Some(picture), _) if read.zoomed => image::viewer(picture.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .max_scale(16.0)
                    .into(),
                (Some(picture), _) => container(
                    image(picture.clone())
                        .content_fit(iced::ContentFit::ScaleDown)
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into(),
                (None, Some((prose, true))) => scrollable(
                    container(text(prose).size(14).line_height(1.5)).padding(Padding {
                        top: 4.0,
                        right: 14.0,
                        bottom: 4.0,
                        left: 0.0,
                    }),
                )
                .height(Length::Fill)
                .width(Length::Fill)
                .style(theme::subtle_scrollable)
                .into(),
                // a picture has no text, nor has a scene of a
                // video, and says so only if nothing is read or was
                // said of it
                (None, Some((none, _)))
                    if none.is_empty()
                        && matches!(r.kind(), work::Kind::Picture | work::Kind::Scene) =>
                {
                    space().height(Length::Fill).into()
                }
                (None, Some((code, false))) => scrollable(
                    container(
                        text(code)
                            .font(theme::MONO)
                            .size(13)
                            .line_height(1.45)
                            .wrapping(text::Wrapping::None),
                    )
                    .padding(Padding {
                        top: 4.0,
                        right: 14.0,
                        bottom: 14.0,
                        left: 0.0,
                    }),
                )
                .direction(scrollable::Direction::Both {
                    vertical: scrollable::Scrollbar::default(),
                    horizontal: scrollable::Scrollbar::default(),
                })
                .height(Length::Fill)
                .width(Length::Fill)
                .style(theme::subtle_scrollable)
                .into(),
                (None, None) => container(
                    text("The index keeps no text for this record.")
                        .size(13)
                        .style(theme::muted_text),
                )
                .height(Length::Fill)
                .into(),
            };

            let mut col = column![head].spacing(10);
            if !tags.is_empty() || evidence.is_some() {
                col = col.push(meta);
            }
            if let Some(unread) = evidence.and_then(|e| e.unread) {
                col = col.push(notice(
                    format!(
                        "The index has not {} of this file, which could not be read.",
                        work::pages(unread)
                    ),
                    BannerKind::Danger,
                ));
            }
            // what is said of a preview that is read from the index:
            // that it is on its way, or why there is none, over the
            // text and the place the record has in any case
            let said = match (read.reading, read.shown) {
                // the frame of a scene is of the video in the
                // directory, and not of the index
                (true, None) if r.kind() == work::Kind::Scene => {
                    Some("Reading the frame from the video\u{2026}".to_string())
                }
                (true, None) => Some("Reading the preview from the index\u{2026}".to_string()),
                (_, Some(Shown::Missing(why))) => Some(why.clone()),
                _ => None,
            };
            if let Some(said) = said {
                col = col.push(
                    text(said)
                        .size(13)
                        .line_height(1.4)
                        .style(theme::secondary_text),
                );
            }
            column![
                container(col).padding(Padding {
                    top: 14.0,
                    right: SIDE,
                    bottom: 14.0,
                    left: SIDE,
                }),
                h_rule(),
                container(content)
                    .padding(Padding {
                        top: 14.0,
                        right: 10.0,
                        bottom: 10.0,
                        left: SIDE,
                    })
                    .height(Length::Fill),
            ]
            .height(Length::Fill)
            .into()
        }
    };

    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::preview_panel)
        .into()
}

/// What a tool says where it needs a source and none is open.
fn need_target_card<'a>(said: &'a str, description: &'a str, dir_only: bool) -> El<'a> {
    let mut actions = row![
        button(face(Icon::FolderPlus, Tone::OnAccent, "Open folder"))
            .padding([9, 14])
            .style(theme::accent_button)
            .on_press(Message::PickDirectory),
    ]
    .spacing(8);

    if !dir_only {
        actions = actions.push(
            button(face(Icon::FilePlus, Tone::Secondary, "Open index file"))
                .padding([9, 14])
                .style(theme::secondary_button)
                .on_press(Message::PickFile),
        );
    }
    opening(said, description, actions.into())
}

/// The beginning of a view that has nothing to list yet: what it is
/// for, and what can be done.
fn opening<'a>(
    said: impl text::IntoFragment<'a>,
    description: impl text::IntoFragment<'a>,
    under: El<'a>,
) -> El<'a> {
    scrollable(
        container(
            column![
                title(said, 34.0).line_height(1.2),
                text(description)
                    .size(15)
                    .line_height(1.45)
                    .style(theme::secondary_text),
                space().height(16),
                under,
            ]
            .spacing(10)
            .max_width(640),
        )
        .padding([44.0, SIDE])
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::subtle_scrollable)
    .into()
}

/// How many records of a search are listed: those below the least
/// score too, once they were asked for.
fn listed(turn: &Turn, found: &Found) -> usize {
    match turn.below_shown {
        true => found.rows.len() + found.below.len(),
        false => found.rows.len(),
    }
}

/// The name of a picture that was asked with.
fn picture_name(pic: &work::QueryPicture) -> String {
    target_name(&pic.path)
}

impl App {
    /// What the preview of the record in view has that is read from
    /// the index.
    fn read(&self) -> Read<'_> {
        Read {
            reading: self.previewing().is_some() && self.shown().is_none(),
            shown: self.shown(),
            picture: self.picture(),
            zoomed: self.zoomed,
            cell: self.cell,
        }
    }

    /// How often a light passes over a word: never where the settings
    /// ask for no movement.
    fn pace(&self, pace: Pace) -> Pace {
        if self.settings.still {
            Pace::Still
        } else {
            pace
        }
    }

    /// What is being done, its verb with the light over it: a path
    /// after it stays as it is.
    fn working<'a>(&self, what: &'a str) -> El<'a> {
        let (verb, rest) = what.split_once(' ').unwrap_or((what, ""));
        let pace = self.pace(Pace::Busy);
        if rest.is_empty() {
            return glow(format!("{verb}..."), 13.0, pace);
        }
        row![
            glow(verb, 13.0, pace),
            text(format!("{rest}..."))
                .size(13)
                .style(theme::secondary_text),
        ]
        .spacing(4)
        .into()
    }

    pub fn view(&self) -> El<'_> {
        // the sidebar and its rule have their two places whether
        // they are shown or not, so that what is beside them keeps
        // what it has: the place of the feed, the keys of an input
        let mut root = row![].height(Length::Fill).width(Length::Fill);
        root = match self.sidebar_open {
            true => root.push(self.view_sidebar()).push(v_rule()),
            false => root.push(space().width(0)).push(space().width(0)),
        };

        let content: El = match self.settings.tab {
            Tab::Search => self.view_chat(),
            Tab::Index => self.view_index(),
            Tab::Browser => self.view_browser(),
            Tab::Build => self.view_build(),
            Tab::Mcp => self.view_mcp(),
        };

        let main = column![
            self.view_topbar(),
            h_rule(),
            // a place of its own, whether or not something failed, so
            // that the view under it keeps what it has
            container(self.view_failure().unwrap_or_else(|| space().into())),
            container(content).width(Length::Fill).height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        root = root.push(main);

        let window = container(root)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::canvas_bg);
        // the window is the first of the stack with a popup or without,
        // so that it keeps what it has
        stack![window]
            .push(self.naming.as_ref().map(|n| {
                opaque(
                    container(self.view_naming(n))
                        .center(Length::Fill)
                        .padding(SIDE)
                        .style(theme::shade),
                )
            }))
            .into()
    }

    /// The popup that asks for the index of a repository. It stays
    /// while the run goes, which it says and stops, and after one that
    /// failed, with what was written into it.
    fn view_naming<'a>(&'a self, n: &'a Naming) -> El<'a> {
        let can_run = !self.busy();
        let named = !n.of.from.trim().is_empty();
        let mut inputs = column![
            column![
                text("Address or path of the repository")
                    .size(13)
                    .style(theme::secondary_text),
                text_input("https://github.com/nighttware/aildb", &n.of.from)
                    .id(Id::new(REPOSITORY))
                    .on_input(Message::RepositoryFrom)
                    .padding([9, 11])
                    .size(13)
                    .style(theme::field_input),
            ]
            .spacing(6),
            file_field(
                "File of the index",
                "/path/to/repository.aildb",
                &n.of.out,
                Message::RepositoryOut,
                Message::PickRepositoryOut,
                "pick-repository-out",
            ),
            file_field(
                "GGUF model file",
                "/path/to/model.gguf",
                &n.asked.model,
                Message::RepositoryModel,
                Message::PickRepositoryModel,
                "pick-repository-model",
            ),
        ]
        .spacing(14);
        // the model that is offered comes with its own
        if n.other_model() {
            inputs = inputs.push(
                row![
                    field(
                        "Document prefix",
                        "search_document: ",
                        &n.asked.document_prefix,
                        Message::RepositoryDocument
                    )
                    .width(Length::Fill),
                    field(
                        "Query prefix",
                        "search_query: ",
                        &n.asked.query_prefix,
                        Message::RepositoryQuery
                    )
                    .width(Length::Fill),
                ]
                .spacing(8),
            );
        }
        inputs = inputs.push(
            text(
                "Git has to be installed. It fetches the last commit of the repository's own \
                 branch. A name or a password in an address of HTTP is not kept.",
            )
            .size(12)
            .line_height(1.4)
            .style(theme::muted_text),
        );
        if let Status::Failed(why) = &self.status {
            inputs = inputs.push(
                container(notice(why.as_str(), BannerKind::Danger))
                    .id(Id::new("repository-failed")),
            );
        }
        // a run that wrote the index closes the popup
        if let Status::Done(what) = &self.status {
            inputs = inputs.push(
                container(notice(what.as_str(), BannerKind::Neutral))
                    .id(Id::new("repository-stopped")),
            );
        }
        match (self.progress, &self.stop) {
            (Some(p), _) => inputs = inputs.push(counted(p)),
            // nothing is counted while git fetches
            (None, Some(_)) => {
                inputs = inputs.push(
                    text("Git fetches the last commit.")
                        .size(13)
                        .style(theme::secondary_text),
                );
            }
            (None, None) => {}
        }
        let away: El = match &self.stop {
            Some(_) => button(title("Stop", 14.0))
                .padding([9, 16])
                .style(theme::secondary_button)
                .on_press(Message::StopIndex)
                .into(),
            None => button(title("Cancel", 14.0))
                .padding([9, 16])
                .style(theme::secondary_button)
                .on_press_maybe(can_run.then_some(Message::CloseRepository))
                .into(),
        };
        let bar = row![
            space().width(Length::Fill),
            container(away).id(Id::new("close-repository")),
            container(
                button(title("Index repository", 14.0))
                    .padding([9, 16])
                    .style(theme::accent_button)
                    .on_press_maybe((can_run && named).then_some(Message::RunRepository)),
            )
            .id(Id::new("run-repository")),
        ]
        .spacing(8);
        container(column![
            container(title("Index a Git repository", 17.0)).padding([16, 20]),
            h_rule(),
            scrollable(container(inputs).padding([18, 20])).style(theme::subtle_scrollable),
            h_rule(),
            container(bar).padding([14, 20]),
        ])
        .max_width(600)
        .style(theme::card)
        .id(Id::new("repository"))
        .into()
    }

    /// Why what was asked for in this view failed, whole: its cause is
    /// often after a long path. A turn that failed says it itself.
    fn view_failure(&self) -> Option<El<'_>> {
        let Status::Failed(why) = self.shown_status() else {
            return None;
        };
        // the popup says it
        if self.naming.is_some() {
            return None;
        }
        let turn = self.turns.last().map(|t| &t.outcome);
        if self.settings.tab == Tab::Search
            && matches!(turn, Some(TurnOutcome::Error(said)) if said == why)
        {
            return None;
        }
        Some(
            column![
                container(
                    scrollable(
                        container(notice(why.as_str(), BannerKind::Danger)).padding([12.0, SIDE]),
                    )
                    .width(Length::Fill)
                    .style(theme::subtle_scrollable)
                    .id(Id::new("failure")),
                )
                .max_height(FAILURE),
                h_rule(),
            ]
            .into(),
        )
    }

    fn view_topbar(&self) -> El<'_> {
        let mut left = row![].spacing(10).align_y(Alignment::Center);

        if !self.sidebar_open {
            left = left.push(icon_btn(
                Icon::PanelLeft,
                16.0,
                Tone::Secondary,
                "Show sidebar",
                "toggle-sidebar",
                false,
                Some(Message::ToggleSidebar),
            ));
            left = left.push(
                row![icon(Icon::Brand, 20.0, Tone::Accent), title("aildb", 17.0)]
                    .spacing(8)
                    .align_y(Alignment::Center),
            );
            left = left.push(space().width(6));
        }

        left = match self.target() {
            Some(target) => left
                .push(title(target_name(target), 14.0).wrapping(text::Wrapping::None))
                .push(
                    text(target.display().to_string())
                        .font(theme::MONO)
                        .size(12)
                        .style(theme::muted_text)
                        .wrapping(text::Wrapping::None),
                ),
            None => left.push(text("No source selected").size(14).style(theme::muted_text)),
        };

        let right: El = match self.shown_status() {
            Status::Idle => space().into(),
            Status::Working(what) => self.working(what),
            Status::Done(what) => text(what.as_str())
                .size(13)
                .style(theme::secondary_text)
                .wrapping(text::Wrapping::None)
                .into(),
            // which is said whole under the bar (`view_failure`)
            Status::Failed(_) => space().into(),
        };

        container(
            row![
                container(left).width(Length::Fill).clip(true),
                container(right).max_width(560).clip(true),
            ]
            .align_y(Alignment::Center)
            .spacing(16),
        )
        .padding([0.0, SIDE])
        .height(BAR)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    }

    /// The tools, then the sources, and at the bottom the switch of
    /// the palette and the two versions.
    fn view_sidebar(&self) -> El<'_> {
        let header = container(
            row![
                icon(Icon::Brand, 24.0, Tone::Accent),
                title("aildb", 20.0),
                space().width(Length::Fill),
                icon_btn(
                    Icon::PanelLeft,
                    16.0,
                    Tone::Secondary,
                    "Hide sidebar",
                    "toggle-sidebar",
                    false,
                    Some(Message::ToggleSidebar),
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding(Padding {
            top: 0.0,
            right: 10.0,
            bottom: 0.0,
            left: 20.0,
        })
        .height(BAR)
        .align_y(Alignment::Center);

        let nav = |kind: Icon, said, active: bool| {
            let tone = match active {
                true => Tone::Accent,
                false => Tone::Secondary,
            };
            row![icon(kind, 16.0, tone), said]
                .spacing(11)
                .align_y(Alignment::Center)
        };
        let weight = |active: bool| match active {
            true => theme::MEDIUM,
            false => theme::SANS,
        };

        let mut tools = column![].spacing(2);
        for tab in Tab::ALL {
            let active = self.settings.tab == tab;
            let tab_icon = match tab {
                Tab::Search => Icon::Search,
                Tab::Index => Icon::Index,
                Tab::Browser => Icon::List,
                Tab::Build => Icon::Hammer,
                Tab::Mcp => Icon::Plug,
            };
            let said = text(tab.name()).size(14).font(weight(active));
            tools = tools.push(
                button(nav(tab_icon, said.into(), active))
                    .padding([9, 12])
                    .width(Length::Fill)
                    .style(theme::nav_item(active))
                    .on_press(Message::Tab(tab)),
            );
        }

        let sources_header = row![
            text("Sources").size(13).style(theme::secondary_text),
            space().width(Length::Fill),
            icon_btn(
                Icon::Branch,
                15.0,
                match self.busy() {
                    true => Tone::Muted,
                    false => Tone::Secondary,
                },
                "Index a Git repository",
                "add-repository",
                false,
                (!self.busy()).then_some(Message::OpenRepository),
            ),
            icon_btn(
                Icon::FolderPlus,
                15.0,
                Tone::Secondary,
                "Open folder",
                "add-dir",
                false,
                Some(Message::PickDirectory),
            ),
            icon_btn(
                Icon::FilePlus,
                15.0,
                Tone::Secondary,
                "Open index file",
                "add-file",
                false,
                Some(Message::PickFile),
            ),
            icon_btn(
                Icon::Terminal,
                15.0,
                if self.path_input_open {
                    Tone::Accent
                } else {
                    Tone::Secondary
                },
                "Enter path",
                "toggle-path",
                self.path_input_open,
                Some(Message::TogglePathEntry),
            ),
        ]
        .align_y(Alignment::Center);

        let mut target_list = column![].spacing(2);
        if self.settings.targets.is_empty() {
            target_list = target_list.push(
                container(
                    text("Open a folder or .aildb file to start searching.")
                        .size(13)
                        .style(theme::muted_text),
                )
                .padding([6, 12]),
            );
        }
        for (idx, t) in self.settings.targets.iter().enumerate() {
            let active = self.target() == Some(t.path.as_path());
            let kind_icon = if t.is_directory() {
                Icon::Folder
            } else {
                Icon::Database
            };
            let pin_icon = if t.pinned { Icon::PinFilled } else { Icon::Pin };
            let pin_tone = if t.pinned { Tone::Accent } else { Tone::Muted };
            let name = text(target_name(&t.path))
                .size(14)
                .font(weight(active))
                .wrapping(text::Wrapping::None)
                .width(Length::Fill);
            target_list = target_list.push(
                row![
                    button(nav(kind_icon, name.into(), active))
                        .padding(Padding {
                            top: 9.0,
                            right: 4.0,
                            bottom: 9.0,
                            left: 12.0,
                        })
                        .clip(true)
                        .width(Length::Fill)
                        .style(theme::nav_item(active))
                        .on_press(Message::Open(t.path.clone())),
                    icon_btn(
                        pin_icon,
                        13.0,
                        pin_tone,
                        if t.pinned { "Unpin" } else { "Pin" },
                        format!("pin-{idx}"),
                        false,
                        Some(Message::Pin(t.path.clone())),
                    ),
                    danger_icon_btn(
                        Icon::Close,
                        13.0,
                        "Remove from list",
                        format!("remove-{idx}"),
                        Message::Remove(t.path.clone()),
                    ),
                ]
                .align_y(Alignment::Center),
            );
        }

        let mut sources = column![container(sources_header).padding(Padding {
            top: 8.0,
            right: 0.0,
            bottom: 4.0,
            left: 12.0,
        })];
        if self.path_input_open {
            sources = sources.push(
                container(
                    row![
                        text_input("/path/to/folder or .aildb", &self.entry)
                            .id(Id::new("path-input"))
                            .on_input(Message::Entry)
                            .on_submit(Message::AddEntry)
                            .padding([7, 9])
                            .size(12)
                            .style(theme::field_input)
                            .width(Length::Fill),
                        icon_btn(
                            Icon::Check,
                            14.0,
                            Tone::Accent,
                            "Open path",
                            "submit-path",
                            false,
                            Some(Message::AddEntry),
                        ),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::ZERO.bottom(8)),
            );
        }
        sources = sources.push(
            scrollable(target_list)
                .height(Length::Fill)
                .style(theme::subtle_scrollable),
        );

        let (theme_icon, theme_name) = match self.settings.light {
            true => (Icon::Moon, "Dark mode"),
            false => (Icon::Sun, "Light mode"),
        };
        let theme_toggle = container(
            button(nav(
                theme_icon,
                glow(theme_name, 14.0, self.pace(Pace::Idle)),
                false,
            ))
            .padding([9, 12])
            .width(Length::Fill)
            .style(theme::ghost_button(false))
            .on_press(Message::Light(!self.settings.light)),
        )
        .id(Id::new("toggle-theme"));

        let [this, engine] = crate::versions();
        let versions = container(
            column![
                text(this).size(11).style(theme::muted_text),
                text(engine).size(11).style(theme::muted_text),
            ]
            .spacing(2),
        )
        .padding([4, 12])
        .id(Id::new("versions"));

        let side = column![
            header,
            container(tools).padding(Padding {
                top: 8.0,
                right: 10.0,
                bottom: 14.0,
                left: 10.0,
            }),
            h_rule(),
            container(sources).padding([0, 10]).height(Length::Fill),
            h_rule(),
            container(column![theme_toggle, versions]).padding(Padding {
                top: 8.0,
                right: 10.0,
                bottom: 10.0,
                left: 10.0,
            }),
        ];

        container(side)
            .width(SIDEBAR)
            .height(Length::Fill)
            .style(theme::sidebar)
            .into()
    }

    /// Search: what was asked and found, one question under another,
    /// or what is open while nothing was asked; the bar of the question
    /// under either, in one place; and the preview at the right once a
    /// record is chosen.
    fn view_chat(&self) -> El<'_> {
        let body: El = if self.turns.is_empty() {
            self.view_chat_welcome()
        } else {
            responsive(move |seen| {
                let mut feed = column![].spacing(FEED_GAP).width(Length::Fill);
                if self.kept_sources() > 0
                    && let Some(t) = self.target()
                {
                    feed = feed.push(
                        container(
                            text(format!(
                                "The questions asked of {} since the window was opened. Each \
                                 source keeps its own, and has them back when it is opened again.",
                                target_name(t)
                            ))
                            .size(12)
                            .style(theme::muted_text),
                        )
                        .padding(Padding {
                            top: 14.0,
                            right: SIDE,
                            bottom: 0.0,
                            left: SIDE,
                        }),
                    );
                }
                for (turn_idx, turn) in self.turns.iter().enumerate() {
                    // the question asked last can be at the top of the
                    // feed; the first of all is there by itself
                    let last = turn_idx > 0 && turn_idx + 1 == self.turns.len();
                    let least = if last { seen.height - FEED_END } else { 0.0 };
                    feed = feed.push(
                        container(self.view_turn(turn_idx, turn, least)).id(feed::turn(turn_idx)),
                    );
                }
                scrollable(container(feed).padding(Padding::ZERO.bottom(FEED_END)))
                    .id(Id::new(FEED))
                    .on_scroll(|v| {
                        Message::Scrolled(Place {
                            offset: v.absolute_offset().y,
                            height: v.bounds().height,
                            content: v.content_bounds().height,
                        })
                    })
                    .height(Length::Fill)
                    .width(Length::Fill)
                    .style(theme::subtle_scrollable)
                    .into()
            })
            .into()
        };

        // the preview comes after what was found, which does not lose
        // its place when it appears, and the bar is under both
        let mut found = row![
            container(body)
                .height(Length::Fill)
                .width(Length::FillPortion(6))
        ]
        .height(Length::Fill)
        .width(Length::Fill);
        let selected = self.selected_row();
        if self.preview_open
            && let Some(record) = selected
        {
            let evidence = Evidence {
                copied: self.excerpt_copied,
                opens: record.path().is_some() && self.target().is_some_and(|t| t.is_dir()),
                unread: self.selected_found().and_then(|f| f.unread(record)),
                least: self.selected_found().and_then(|f| f.least),
            };
            found = found.push(v_rule()).push(
                container(document_preview(
                    selected,
                    true,
                    true,
                    Some(evidence),
                    self.read(),
                ))
                .width(Length::FillPortion(5))
                .height(Length::Fill),
            );
        }
        column![found, strong_rule(), self.view_composer()]
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
    }

    /// The source that is open, before anything is asked of it: what
    /// its index has, once its file was checked, and what can be done.
    fn view_chat_welcome(&self) -> El<'_> {
        let Some(target) = self.target() else {
            return need_target_card(
                "What would you like to find?",
                "Open a folder or index file, or paste its path below to begin.",
                false,
            );
        };
        let name = target_name(target);
        let directory = target.is_dir();
        if directory && self.unindexed() {
            return opening(
                format!("{name} has no index yet"),
                "A directory is searched once it has an index, which the Index view makes.",
                self.to_index_button(),
            );
        }

        let mut figures = column![];
        for shown in ["Records", "Model", "Scores", "Size"] {
            let said = self.browsed.report.iter().find(|(name, _)| name == shown);
            if let Some((name, value)) = said {
                figures = figures.push(h_rule()).push(
                    row![
                        text(name).size(14).style(theme::secondary_text).width(170),
                        text(value)
                            .font(theme::MONO)
                            .size(13)
                            .wrapping(text::Wrapping::WordOrGlyph)
                            .width(Length::Fill),
                    ]
                    .padding([10, 0]),
                );
            }
        }
        if !self.browsed.report.is_empty() {
            figures = figures.push(h_rule()).push(space().height(24));
        }

        let mut actions = row![
            button(face(Icon::List, Tone::Secondary, "Browse the records"))
                .padding([9, 14])
                .style(theme::secondary_button)
                .on_press(Message::Tab(Tab::Browser)),
        ]
        .spacing(8);
        if directory || self.repository_of.is_some() {
            let can_run = !self.busy();
            let tone = if can_run {
                Tone::Secondary
            } else {
                Tone::Muted
            };
            actions = actions.push(
                container(
                    button(face(Icon::Index, tone, "Index again"))
                        .padding([9, 14])
                        .style(theme::secondary_button)
                        .on_press_maybe(can_run.then_some(Message::IndexAgain)),
                )
                .id(Id::new("index-again")),
            );
        }

        let (said, description) = match (directory, self.in_words) {
            (true, _) => (
                format!("Search {name}"),
                "Ask in natural language to retrieve matching passages from this directory.",
            ),
            (false, true) => (
                format!("Search {name}"),
                "Ask in natural language to retrieve matching passages from this index, which is \
                 searched as it is.",
            ),
            (false, false) => (
                format!("Query {name}"),
                "Enter comma-separated vector coordinates to search this index file.",
            ),
        };
        opening(said, description, column![figures, actions].into())
    }

    /// The button that opens the Index view, for a directory that
    /// has no index.
    fn to_index_button(&self) -> El<'_> {
        container(
            button(face(Icon::Index, Tone::OnAccent, "Open Index"))
                .padding([9, 14])
                .style(theme::accent_button)
                .on_press(Message::Tab(Tab::Index)),
        )
        .id(Id::new("to-index"))
        .into()
    }

    /// The bar at the bottom: the source that is asked, the question
    /// and its button, and under them what else a search takes.
    fn view_composer(&self) -> El<'_> {
        let directory = self.target().is_some_and(|t| t.is_dir());
        let placeholder = match self.target() {
            Some(_) if self.in_words && self.asked.image.is_some() => {
                "Press Enter or Search to match this picture, or type words instead..."
            }
            Some(_) if self.in_words && self.directory_images => {
                "Ask in words, or pick or drop a picture..."
            }
            Some(_) if self.in_words => "Ask in words...",
            Some(_) => "Enter vector values, separated by commas...",
            None => "Paste a folder or index path...",
        };

        let input = text_input(placeholder, &self.asked.query)
            .id(Id::new(COMPOSER))
            .on_input(Message::Query)
            .on_submit(Message::Search)
            .padding([7, 0])
            .size(16)
            .style(theme::composer_input);

        // the input is the second of its row whether a source is open
        // or not, and so keeps the keys when one is opened from it
        let source = match self.target() {
            Some(t) => container(
                text(target_name(t))
                    .font(theme::MONO)
                    .size(14)
                    .style(theme::accent_text)
                    .wrapping(text::Wrapping::None),
            )
            .max_width(220)
            .clip(true)
            .padding(Padding::ZERO.right(12)),
            None => container(space()),
        };
        let can_send = !self.busy();
        let send_btn = container(
            button(title("Search", 14.0))
                .padding([9, 16])
                .style(theme::accent_button)
                .on_press_maybe(can_send.then_some(Message::Search)),
        )
        .padding(Padding::ZERO.left(12))
        .id(Id::new("send-query"));
        let ask = row![source, input, send_btn].align_y(Alignment::Center);

        // what else a search takes, each a word with its icon
        let extra = |kind: Icon, label: String, active: bool, msg: Option<Message>| {
            let tone = match (active, &msg) {
                (true, _) => Tone::Accent,
                (false, Some(_)) => Tone::Secondary,
                (false, None) => Tone::Muted,
            };
            button(
                row![icon(kind, 14.0, tone), text(label).size(13)]
                    .spacing(7)
                    .align_y(Alignment::Center),
            )
            .padding([6, 8])
            .style(theme::ghost_button(false))
            .on_press_maybe(msg)
        };

        let mut toolbar = row![
            container(extra(
                Icon::Plus,
                "New search".to_string(),
                false,
                Some(Message::NewSession)
            ))
            .id(Id::new("new-search")),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        if self.in_words {
            let enabled = self.directory_images && !self.busy();
            let tip = match self.directory_images {
                true => "Search by picture (PNG or JPEG)",
                false => "Add a projector in Index to search by picture",
            };
            toolbar = toolbar.push(
                tooltip(
                    container(extra(
                        Icon::Image,
                        "Picture".to_string(),
                        self.asked.image.is_some(),
                        enabled.then_some(Message::PickSearchImage),
                    ))
                    .id(Id::new("composer-pick-image")),
                    container(text(tip).size(12))
                        .padding([5, 9])
                        .style(theme::tooltip_box),
                    tooltip::Position::Top,
                )
                .gap(6),
            );
        }

        let set = self.asked.set();
        let custom_opts = !set.is_empty();
        // the button says what is set, by its name
        let options_label = match set.as_slice() {
            [] => "Options".to_string(),
            [(one, _)] => format!("{one} set"),
            [(one, _), (two, _)] => format!("{one}, {two} set"),
            more => format!("{} options set", more.len()),
        };
        toolbar = toolbar.push(
            container(extra(
                Icon::Sliders,
                options_label,
                self.options_open || custom_opts,
                Some(Message::ToggleOptions),
            ))
            .id(Id::new("toggle-options")),
        );
        // what is set is seen while the options are closed, beside the
        // word that clears it
        if custom_opts && !self.options_open {
            toolbar = toolbar.push(space().width(4)).push(
                inline_meta(set.iter().map(|(_, shown)| shown.clone()), 12.0).push(
                    container(
                        button(text("Clear").size(12).style(theme::accent_text))
                            .padding([3, 6])
                            .style(theme::ghost_button(false))
                            .on_press(Message::ClearOptions),
                    )
                    .id(Id::new("clear-options")),
                ),
            );
        }

        let mut bar = column![].spacing(8);

        if let Some(pic) = &self.asked.image {
            let clear_btn = container(
                button(icon(Icon::Close, 12.0, Tone::Secondary))
                    .padding(5)
                    .style(theme::ghost_button(false))
                    .on_press(Message::ClearSearchImage),
            )
            .id(Id::new("clear-search-image"));
            bar = bar.push(
                row![
                    self.asked_picture(pic, 40.0),
                    text(picture_name(pic)).size(13),
                    clear_btn
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }

        bar = bar.push(ask);

        if self.options_open {
            let mut opts = row![
                field("Results", "10", &self.asked.limit, Message::Limit).width(80),
                field(
                    "Filters",
                    "language=rust path^=src/",
                    &self.asked.filters,
                    Message::Filters
                )
                .width(Length::Fill),
                field("Recall", "exact", &self.asked.recall, Message::Recall).width(84),
                field("Least score", "any", &self.asked.least, Message::Least).width(96),
            ]
            .spacing(10)
            .align_y(Alignment::End);

            if directory {
                opts = opts.push(
                    container(check("No refresh", self.asked.stale, Message::Stale)).padding(
                        Padding {
                            top: 0.0,
                            right: 0.0,
                            bottom: 8.0,
                            left: 4.0,
                        },
                    ),
                );
            }
            bar = bar.push(h_rule()).push(opts);
        }

        // the icon of the first word is under the first letter of the
        // question
        let bar = column![
            container(bar).padding([0.0, SIDE]),
            container(toolbar).padding([0.0, SIDE - 8.0]),
        ]
        .spacing(8);

        container(bar)
            .padding(Padding {
                top: 12.0,
                right: 0.0,
                bottom: 10.0,
                left: 0.0,
            })
            .width(Length::Fill)
            .style(theme::composer)
            .into()
    }

    /// A picture that was asked with, small, or its icon until it was
    /// read.
    fn asked_picture<'a>(&'a self, pic: &'a work::QueryPicture, side: f32) -> El<'a> {
        match self.query_thumb(pic.id) {
            Some(h) => image(h.clone())
                .width(Length::Fixed(side))
                .height(Length::Fixed(side))
                .content_fit(iced::ContentFit::Contain)
                .into(),
            None => icon(Icon::Image, side / 2.0, Tone::Accent),
        }
    }

    /// A question and what was found for it, under a rule that parts it
    /// from the one before.
    fn view_turn<'a>(&'a self, turn_idx: usize, turn: &'a Turn, least: f32) -> El<'a> {
        let question: El<'a> = match &turn.image {
            Some(pic) => row![
                self.asked_picture(pic, 56.0),
                title(picture_name(pic), 20.0).wrapping(text::Wrapping::WordOrGlyph),
            ]
            .spacing(14)
            .align_y(Alignment::Center)
            .into(),
            None => title(turn.query.as_str(), 20.0)
                .wrapping(text::Wrapping::WordOrGlyph)
                .into(),
        };
        // what stays at the top of the feed over the records
        let question = column![]
            .push((turn_idx > 0).then(h_rule))
            .push(container(question).padding(Padding {
                top: 18.0,
                right: SIDE,
                bottom: 10.0,
                left: SIDE,
            }))
            .width(Length::Fill);

        let mut head = column![].spacing(6).width(Length::Fill);
        if !turn.set.is_empty() {
            head = head.push(inline_meta(
                turn.set.iter().map(|(_, shown)| shown.clone()),
                13.0,
            ));
        }
        // the device that this search was not on, whatever it found
        if let Some(note) = &turn.note {
            head = head.push(device_gone(note));
        }

        let mut under: Option<El> = None;
        head = match &turn.outcome {
            TurnOutcome::Searching => head.push(glow("Searching...", 13.0, self.pace(Pace::Busy))),
            TurnOutcome::Error(err) => head.push(notice(err.as_str(), BannerKind::Danger)),
            TurnOutcome::NoIndex => head.push(
                column![
                    text("This directory has no index yet, so nothing of it was searched.")
                        .size(14),
                    text(
                        "The Index view makes one: it reads the files, and a model turns \
                         their passages into vectors. Ask again when it is done."
                    )
                    .size(13)
                    .line_height(1.4)
                    .style(theme::secondary_text),
                    space().height(4),
                    self.to_index_button(),
                ]
                .spacing(6),
            ),
            TurnOutcome::Results(found) => {
                under = Some(self.view_records(turn_idx, turn, found));
                self.view_found(head, turn_idx, turn, found)
            }
        };

        let found = column![container(head).padding(Padding {
            top: 0.0,
            right: SIDE,
            bottom: 14.0,
            left: SIDE,
        })]
        .push(under)
        .width(Length::Fill);
        feed::topic(question, found, least).into()
    }

    /// What is said of a search under its question: how many records
    /// were found and by which model, what the refresh did, and what
    /// the index has not.
    fn view_found<'a>(
        &'a self,
        mut head: Column<'a, Message>,
        turn_idx: usize,
        turn: &'a Turn,
        found: &'a Found,
    ) -> Column<'a, Message> {
        let shown = listed(turn, found);
        head = head.push(match shown {
            0 => text("No matching records found.")
                .size(13)
                .style(theme::secondary_text)
                .into(),
            n => {
                let counted = format!("{n} matching {}", if n == 1 { "record" } else { "records" });
                let model = match found.model.as_str() {
                    "" => None,
                    m => Some(target_name(std::path::Path::new(m))),
                };
                El::from(inline_meta([counted].into_iter().chain(model), 13.0).wrap())
            }
        });

        if found.refresh == Refresh::Busy {
            head = head.push(notice(
                "Another program was writing the index, so it was not refreshed: these are of \
                 the index as it was published last.",
                BannerKind::Neutral,
            ));
        }

        // the files that the index has no record of because they
        // could not be read: said on the turn, which may have found
        // nothing for that
        let skipped = found.skipped_lines();
        if !skipped.is_empty() {
            head = head
                .push(notice(
                    work::could_not_be_read(skipped.len()),
                    BannerKind::Neutral,
                ))
                .push(unread_list(skipped, "search-unread"));
        }

        // the pictures that the index has no record of for the lack
        // of a projector: said on the turn, which may have found
        // nothing for that
        if found.images_skipped > 0 {
            head = head.push(notice(
                format!(
                    "{} Name one in the field of the projector of the Index view, and index the \
                     directory again.",
                    work::pictures_left_out(found.images_skipped)
                ),
                BannerKind::Neutral,
            ));
        }

        // the recordings and the videos of which the index has not
        // what is said, for the lack of a model of speech
        if found.speech_skipped > 0 {
            head = head.push(notice(
                format!(
                    "{} {}",
                    work::recordings_left_out(found.speech_skipped),
                    match work::hears() {
                        true =>
                            "Name one in the field of the model of speech of the Index view, and \
                             index the directory again.",
                        false => "This aildb-desktop was built without the engine of speech.",
                    }
                ),
                BannerKind::Neutral,
            ));
        }

        // the tracks of recordings and videos that the index has a
        // part of alone: a search finds nothing of the rest
        let tracks = found.incomplete_lines();
        if !tracks.is_empty() {
            head = head
                .push(notice(
                    work::not_read_whole(tracks.len()),
                    BannerKind::Neutral,
                ))
                .push(unread_list(tracks, "search-incomplete"));
        }

        // nothing is near enough: said, with the nearest of what is
        // below the least score within reach
        if !found.below.is_empty() && !turn.below_shown {
            let nearest = found.score(found.below[0].score);
            let said = match found.rows.len() {
                0 => format!(
                    "Nothing of this source scored the least that was asked for: the nearest \
                     record scored {nearest}. It may have no answer to this question."
                ),
                _ => format!(
                    "{} more scored below the least that was asked for, the nearest of them \
                     {nearest}.",
                    work::counted(found.below.len() as u64, "record")
                ),
            };
            head = head.push(
                column![
                    text(said).size(13).line_height(1.4),
                    container(
                        button(title("Show them anyway", 13.0))
                            .padding([6, 11])
                            .style(theme::secondary_button)
                            .on_press(Message::ShowBelow(turn_idx)),
                    )
                    .id(Id::from(format!("show-below-{turn_idx}"))),
                ]
                .spacing(8),
            );
        }
        head
    }

    /// The records of a search, a line of the list each: its rank, what
    /// it is and says, and its score, the ranks and the scores under one
    /// another. How a score is read is said once, under the last search.
    fn view_records<'a>(&'a self, turn_idx: usize, turn: &'a Turn, found: &'a Found) -> El<'a> {
        let mut list = column![].width(Length::Fill);
        let below = turn.below_shown.then_some(&found.below);
        for (row_idx, r) in found
            .rows
            .iter()
            .chain(below.into_iter().flatten())
            .enumerate()
        {
            list = list.push(h_rule());
            if row_idx == found.rows.len() {
                list = list
                    .push(
                        container(
                            text("Below the least score that was asked for:")
                                .size(13)
                                .style(theme::muted_text),
                        )
                        .padding([10.0, SIDE]),
                    )
                    .push(h_rule());
            }
            let selected = self.preview_open
                && self.active_turn == Some(turn_idx)
                && self.selected == Some(row_idx);
            let style = |other: fn(&iced::Theme) -> text::Style| match selected {
                true => theme::accent_text,
                false => other,
            };

            let mut said = column![title(r.title(), 15.0).wrapping(text::Wrapping::WordOrGlyph)]
                .spacing(3)
                .width(Length::Fill);
            let mut tags = r.tags();
            if let Some(unread) = found.unread(r) {
                tags.push(format!("{} not read", work::pages(unread)));
            }
            if !tags.is_empty() {
                tags.truncate(5);
                said = said.push(
                    text(tags.join("  \u{b7}  "))
                        .size(12)
                        .style(theme::muted_text),
                );
            }
            let snippet = r.text.as_deref().map(snippet).unwrap_or_default();
            if !snippet.is_empty() {
                // code has the letters of code
                let (font, size) = match r.prose() {
                    true => (theme::SANS, 13),
                    false => (theme::MONO, 12),
                };
                said = said.push(
                    text(snippet)
                        .font(font)
                        .size(size)
                        .line_height(1.45)
                        .style(theme::secondary_text),
                );
            }

            // a score that is written with all its digits takes the
            // room it needs
            let score = found.score(r.score);
            let room = match score.len() {
                ..=6 => Length::Fixed(52.0),
                _ => Length::Shrink,
            };
            let line = row![
                text(r.rank.to_string())
                    .font(theme::MONO)
                    .size(13)
                    .style(style(theme::muted_text))
                    .width(24)
            ]
            // a picture drawn small, once it was made so
            .push(self.thumb(r).map(|small| {
                image(small.clone())
                    .content_fit(iced::ContentFit::Contain)
                    .width(Length::Fixed(64.0))
                    .height(Length::Fixed(64.0))
            }))
            .push(said)
            .push(
                text(score)
                    .font(theme::MONO)
                    .size(13)
                    .style(style(theme::secondary_text))
                    .align_x(Alignment::End)
                    .width(room),
            )
            .spacing(10);
            list = list.push(
                button(line)
                    .padding([12.0, SIDE])
                    .width(Length::Fill)
                    .style(theme::result_row(selected))
                    .on_press(Message::SelectResult(turn_idx, row_idx)),
            );
        }
        // the search after it begins with a rule of its own
        if listed(turn, found) > 0 && turn_idx + 1 == self.turns.len() {
            list = list.push(h_rule()).push(
                container(
                    text(found.score_line())
                        .size(12)
                        .line_height(1.4)
                        .style(theme::muted_text),
                )
                .padding(Padding {
                    top: 11.0,
                    right: SIDE,
                    bottom: 0.0,
                    left: SIDE,
                }),
            );
        }
        list.into()
    }

    fn view_index(&self) -> El<'_> {
        let directory = self.target().is_some_and(|t| t.is_dir());
        let can_run = !self.busy();
        let of_repository = self.repository.is_some();
        if !directory && !of_repository {
            return need_target_card(
                "Index a directory",
                "Select or open a directory in the sidebar to build or refresh its local vector \
                 index.",
                true,
            );
        }
        let i = &self.indexing;
        // what it is of is asked for in the popup, and not here
        let (what, named, run) = match of_repository {
            true => ("repository", "Index Repository", "Index repository"),
            false => ("directory", "Index Directory", "Index directory"),
        };
        let mut parts = column![page_header(named, None, None)];

        // what the last run said, before the inputs of the next one
        if let Some(ran) = &self.summary {
            let mut said = column![].spacing(6);
            for sentence in ran.sentences() {
                said = said.push(text(sentence).size(13).line_height(1.4));
            }
            // the files that could not be read, each with why, in a
            // list of its own height, so that many of them leave the
            // sentences in view
            let unread = ran.unread();
            if !unread.is_empty() {
                said = said.push(unread_list(unread, "index-unread"));
            }
            // and the tracks of recordings and videos that were not
            // read whole, under a sentence of their own
            let tracks = ran.incomplete();
            if !tracks.is_empty() {
                said = said
                    .push(
                        text(work::not_read_whole(tracks.len()))
                            .size(13)
                            .line_height(1.4),
                    )
                    .push(unread_list(tracks, "index-incomplete"));
            }
            parts = parts.push(section(
                "Last run",
                container(said).id(Id::new("index-summary")),
            ));
        }

        if let Some(of) = &self.repository_of {
            let line = |said: String| {
                text(said)
                    .size(13)
                    .line_height(1.4)
                    .wrapping(text::Wrapping::WordOrGlyph)
            };
            let commit = match of.commit.as_str() {
                "" => "The index has a part of a commit: a run was stopped.".to_string(),
                commit => format!("The index is of the commit {commit}."),
            };
            parts = parts.push(section(
                "Repository",
                column![line(of.url.clone()), line(commit)].spacing(6),
            ));
        }

        let model = column![]
            .push(self.origin.line_of(what).map(|line| {
                container(
                    text(line)
                        .size(13)
                        .line_height(1.4)
                        .style(theme::secondary_text),
                )
                .id(Id::new("model-origin"))
            }))
            .push(file_field(
                "GGUF model file",
                "/path/to/model.gguf",
                &i.model,
                Message::Model,
                Message::PickModel,
                "pick-model",
            ))
            .push(file_field(
                "Projector of a model of images (optional)",
                "/path/to/mmproj.gguf",
                &i.projector,
                Message::Projector,
                Message::PickProjector,
                "pick-projector",
            ))
            // the model of speech is of an executable that hears:
            // neither it nor the projector is of the model of texts
            .push(work::hears().then(|| {
                file_field(
                    "Model of speech of whisper.cpp (optional)",
                    "/path/to/ggml-model.bin",
                    &i.speech_model,
                    Message::SpeechModel,
                    Message::PickSpeechModel,
                    "pick-speech-model",
                )
            }))
            .push(media_note().map(|note| {
                text(note)
                    .size(12)
                    .line_height(1.4)
                    .style(theme::muted_text)
            }))
            .push(
                row![
                    field(
                        "Document prefix",
                        "search_document: ",
                        &i.document_prefix,
                        Message::DocumentPrefix
                    )
                    .width(Length::Fill),
                    field(
                        "Query prefix",
                        "search_query: ",
                        &i.query_prefix,
                        Message::QueryPrefix
                    )
                    .width(Length::Fill),
                ]
                .spacing(8),
            )
            .spacing(14);

        let device = column![]
            .push(self.device_gone.as_deref().map(device_gone))
            .push(
                container(
                    pick_list(
                        self.devices.as_slice(),
                        self.device().cloned(),
                        Message::Device,
                    )
                    .text_size(14)
                    .padding([8, 11])
                    .width(Length::Fill)
                    .style(theme::choice)
                    .menu_style(theme::choice_menu),
                )
                .id(Id::new("device")),
            )
            .push(
                text(format!(
                    "The device that indexes this {what} and embeds the questions asked of it, \
                     of those the engine of this program computes on."
                ))
                .size(12)
                .line_height(1.4)
                .style(theme::muted_text),
            )
            .spacing(7);

        let chunks = column![
            row![
                field("Lines per chunk", "40", &i.lines, Message::Lines).width(150),
                field("Bytes per chunk", "1500", &i.bytes, Message::Bytes).width(150),
            ]
            .spacing(8),
            row![
                check("Keep text", i.store, Message::Store),
                check("Groups", i.groups, Message::Groups),
                check("8-bit integers", i.integers, Message::Integers),
            ]
            .spacing(24),
        ]
        .spacing(16);

        parts = parts
            .push(section("Embedding model", model))
            .push(section("Computed on", device))
            .push(section("Chunking and storage", chunks));

        let mut bar = row![
            button(title(run, 14.0))
                .padding([9, 16])
                .style(theme::accent_button)
                .on_press_maybe(can_run.then_some(Message::RunIndex)),
            button(title("Stop", 14.0))
                .padding([9, 16])
                .style(theme::secondary_button)
                .on_press_maybe(self.stop.as_ref().map(|_| Message::StopIndex)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        // how far a run is, beside the button that stops it
        if let Some(p) = self.progress {
            bar = bar.push(space().width(8)).push(counted(p));
        }
        // nothing is counted while git fetches
        if self.progress.is_none() && self.stop.is_some() && of_repository {
            bar = bar.push(space().width(8)).push(
                text(
                    "Git is asked for the last commit, and fetches it if the index is of another.",
                )
                .size(13)
                .style(theme::secondary_text),
            );
        }
        form(parts, bar.into())
    }

    fn view_browser(&self) -> El<'_> {
        if self.target().is_none() {
            return need_target_card(
                "Browse an index",
                "Open a directory or an .aildb file to verify integrity and inspect stored \
                 records.",
                false,
            );
        }
        let b = &self.browsed;
        let can_prev = !self.busy() && b.first > 0;
        let can_next = !self.busy() && b.first + b.records.len() < b.total;
        let turn = |kind: Icon, tip, id: &'static str, can: bool, next: bool| {
            let tone = if can { Tone::Secondary } else { Tone::Muted };
            let msg = can.then_some(Message::BrowsePage(next));
            icon_btn(kind, 15.0, tone, tip, id, false, msg)
        };

        let controls = row![
            button(face(
                Icon::Refresh,
                if self.busy() {
                    Tone::Muted
                } else {
                    Tone::Secondary
                },
                "Check file"
            ))
            .padding([7, 12])
            .style(theme::secondary_button)
            .on_press_maybe((!self.busy()).then_some(Message::Browse)),
            space().width(4),
            text(match b.records.len() {
                0 => String::new(),
                n => format!("{}\u{2013}{} of {}", b.first + 1, b.first + n, b.total),
            })
            .size(13)
            .style(theme::secondary_text),
            turn(
                Icon::ChevronLeft,
                "Previous page",
                "page-prev",
                can_prev,
                false
            ),
            turn(Icon::ChevronRight, "Next page", "page-next", can_next, true),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        column![
            page_header("Index Browser", None, Some(controls.into())),
            // what is said of the whole file has a part of the height at
            // the most, in which it is scrolled: however much it is, the
            // records are under it
            responsive(move |seen| {
                column![
                    container(
                        scrollable(
                            column![self.view_tending()]
                                .push((!b.report.is_empty()).then(|| stats_grid(&b.report)))
                        )
                        .id(Id::new("browser-about"))
                        .width(Length::Fill)
                        .style(theme::subtle_scrollable),
                    )
                    .max_height(seen.height * ABOUT),
                    strong_rule(),
                    self.view_browsed(),
                ]
                .into()
            }),
        ]
        .into()
    }

    /// The records of a page of the browser, and the one that is chosen
    /// beside them.
    fn view_browsed(&self) -> El<'_> {
        let b = &self.browsed;
        let selected = self.record.and_then(|i| b.records.get(i));
        let mut records = column![];
        for (i, r) in b.records.iter().enumerate() {
            let active = self.record == Some(i);
            records = records
                .push(
                    button(
                        row![
                            text(r.rank.to_string())
                                .font(theme::MONO)
                                .size(13)
                                .style(if active {
                                    theme::accent_text
                                } else {
                                    theme::muted_text
                                })
                                .align_x(Alignment::End)
                                .width(32),
                            text(r.name.as_str())
                                .font(theme::MONO)
                                .size(13)
                                .wrapping(text::Wrapping::None)
                                .width(Length::Fill),
                        ]
                        .spacing(14),
                    )
                    .padding(Padding {
                        top: 10.0,
                        right: SIDE,
                        bottom: 10.0,
                        left: 8.0,
                    })
                    .clip(true)
                    .width(Length::Fill)
                    .style(theme::result_row(active))
                    .on_press(Message::SelectRecord(i)),
                )
                .push(h_rule());
        }

        row![
            scrollable(records)
                .id(Id::new("browser-records"))
                .width(Length::FillPortion(2))
                .height(Length::Fill)
                .style(theme::subtle_scrollable),
            v_rule(),
            container(document_preview(selected, false, false, None, self.read()))
                .id(Id::new("browser-preview"))
                .width(Length::FillPortion(3))
                .height(Length::Fill),
        ]
        .height(Length::Fill)
        .into()
    }

    /// What is done to the file of an index as a whole, and what the
    /// last of it did; nothing until the file was checked.
    fn view_tending(&self) -> El<'_> {
        let b = &self.browsed;
        let mut all = column![].spacing(10);
        if !b.report.is_empty() {
            let can = !self.busy();
            let one = |kind: Icon, label: &'static str, id: &'static str, can: bool, msg| {
                let tone = if can { Tone::Secondary } else { Tone::Muted };
                container(
                    button(face(kind, tone, label))
                        .padding([7, 12])
                        .style(theme::secondary_button)
                        .on_press_maybe(can.then_some(msg)),
                )
                .id(Id::new(id))
            };
            let mut acts = row![
                one(
                    Icon::Folder,
                    "Restore files",
                    "restore-files",
                    can && b.kept > 0,
                    Message::PickRestore
                ),
                one(
                    Icon::Hammer,
                    "Compact",
                    "compact",
                    can,
                    Message::Compact(false)
                ),
            ]
            .spacing(8);
            if b.plain && b.kept > 0 {
                acts = acts.push(one(
                    Icon::Database,
                    "Compress files",
                    "ask-compress",
                    can && !self.ask_compress,
                    Message::AskCompress(true),
                ));
            }
            all = all.push(acts);
            if self.ask_compress {
                all = all.push(notice(
                    "The index is written again with its files compressed without loss. An aildb \
                     before 0.5.0 does not read it then, and nothing makes it as it was.",
                    BannerKind::Neutral,
                ));
                all = all.push(
                    row![
                        one(
                            Icon::Check,
                            "Compress the files of this index",
                            "compress",
                            can,
                            Message::Compact(true)
                        ),
                        one(
                            Icon::Close,
                            "Cancel",
                            "cancel-compress",
                            true,
                            Message::AskCompress(false)
                        ),
                    ]
                    .spacing(8),
                );
            }
        }
        if let Some(done) = &self.tended {
            all = all.push(
                container(
                    text(done.said.as_str())
                        .size(13)
                        .line_height(1.4)
                        .wrapping(text::Wrapping::WordOrGlyph),
                )
                .id(Id::new("tended")),
            );
            if !done.missing.is_empty() {
                all = all.push(unread_list(done.missing.clone(), "not-restored"));
            }
        }
        container(all)
            .padding(Padding {
                top: 0.0,
                right: SIDE,
                bottom: 14.0,
                left: SIDE,
            })
            .width(Length::Fill)
            .into()
    }

    fn view_build(&self) -> El<'_> {
        let b = &self.building;
        let can_run = !self.busy();

        let read = column![
            file_field(
                "Records (JSON Lines)",
                "/path/to/records.jsonl",
                &b.records,
                Message::BuildRecords,
                Message::PickBuildRecords,
                "pick-build-records",
            ),
            file_field(
                "Vectors (optional binary32 file)",
                "/path/to/vectors.f32",
                &b.vectors,
                Message::BuildVectors,
                Message::PickBuildVectors,
                "pick-build-vectors",
            ),
        ]
        .spacing(14);
        let written = file_field(
            "Output index file",
            "/path/to/index.aildb",
            &b.out,
            Message::BuildOut,
            Message::PickBuildOut,
            "pick-build-out",
        );
        let vectors = column![
            row![
                field(
                    "Dimension",
                    "from records",
                    &b.dimension,
                    Message::BuildDimension
                )
                .width(150),
                column![
                    text("Measure").size(13).style(theme::secondary_text),
                    pick_list(MEASURES, Some(b.measure), Message::BuildMeasure)
                        .text_size(14)
                        .padding([8, 11])
                        .width(150)
                        .style(theme::choice)
                        .menu_style(theme::choice_menu),
                ]
                .spacing(6),
            ]
            .spacing(8)
            .align_y(Alignment::End),
            row![
                check("8-bit integers", b.integers, Message::BuildIntegers),
                check("Groups", b.groups, Message::BuildGroups),
            ]
            .spacing(24),
        ]
        .spacing(16);

        let parts = column![
            page_header(
                "Build Index",
                Some(
                    "Compile a portable .aildb file from JSON Lines records and vectors."
                        .to_string()
                ),
                None
            ),
            section("What is read", read),
            section("What is written", written),
            section("Vectors", vectors),
        ];
        let bar = button(title("Build index", 14.0))
            .padding([9, 16])
            .style(theme::accent_button)
            .on_press_maybe(can_run.then_some(Message::RunBuild));
        form(parts, bar.into())
    }

    fn view_mcp(&self) -> El<'_> {
        let Some(target) = self.target() else {
            return need_target_card(
                "MCP Integration",
                "Open a folder or index file to generate ready-to-paste MCP client snippets.",
                false,
            );
        };

        let mut parts = column![page_header(
            "MCP Integration",
            Some(format!(
                "Connect AI clients to {} via aildb mcp.",
                target.display()
            )),
            None
        )]
        .width(Length::Fill);

        if !self.engine_found() {
            parts = parts.push(
                container(notice(
                    "No command aildb is beside this program or in a directory of PATH. The \
                     lines below name it, and a client that is given them does not find it \
                     until aildb is installed there: the installer of aildb puts it beside \
                     this program.",
                    BannerKind::Danger,
                ))
                .padding(Padding {
                    top: 0.0,
                    right: SIDE,
                    bottom: 16.0,
                    left: SIDE,
                })
                .id(Id::new("no-engine")),
            );
        }

        for (i, (name, what)) in self.exports().into_iter().enumerate() {
            let copied = self.copied == Some(i);
            let (kind, tone, said) = match copied {
                true => (Icon::Check, Tone::Accent, "Copied"),
                false => (Icon::Copy, Tone::Secondary, "Copy"),
            };
            let copy_btn = container(
                button(face(kind, tone, said))
                    .padding([6, 11])
                    .style(theme::toggle_button(copied))
                    .on_press(Message::Copy(i)),
            )
            .id(Id::from(format!("copy-{i}")));
            parts = parts.push(section(
                name,
                row![
                    container(text(what).font(theme::MONO).size(13).line_height(1.45))
                        .padding([10, 12])
                        .width(Length::Fill)
                        .style(theme::code_block),
                    copy_btn,
                ]
                .spacing(12),
            ));
        }

        scrollable(parts)
            .height(Length::Fill)
            .width(Length::Fill)
            .style(theme::subtle_scrollable)
            .into()
    }
}

/// Why the device that was chosen is not the one that computes.
fn device_gone(why: &str) -> El<'_> {
    notice(why, BannerKind::Neutral)
}
