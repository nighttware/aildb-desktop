//! The window of the installer drawn, with the palette, the styles
//! and the icons of aildb-desktop: the steps at the left, the one that
//! is shown beside them, and under it the buttons that go back and on.

use aildb_desktop::glow::{Pace, glow};
use aildb_desktop::icons::{Icon, Tone, icon};
use aildb_desktop::theme::{self, BannerKind};
use iced::widget::{
    Column, Id, button, checkbox, column, container, progress_bar, row, scrollable, space, text,
    text_input,
};
use iced::{Alignment, Element, Length, Padding};

use crate::install::PROCESSOR;
use crate::licences::{self, Licence};
use crate::wizard::{Chosen, Message, Other, Step, Wizard};

type El<'a> = Element<'a, Message>;

/// The space between a side of a step and what it says.
const SIDE: f32 = 28.0;

fn h_rule<'a>() -> El<'a> {
    container(space().height(1))
        .width(Length::Fill)
        .style(theme::hairline)
        .into()
}

/// A title, in the weight of titles.
fn title<'a>(said: impl text::IntoFragment<'a>, size: f32) -> iced::widget::Text<'a> {
    text(said).size(size).font(theme::MEDIUM)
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

/// A button; one without a message is shown as not to be pressed.
fn action<'a>(label: &'a str, accent: bool, message: Option<Message>) -> El<'a> {
    let b = button(title(label, 13.0).wrapping(text::Wrapping::None))
        .padding([9, 16])
        .on_press_maybe(message);
    if accent {
        b.style(theme::accent_button).into()
    } else {
        b.style(theme::secondary_button).into()
    }
}

/// What a step is, and what it says of itself.
fn heading<'a>(said: &'a str, under: impl Into<String>) -> El<'a> {
    let under = under.into();
    column![title(said, 24.0)]
        .push((!under.is_empty()).then(|| {
            text(under)
                .size(14)
                .line_height(1.4)
                .style(theme::secondary_text)
        }))
        .spacing(6)
        .width(Length::Fill)
        .into()
}

/// What a person has to know: a triangle and the words.
fn notice<'a>(kind: BannerKind, line: String) -> El<'a> {
    container(
        row![
            container(icon(Icon::Triangle, 11.0, Tone::Danger)).padding(Padding::ZERO.top(3)),
            text(line).size(13).line_height(1.4).width(Length::Fill),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .style(move |t: &iced::Theme| theme::status_banner(t, kind))
    .into()
}

/// A part of a step, under a rule.
fn section<'a>(content: impl Into<El<'a>>) -> El<'a> {
    column![h_rule(), container(content).padding([16, 0])]
        .width(Length::Fill)
        .into()
}

/// A step that is longer than the window, with room for the bar it
/// is moved by.
fn scrolled<'a>(content: Column<'a, Message>) -> El<'a> {
    scrollable(container(content).padding(Padding::ZERO.right(SIDE).bottom(18)))
        .height(Length::Fill)
        .style(theme::subtle_scrollable)
        .into()
}

/// A number of bytes as a person reads it.
fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// The text of a licence in a box that scrolls, so that it can be
/// read whole.
fn licence_text<'a>(licence: &Licence, height: impl Into<Length>) -> El<'a> {
    let mut all = column![].spacing(14);
    if licence.texts.is_empty() {
        all = all.push(
            text(format!(
                "The sources of {} carry no licence file. Its manifest says that it is \
                 distributed under {}, and it is from {}.",
                licence.of, licence.licence, licence.source
            ))
            .size(13),
        );
    }
    for (name, body) in &licence.texts {
        all = all.push(
            column![
                text(*name).size(11).style(theme::muted_text),
                text(*body).size(12).font(theme::MONO),
            ]
            .spacing(6),
        );
    }
    container(
        scrollable(container(all).padding(14).width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::subtle_scrollable),
    )
    .height(height)
    .width(Length::Fill)
    .style(theme::code_block)
    .into()
}

impl Wizard {
    /// What the step of the options says of the model that is
    /// fetched: which it is and why, its size, its source and its
    /// licence, and the model that is fetched in its place where the
    /// variant turns out not to compute on a card. That one is named
    /// wherever it can be chosen, which is with every variant for a
    /// card, and the executable is said to be another only where the
    /// installer has the one of the processor.
    pub fn model_note(&self) -> String {
        let offered = self.fetched_model().unwrap_or(self.offered_model());
        let licence = licences::of_model(offered);
        if let Some((_, projector)) = &offered.projector {
            return format!(
                "It is the model that embeds pictures and the scenes of videos as well as texts, in two \
                 files: the model, {}, and its projector, {}, from {}. Its authors, Alibaba \
                 Cloud, publish no file of GGUF: these are a conversion that gorse-io publishes. \
                 It is distributed under the Apache License 2.0, whose text is the one of aildb \
                 in the step of the licences. What is said in a recording or a video is not \
                 indexed with it: that takes the model of the line of speech.",
                megabytes(offered.remote.bytes),
                megabytes(projector.bytes),
                licence.source
            );
        }
        let why = if offered.card {
            "It is the model for the variant that computes on a graphics card."
        } else {
            "It is the model for the variant that computes on the processor."
        };
        let other = &self.setup.model;
        let in_its_place = if offered.card {
            let executable = if self.payload(PROCESSOR).is_some() {
                "the one of the processor is installed, and "
            } else {
                ""
            };
            format!(
                " If that variant does not compute on a card here, {executable}{} is \
                 fetched in the place of this model: {}, from {}, under the same licence.",
                other.name,
                megabytes(other.remote.bytes),
                licences::of_model(other).source
            )
        } else {
            String::new()
        };
        format!(
            "{why} {}, from {}. It is distributed under the Apache License 2.0, \
             whose text is the one of aildb in the step of the licences.{in_its_place}",
            megabytes(offered.remote.bytes),
            licence.source
        )
    }

    /// What the step of the options says of the model of speech that
    /// is fetched: which it is and why, its size, what it asks of a
    /// machine, its source and its licence, and the model that is
    /// fetched in its place where the variant turns out not to
    /// compute on a card.
    pub fn speech_note(&self) -> String {
        let offered = self.offered_speech();
        let source = licences::speech_model().source;
        let (why, in_its_place) = if offered.card {
            let other = &self.setup.speech_model;
            (
                "It is the model of speech for the variant that computes on a graphics card, \
                 which is to have the memory for it beside the model of the index: on a \
                 processor it is slow.",
                format!(
                    " If that variant does not compute on a card here, {} is fetched in its \
                     place: {}, from the same source, under the same licence.",
                    other.name,
                    megabytes(other.remote.bytes)
                ),
            )
        } else {
            (
                "It is the model of speech for the variant that computes on the processor, \
                 which takes about as long to hear a recording as the recording plays, or \
                 longer on an old machine.",
                String::new(),
            )
        };
        format!(
            "{why} It hears every language of Whisper and says which it heard. {}, from {}: \
             a model of OpenAI as the file of ggml that the project whisper.cpp publishes. It \
             is distributed under the MIT License, whose text is in the step of the licences \
             with the one of the model.{in_its_place} A model of speech that is on this disk \
             is named in the Index view of the window, and nothing is fetched for it.",
            megabytes(offered.remote.bytes),
            source
        )
    }

    /// What the step of the options says is fetched for what is
    /// said, before it is: the model of speech of the variant, with
    /// about how much it is, while the answer is missing and when it
    /// is yes; nothing when it is no, or when no model is fetched.
    pub fn speech_line(&self) -> Option<String> {
        let offered = self.offered_speech();
        let still = offered.still(&self.there(offered));
        match (self.speech(), still) {
            (Some(false), _) => None,
            (None, Some(size)) => Some(format!("With speech: {}, {size}.", offered.name)),
            (None, None) => Some(format!("With speech: {}, installed already.", offered.name)),
            (Some(true), Some(size)) => Some(format!("Download: {}, {size}.", offered.name)),
            (Some(true), None) => Some(format!(
                "{} is installed already: nothing is fetched. Its file is checked when the \
                 installation runs.",
                offered.name
            )),
        }
    }

    /// What the step of the options says is fetched, before it is,
    /// with about how much it is: the model that the answers choose,
    /// or, while an answer is missing, the model of either answer, so
    /// that a person answers knowing both. Where the installation in
    /// the directory of the files has files of the model already, it
    /// says what is still fetched, which is nothing where it has
    /// every one. Nothing where a file or no model was taken in the
    /// place of an answer.
    pub fn download_line(&self) -> Option<String> {
        if self.other.is_some() {
            return None;
        }
        let texts = self.offered_model();
        let pictures = &self.setup.picture_model;
        // what is still fetched of a model, or nothing
        let still = |offered: &crate::model::Offered| offered.still(&self.there(offered));
        // what is said of the chosen model
        let chosen = |offered: &crate::model::Offered, more: &str| match still(offered) {
            Some(size) => format!("Download: {}, {size}.{more}", offered.name),
            None => format!(
                "{} is installed already: nothing is fetched. Its files are checked when \
                 the installation runs.",
                offered.name
            ),
        };
        // and of one of the two while none is chosen
        let either = |offered: &crate::model::Offered| match still(offered) {
            Some(size) => format!("{}, {size}", offered.name),
            None => format!("{}, installed already", offered.name),
        };
        Some(match self.chosen() {
            Some(Chosen::Pictures) => chosen(
                pictures,
                " It embeds texts too, and is larger and slower than the model of texts.",
            ),
            Some(_) => chosen(texts, ""),
            None => format!(
                "Without pictures and videos: {}. With them: {}.",
                either(texts),
                either(pictures)
            ),
        })
    }

    pub fn view(&self) -> El<'_> {
        let body: El = match self.step {
            Step::Welcome => self.view_welcome(),
            Step::Licences => self.view_licences(),
            Step::Card => self.view_card(),
            Step::Models => self.view_models(),
            Step::Options => self.view_options(),
            Step::Installing => self.view_installing(),
            Step::Done => self.view_done(),
            Step::Failed => self.view_failed(),
            Step::Remove | Step::Removing | Step::Removed => self.view_remove(),
        };
        // a step that is scrolled has its bar in the space at its side
        let scrolls = matches!(
            self.step,
            Step::Welcome | Step::Card | Step::Models | Step::Options | Step::Done
        );
        let page = column![
            container(body)
                .padding(Padding {
                    top: 22.0,
                    right: if scrolls { 0.0 } else { SIDE },
                    bottom: 0.0,
                    left: SIDE,
                })
                .width(Length::Fill)
                .height(Length::Fill),
            container(space().height(1))
                .width(Length::Fill)
                .style(theme::strong_hairline),
            self.view_bottom(),
        ];
        container(row![
            self.view_steps(),
            container(space().width(1))
                .height(Length::Fill)
                .style(theme::hairline),
            page
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::canvas_bg)
        .into()
    }

    /// How often a light passes over a word: never for who asked the
    /// window for no movement.
    fn pace(&self, pace: Pace) -> Pace {
        match self.still {
            true => Pace::Still,
            false => pace,
        }
    }

    /// The name of the program, the steps with the one that is shown
    /// marked and those before it ticked, and the switch of the
    /// palette.
    fn view_steps(&self) -> El<'_> {
        let mut steps = column![].spacing(2);
        let at = match self.step {
            Step::Done => Some(Step::NAMED.len()),
            Step::Failed => Some(Step::NAMED.len() - 1),
            shown => Step::NAMED.iter().position(|(step, _)| *step == shown),
        };
        if let Some(at) = at {
            for (i, (_, name)) in Step::NAMED.iter().enumerate() {
                let shown = i == at;
                let mark: El = match i < at {
                    true => icon(Icon::Check, 15.0, Tone::Success),
                    false => text((i + 1).to_string())
                        .font(theme::MONO)
                        .size(13)
                        .center()
                        .width(15)
                        .style(match shown {
                            true => theme::accent_text,
                            false => theme::muted_text,
                        })
                        .into(),
                };
                let (font, style): (_, fn(&iced::Theme) -> text::Style) = match i.cmp(&at) {
                    std::cmp::Ordering::Less => (theme::SANS, theme::secondary_text),
                    std::cmp::Ordering::Equal => (theme::MEDIUM, theme::primary_text),
                    std::cmp::Ordering::Greater => (theme::SANS, theme::muted_text),
                };
                steps = steps.push(
                    container(
                        row![mark, text(*name).size(14).font(font).style(style)]
                            .spacing(12)
                            .align_y(Alignment::Center),
                    )
                    .padding([9, 12])
                    .width(Length::Fill)
                    .style(theme::marked(shown)),
                );
            }
        }
        let (theme_icon, theme_name) = match self.light {
            true => (Icon::Moon, "Dark mode"),
            false => (Icon::Sun, "Light mode"),
        };
        let toggle = container(
            button(
                row![
                    icon(theme_icon, 16.0, Tone::Secondary),
                    glow(theme_name, 14.0, self.pace(Pace::Idle)),
                ]
                .spacing(11)
                .align_y(Alignment::Center),
            )
            .padding([9, 12])
            .width(Length::Fill)
            .style(theme::ghost_button(false))
            .on_press(Message::Theme),
        )
        .id(Id::new("theme"));
        container(
            column![
                container(
                    row![
                        icon(Icon::Brand, 24.0, Tone::Accent),
                        title("aildb", 20.0),
                        text("installer").size(13).style(theme::muted_text),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([0, 10])
                .height(56)
                .align_y(Alignment::Center),
                space().height(8),
                container(steps).height(Length::Fill),
                toggle,
            ]
            .width(Length::Fill),
        )
        .padding(Padding {
            top: 0.0,
            right: 10.0,
            bottom: 10.0,
            left: 10.0,
        })
        .width(220)
        .height(Length::Fill)
        .style(theme::sidebar)
        .into()
    }

    /// The buttons that go back and on, as the step has them.
    fn view_bottom(&self) -> El<'_> {
        let next = self.can_next().then_some(Message::Next);
        let back = || action("Back", false, Some(Message::Back));
        // why the button gives nothing, where it does not
        let waits =
            |why: Option<String>| why.map(|why| text(why).size(13).style(theme::accent_text));
        let gap = || space().width(Length::Fill);
        let buttons = match self.step {
            Step::Welcome => row![gap(), action("Begin", true, next)],
            Step::Licences | Step::Card => row![back(), gap(), action("Next", true, next)],
            Step::Models => row![back(), gap()]
                .push(waits(self.waits_models()))
                .push(action("Next", true, next)),
            Step::Options => row![back(), gap()]
                .push(waits(self.waits()))
                .push(container(action("Install", true, next)).id(Id::new("install"))),
            Step::Installing => {
                let label = if crate::install::FETCHING.contains(&self.part)
                    || self.part == crate::install::CHECKING
                {
                    "Skip the model"
                } else if crate::install::FETCHING_SPEECH.contains(&self.part) {
                    "Skip the model of speech"
                } else {
                    "Stop the fetch"
                };
                let stops = self.fetched.is_some().then_some(Message::Stop);
                row![gap(), action(label, false, stops)]
            }
            Step::Done => row![
                action("Close", false, Some(Message::Close)),
                gap(),
                action("Open aildb", true, Some(Message::Open)),
            ],
            Step::Failed => row![back(), gap(), action("Close", false, Some(Message::Close))],
            Step::Remove => {
                let there = self.installed().is_some().then_some(Message::Remove);
                row![back(), gap(), action("Uninstall", true, there)]
            }
            Step::Removing => row![space().height(36)],
            Step::Removed => row![gap(), action("Close", true, Some(Message::Close))],
        };
        container(buttons.spacing(12).align_y(Alignment::Center))
            .padding([14.0, SIDE])
            .width(Length::Fill)
            .style(theme::composer)
            .into()
    }

    fn view_welcome(&self) -> El<'_> {
        let line = |kind: Icon, what: &'static str| -> El<'_> {
            column![
                h_rule(),
                row![
                    icon(kind, 16.0, Tone::Accent),
                    text(what).size(14).line_height(1.4).width(Length::Fill)
                ]
                .spacing(14)
                .padding([12, 0])
                .align_y(Alignment::Center),
            ]
            .into()
        };
        let mut content = column![
            space().height(14),
            title("Install aildb", 34.0),
            text(
                "A local vector database in one file: index a directory and search it in \
                 words, with no server and nothing else to install."
            )
            .size(15)
            .line_height(1.45)
            .style(theme::secondary_text),
            space().height(14),
            column![
                line(
                    Icon::Search,
                    "Puts the window aildb-desktop and the command aildb on this machine"
                ),
                line(Icon::Index, "Takes the variant that fits its graphics card"),
                line(
                    Icon::Database,
                    "Fetches an embedding model, so that the first index needs nothing more"
                ),
                line(
                    Icon::List,
                    "Keeps a list of all it writes, by which it is taken away again"
                ),
                h_rule(),
            ],
            text(format!(
                "Version {}. It writes into your own directories and asks for no administrator.",
                crate::VERSION
            ))
            .size(13)
            .style(theme::muted_text),
        ]
        .spacing(12);
        if let Some(manifest) = self.installed() {
            content = content.push(space().height(8)).push(
                row![
                    text(format!(
                        "aildb {} ({}) is installed in {}. Installing puts this version in its \
                         place.",
                        manifest.version, manifest.variant, self.dir
                    ))
                    .size(13)
                    .line_height(1.4)
                    .width(Length::Fill),
                    action("Uninstall it", false, Some(Message::Remove)),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
            );
        }
        scrolled(content)
    }

    fn view_licences(&self) -> El<'_> {
        let mut list = column![];
        for (at, licence) in self.licences.iter().enumerate() {
            let shown = at == self.shown;
            list = list.push(
                button(
                    row![
                        text(licence.of.as_str()).size(13).width(Length::Fill),
                        text(licence.licence.as_str())
                            .size(12)
                            .style(theme::secondary_text),
                    ]
                    .spacing(16)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([7, 12])
                .style(theme::nav_item(shown))
                .on_press(Message::Shown(at)),
            );
        }
        let shown = &self.licences[self.shown.min(self.licences.len() - 1)];
        // the text under the list and not beside it: most licences are
        // written in lines of 75 letters, which it has the width of so
        column![
            heading(
                "Licences",
                format!(
                    "What is installed is distributed under these: aildb, llama.cpp, and the {} \
                     crates that are compiled into the executables.",
                    licences::third_party().len()
                )
            ),
            column![
                h_rule(),
                scrollable(list)
                    .height(172)
                    .width(Length::Fill)
                    .style(theme::subtle_scrollable),
                h_rule(),
            ],
            row![
                title(shown.of.as_str(), 14.0).width(Length::Fill),
                text(shown.source.as_str())
                    .size(12)
                    .style(theme::muted_text)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
            licence_text(shown, Length::Fill),
            container(check(
                "I have read and agree to these licences",
                self.agreed.licences,
                Message::Agree
            ))
            .padding(Padding::ZERO.bottom(16))
            .id(Id::new("agree")),
        ]
        .spacing(14)
        .height(Length::Fill)
        .into()
    }

    fn view_card(&self) -> El<'_> {
        let mut content = column![heading(
            "Graphics card",
            "aildb computes embeddings on a card only in a variant that was built for it."
        )]
        .spacing(14);
        match &self.found {
            None => {
                content =
                    content.push(glow("Looking at this machine", 14.0, self.pace(Pace::Busy)));
            }
            Some(Err(why)) => {
                content = content.push(notice(BannerKind::Danger, why.clone()));
            }
            Some(Ok(_)) => {
                let mut variants = column![];
                for choice in self.choices() {
                    let chosen = choice.variant == self.variant;
                    let name = match choice.variant.as_str() {
                        "cuda" => "CUDA, a card of NVIDIA",
                        "vulkan" => "Vulkan, a card of any maker",
                        "metal" => "Metal",
                        _ => "The processor alone",
                    };
                    let (meta, style): (_, fn(&iced::Theme) -> text::Style) =
                        match (choice.works, choice.recommended) {
                            (false, _) => ("Not on this machine", theme::muted_text),
                            (true, true) => ("Fits this machine", theme::accent_text),
                            (true, false) => ("", theme::muted_text),
                        };
                    let name = title(name, 15.0);
                    variants = variants.push(h_rule()).push(
                        container(
                            button(
                                row![
                                    container(space().width(16).height(16))
                                        .style(theme::radio(chosen)),
                                    column![
                                        match choice.works {
                                            true => name,
                                            false => name.style(theme::muted_text),
                                        },
                                        text(choice.said.clone())
                                            .size(13)
                                            .style(theme::secondary_text),
                                    ]
                                    .spacing(3)
                                    .width(Length::Fill),
                                    text(meta).size(13).style(style),
                                ]
                                .spacing(14)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding([12, 14])
                            .style(theme::result_row(chosen))
                            .on_press_maybe(
                                choice
                                    .works
                                    .then(|| Message::Variant(choice.variant.clone())),
                            ),
                        )
                        .id(Id::from(format!("variant-{}", choice.variant))),
                    );
                }
                content = content.push(variants.push(h_rule()));
                if self.variant == "cuda" {
                    let licence = licences::cuda();
                    let mut about = column![
                        title("The libraries of NVIDIA CUDA", 15.0),
                        licence_text(&licence, 104.0),
                    ]
                    .spacing(8);
                    if self.cuda_file.is_none() {
                        let size = self.setup.cuda.as_ref().map(|c| c.bytes).unwrap_or(0);
                        about = about.push(
                            row![
                                text(format!(
                                    "This variant is fetched when the installation begins{}.",
                                    if size > 0 {
                                        format!(", {}", megabytes(size))
                                    } else {
                                        String::new()
                                    }
                                ))
                                .size(12)
                                .style(theme::secondary_text)
                                .width(Length::Fill),
                                action("Use a file", false, Some(Message::PickCuda)),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                        );
                    }
                    about = about.push(
                        container(check(
                            "I have read and agree to the licence of NVIDIA for these libraries",
                            self.agreed.cuda,
                            Message::AgreeCuda,
                        ))
                        .id(Id::new("agree-cuda")),
                    );
                    content = content.push(about);
                }
            }
        }
        scrolled(content)
    }

    fn view_options(&self) -> El<'_> {
        let files = section(
            column![
                title("Where", 15.0),
                row![
                    field("Directory of the files", "", &self.dir, Message::Dir)
                        .width(Length::Fill),
                    action("Browse", false, Some(Message::PickDir)),
                ]
                .spacing(10)
                .align_y(Alignment::End),
                column![
                    check(
                        "The commands aildb and aildb-desktop found by their names",
                        self.wanted.path,
                        Message::Path
                    ),
                    check(
                        "A shortcut among the applications",
                        self.wanted.shortcut,
                        Message::Shortcut
                    ),
                ]
                .spacing(10),
            ]
            .spacing(12),
        );
        let mut content = column![
            heading(
                "Options",
                format!("The variant {} is installed.", self.variant)
            ),
            files,
        ]
        .spacing(14);

        let in_the_way = self.in_the_way();
        if !in_the_way.is_empty() {
            let names: Vec<String> = in_the_way.iter().map(|p| p.display().to_string()).collect();
            content = content.push(section(
                column![
                    notice(
                        BannerKind::Neutral,
                        format!(
                            "{} {} another program of that name. Left as it is, the new command \
                             is not found by its name.",
                            names.join(" and "),
                            if names.len() == 1 { "is" } else { "are" }
                        ),
                    ),
                    container(check(
                        "Give it the name <name>.before-aildb-installer, which the removal undoes",
                        self.wanted.replace,
                        Message::Replace,
                    ))
                    .id(Id::new("replace")),
                ]
                .spacing(10),
            ));
        }

        self.view_options_rest(content)
    }

    /// The step of the models: what will be indexed, the models that
    /// are fetched for it, their agreements and their notes. It is a
    /// step of its own so that it and the step of the options are
    /// each in the window whole, with nothing to scroll.
    fn view_models(&self) -> El<'_> {
        let mut content = column![heading(
            "Models",
            format!(
                "What the variant {} is given to embed and to hear with.",
                self.variant
            )
        )]
        .spacing(14);

        // a small button of a line: an answer, or what is taken in
        // its place
        let small = |label: &'static str, taken: bool, message: Option<Message>| {
            button(text(label).size(12))
                .padding([4, 12])
                .style(theme::toggle_button(taken))
                .on_press_maybe(message)
        };
        let mut model = column![
            title("What will you index?", 15.0),
            // every model embeds these: the line is no question
            row![
                icon(Icon::Check, 14.0, Tone::Accent),
                text("Texts and documents").size(13),
                text("text, PDF, Excel and Word")
                    .size(12)
                    .style(theme::secondary_text),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10);
        // a line for each kind that a model is chosen by, which a
        // person answers; with a file or no model taken, the question
        // is put aside and its buttons give nothing
        for (kind, answer) in &self.answers {
            // the answer for speech stands beside a file that was
            // taken, which the settings keep its model with
            let asked = match kind {
                crate::wizard::Kind::Pictures => self.other.is_none(),
                crate::wizard::Kind::Speech => self.other != Some(Other::Nothing),
            };
            let says = |said: bool| asked.then_some(Message::Answer(*kind, said));
            let name = kind.id();
            model = model.push(
                row![
                    // under the mark of the line over it
                    space().width(14),
                    text(kind.name()).size(13),
                    text(kind.formats()).size(12).style(theme::secondary_text),
                    space().width(Length::Fill),
                    container(small("Yes", asked && *answer == Some(true), says(true)))
                        .id(Id::from(format!("{name}-yes"))),
                    container(small("No", asked && *answer == Some(false), says(false)))
                        .id(Id::from(format!("{name}-no"))),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
        let mut other = row![
            text("Other:").size(12).style(theme::secondary_text),
            small(
                "use a model file that is on this disk",
                self.other == Some(Other::File),
                Some(Message::Other(Some(Other::File)))
            ),
            small(
                "fetch no model now",
                self.other == Some(Other::Nothing),
                Some(Message::Other(Some(Other::Nothing)))
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if self.other.is_some() {
            other = other.push(small(
                "back to the question",
                false,
                Some(Message::Other(None)),
            ));
        }
        model = model.push(other);
        if let Some(line) = self.download_line() {
            model = model.push(text(line).size(12));
        }
        // the notes of the models, which come under every agreement
        let mut notes = Vec::new();
        match self.chosen() {
            Some(Chosen::Fetch | Chosen::Pictures) => {
                // the agreement stands over the note of the model, so
                // that it is in the window without a scroll where a
                // card over this one took its place
                model = model.push(
                    container(check(
                        "I agree to the licence of the model",
                        self.agreed.model,
                        Message::AgreeModel,
                    ))
                    .id(Id::new("agree-model")),
                );
                notes.push(self.model_note());
            }
            Some(Chosen::File) => {
                model = model.push(
                    row![
                        field(
                            "GGUF model file",
                            "/path/to/model.gguf",
                            &self.model_file,
                            Message::ModelFile
                        )
                        .width(Length::Fill),
                        action("Browse", false, Some(Message::PickModel)),
                    ]
                    .spacing(10)
                    .align_y(Alignment::End),
                );
            }
            Some(Chosen::Nothing) => {
                model = model.push(
                    text(
                        "No model is fetched: the window asks for a model file before it indexes.",
                    )
                    .size(12)
                    .style(theme::secondary_text),
                );
            }
            None => {}
        }
        // the model of speech, under what is said of the model: what
        // is fetched of it, and with the answer yes its agreement,
        // over the notes as the one of the model is
        if let Some(line) = self.speech_line() {
            model = model.push(text(line).size(12));
        }
        if self.speech() == Some(true) {
            model = model.push(
                container(check(
                    "I agree to the licence of the model of speech",
                    self.agreed.speech,
                    Message::AgreeSpeech,
                ))
                .id(Id::new("agree-speech")),
            );
            notes.push(self.speech_note());
        }
        for note in notes {
            model = model.push(text(note).size(12).style(theme::secondary_text));
        }
        content = content.push(section(model));
        scrolled(content)
    }

    /// The step of the options under its first cards: the server of
    /// MCP.
    fn view_options_rest<'a>(&'a self, mut content: Column<'a, Message>) -> El<'a> {
        if !self.clients.is_empty() {
            let mut clients = row![].spacing(20);
            for (at, client) in self.clients.iter().enumerate() {
                clients = clients.push(check(
                    client.name,
                    self.mcp_clients.contains(client),
                    move |on| Message::McpClient(at, on),
                ));
            }
            let mut server = column![
                title("MCP server", 15.0),
                text(
                    "An agent searches a directory that aildb indexed through the server \
                     aildb mcp. Name a directory to add its server to the clients on this \
                     machine, or leave it empty: the MCP view of the window gives the lines \
                     for any directory later."
                )
                .size(12)
                .style(theme::secondary_text),
                row![
                    field("Directory", "none", &self.mcp_dir, Message::McpDir).width(Length::Fill),
                    action("Browse", false, Some(Message::PickMcpDir)),
                ]
                .spacing(10)
                .align_y(Alignment::End),
                clients,
            ]
            .spacing(10);
            let dir = std::path::Path::new(self.mcp_dir.trim());
            if !self.mcp_dir.trim().is_empty() && !dir.join(".aildb").is_file() {
                server = server.push(
                    text(if dir.is_dir() {
                        "This directory has no index yet: the server starts once it is indexed in the window."
                    } else {
                        "This is no directory."
                    })
                    .size(12)
                    .style(theme::accent_text),
                );
            }
            content = content.push(section(server));
        }
        scrolled(content)
    }

    fn view_installing(&self) -> El<'_> {
        let mut progress = column![glow(self.part, 15.0, self.pace(Pace::Busy))].spacing(10);
        // which model it is, once the installation knows: beside
        // the bytes of a fetch, or, where nothing is fetched, while
        // the files that are there are read
        let shown = self.fetched.is_some() || self.part == crate::install::CHECKING;
        if let Some(fetches) = self.fetches.as_ref().filter(|_| shown) {
            progress = progress.push(text(fetches).size(12).style(theme::secondary_text));
        }
        match self.fetched {
            Some((done, of)) if of > 0 => {
                progress = progress.push(
                    progress_bar(0.0..=of as f32, done as f32)
                        .girth(4)
                        .style(theme::progress),
                );
                progress = progress.push(
                    text(format!("{} of {}", megabytes(done), megabytes(of)))
                        .size(12)
                        .style(theme::secondary_text),
                );
            }
            Some((done, _)) => {
                progress =
                    progress.push(text(megabytes(done)).size(12).style(theme::secondary_text));
            }
            None => {}
        }
        column![
            heading(
                "Installing",
                format!("The variant {} into {}", self.variant, self.dir)
            ),
            section(progress),
        ]
        .spacing(14)
        .into()
    }

    fn view_done(&self) -> El<'_> {
        let mut content = column![].spacing(14);
        if let Some(done) = &self.done {
            content = content.push(heading(
                "aildb is installed",
                format!(
                    "Version {}, the variant {}, in {}",
                    done.manifest.version,
                    done.manifest.variant,
                    done.places.files.display()
                ),
            ));
            for note in &done.notes {
                content = content.push(notice(BannerKind::Neutral, note.clone()));
            }
            content = content.push(section(
                column![
                    title("What now", 15.0),
                    text(if self.model_is_there() {
                        "Open aildb, choose a directory and index it: the model and its prefixes are already there."
                    } else {
                        "Open aildb, choose a directory, name a model file of GGUF in its Index view, and index it."
                    })
                    .size(13),
                    text("In a terminal, the command aildb does the same and is the MCP server: aildb --help.")
                        .size(13),
                    text(format!(
                        "To take it away: the action Uninstall aildb of its shortcut, or {} --uninstall.",
                        done.places
                            .files
                            .join(crate::system::executable(crate::system::UNINSTALLER))
                            .display()
                    ))
                    .size(12)
                    .style(theme::muted_text),
                ]
                .spacing(8),
            ));
        }
        if let Some(why) = &self.error {
            content = content.push(notice(BannerKind::Danger, why.clone()));
        }
        scrolled(content)
    }

    fn view_failed(&self) -> El<'_> {
        let mut content = column![
            heading(
                "aildb was not installed",
                if self.cuda_not_fetched() {
                    "Nothing was written."
                } else {
                    "What the installation wrote was taken away again."
                }
            ),
            notice(BannerKind::Danger, self.error.clone().unwrap_or_default()),
        ]
        .spacing(14);
        if self.cuda_not_fetched() {
            content = content.push(section(
                column![
                    title("The variant of CUDA is not in this installer", 15.0),
                    text(
                        "It is fetched from the release of aildb-desktop, and the fetch failed. \
                         In the step of the graphics card, Use a file names the archive \
                         aildb-payload-…-cuda.tar.gz where it is on this disk; or take the \
                         variant of Vulkan, which is in this installer and computes on the \
                         same card."
                    )
                    .size(13)
                    .style(theme::secondary_text),
                    action("Choose the graphics card", false, Some(Message::ToCard)),
                ]
                .spacing(12),
            ));
        }
        content.into()
    }

    fn view_remove(&self) -> El<'_> {
        let mut content = column![].spacing(14);
        match self.step {
            Step::Removed => {
                content = content.push(match &self.error {
                    Some(why) => column![
                        heading("aildb was not uninstalled", ""),
                        notice(BannerKind::Danger, why.clone()),
                    ]
                    .spacing(14),
                    None => column![heading("aildb is uninstalled",
                        "What the installer wrote is gone. The settings of the window and your indexes stay."
                    )],
                });
                for line in &self.left {
                    content = content.push(notice(BannerKind::Neutral, line.clone()));
                }
            }
            _ => {
                let under = match self.installed() {
                    Some(m) => format!(
                        "Version {}, the variant {}, in {}",
                        m.version, m.variant, self.dir
                    ),
                    None => format!("Nothing is installed in {}", self.dir),
                };
                content = content.push(heading("Uninstall aildb", under));
                content = content.push(section(
                    column![
                        text("The executables, the links to the commands, the shortcut and the model that was fetched are taken away, by the list that the installation kept.")
                            .size(13),
                        text("The settings of the window stay, and so does every index: an index is a file in the directory it is of.")
                            .size(13)
                            .style(theme::secondary_text),
                    ]
                    .spacing(8),
                ));
                if self.step == Step::Removing {
                    content = content.push(glow("Removing", 14.0, self.pace(Pace::Busy)));
                }
            }
        }
        content.into()
    }
}
