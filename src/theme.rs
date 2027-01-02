//! The palette of aildb, burnt amber on warm neutrals that lean to
//! green, the fonts and the styles of the widgets. aildb-site has the
//! same colors under the same names.

use iced::overlay::menu;
use iced::widget::{
    button, checkbox, container, pick_list, progress_bar, scrollable, text, text_input,
};
use iced::{Background, Border, Color, Font, Theme};

/// The colors of a palette, by what each is for.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub canvas: Color,
    pub sidebar: Color,
    pub surface: Color,
    pub surface_alt: Color,
    pub surface_hover: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    /// The ground of what is marked. It is a color of its own and not
    /// the accent let through, which each renderer mixes its own way.
    pub accent_soft: Color,
    pub accent_text: Color,
    /// The middle of the light that passes over a text, whose letters
    /// have it: a warmer color on a light ground and a paler one on a
    /// dark ground, read as any text is.
    pub glow: Color,
    pub success: Color,
    pub success_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

pub const DARK: Tokens = Tokens {
    canvas: rgb(0x1A, 0x1B, 0x16),
    sidebar: rgb(0x12, 0x13, 0x0F),
    surface: rgb(0x23, 0x24, 0x1E),
    surface_alt: rgb(0x2B, 0x2D, 0x25),
    surface_hover: rgb(0x35, 0x37, 0x2D),
    border: rgb(0x39, 0x3B, 0x31),
    border_strong: rgb(0x5C, 0x5F, 0x4E),
    text: rgb(0xED, 0xED, 0xE2),
    text_secondary: rgb(0xB5, 0xB6, 0xA5),
    text_muted: rgb(0x98, 0x99, 0x86),
    accent: rgb(0xDF, 0xA6, 0x3C),
    accent_hover: rgb(0xED, 0xBB, 0x5E),
    accent_soft: rgb(0x41, 0x39, 0x23),
    accent_text: rgb(0x22, 0x19, 0x00),
    glow: rgb(0xFF, 0xF0, 0xC9),
    success: rgb(0x7C, 0xC7, 0x9B),
    success_soft: rgb(0x31, 0x3E, 0x32),
    danger: rgb(0xF0, 0x8A, 0x8A),
    danger_soft: rgb(0x44, 0x34, 0x2F),
};

pub const LIGHT: Tokens = Tokens {
    canvas: rgb(0xF1, 0xF1, 0xE8),
    sidebar: rgb(0xE5, 0xE5, 0xD8),
    surface: rgb(0xFB, 0xFB, 0xF5),
    surface_alt: rgb(0xEA, 0xEA, 0xDF),
    surface_hover: rgb(0xDB, 0xDB, 0xCB),
    border: rgb(0xD2, 0xD2, 0xC1),
    border_strong: rgb(0x9B, 0x9B, 0x86),
    text: rgb(0x1F, 0x1F, 0x17),
    text_secondary: rgb(0x50, 0x50, 0x45),
    text_muted: rgb(0x61, 0x61, 0x54),
    accent: rgb(0x83, 0x55, 0x00),
    accent_hover: rgb(0x6A, 0x44, 0x00),
    accent_soft: rgb(0xED, 0xE7, 0xD8),
    accent_text: rgb(0xFF, 0xFB, 0xEF),
    glow: rgb(0x9A, 0x47, 0x00),
    success: rgb(0x2B, 0x6A, 0x48),
    success_soft: rgb(0xE2, 0xEA, 0xE0),
    danger: rgb(0xA9, 0x2A, 0x2A),
    danger_soft: rgb(0xF1, 0xE2, 0xDD),
};

/// The most a corner is rounded by.
pub const RADIUS: f32 = 3.0;

/// The font of the window, in the two weights it is drawn in, and the
/// one of paths, figures and code. The three are in the executable, so
/// that a window is the same on every machine; a letter they have not
/// is drawn in a font of the system.
pub const SANS: Font = Font::with_name("Fira Sans");
pub const MEDIUM: Font = Font {
    weight: iced::font::Weight::Medium,
    ..SANS
};
pub const MONO: Font = Font::with_name("Fira Mono");

/// What a window is opened with, and what a test draws one with: the
/// fonts.
pub fn settings() -> iced::Settings {
    const REGULAR: &[u8] = include_bytes!("../assets/fonts/FiraSans-Regular.ttf");
    const MEDIUM: &[u8] = include_bytes!("../assets/fonts/FiraSans-Medium.ttf");
    const MONO: &[u8] = include_bytes!("../assets/fonts/FiraMono-Regular.ttf");
    iced::Settings {
        default_font: SANS,
        fonts: vec![REGULAR.into(), MEDIUM.into(), MONO.into()],
        ..Default::default()
    }
}

pub fn tokens(light: bool) -> Tokens {
    if light { LIGHT } else { DARK }
}

pub fn tokens_of(theme: &Theme) -> Tokens {
    let bg = theme.palette().background;
    if bg.r > 0.5 { LIGHT } else { DARK }
}

/// The theme of iced of one of the two palettes.
pub fn iced_theme(light: bool) -> Theme {
    let t = tokens(light);
    let name = if light { "aildb Light" } else { "aildb Dark" };
    Theme::custom(
        name.to_string(),
        iced::theme::Palette {
            background: t.canvas,
            text: t.text,
            primary: t.accent,
            success: t.success,
            warning: t.accent,
            danger: t.danger,
        },
    )
}

// --- Containers ---

pub fn canvas_bg(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.canvas)),
        text_color: Some(t.text),
        ..Default::default()
    }
}

pub fn sidebar(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.sidebar)),
        text_color: Some(t.text),
        border: Border {
            color: t.border,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn hairline(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.border)),
        ..Default::default()
    }
}

/// The line of a list that is in view, where it is none to press.
pub fn marked(marked: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let t = tokens_of(theme);
        container::Style {
            background: marked.then_some(Background::Color(t.surface_hover)),
            border: Border {
                radius: RADIUS.into(),
                ..Border::default()
            },
            ..Default::default()
        }
    }
}

/// The mark of one of several of which one is taken, 16 points a side.
pub fn radio(taken: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let t = tokens_of(theme);
        container::Style {
            background: Some(Background::Color(t.surface)),
            border: Border {
                color: if taken { t.accent } else { t.border_strong },
                width: if taken { 5.0 } else { 1.0 },
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

/// The rule over what is docked at the bottom of a view.
pub fn strong_hairline(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.border_strong)),
        ..Default::default()
    }
}

/// What is docked at the bottom of a view: the bar of the question.
pub fn composer(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface)),
        text_color: Some(t.text),
        ..Default::default()
    }
}

/// What is over the window under a popup.
pub fn shade(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.55))),
        ..Default::default()
    }
}

pub fn card(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface)),
        text_color: Some(t.text),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn code_block(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface_alt)),
        text_color: Some(t.text),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn preview_panel(theme: &Theme) -> container::Style {
    composer(theme)
}

/// A cell of the headings of a grid, which stay over its rows.
pub fn grid_head(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface_alt)),
        text_color: Some(t.text_secondary),
        ..container::Style::default()
    }
}

/// A cell of a row of a grid that the record is of.
pub fn grid_marked(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.accent_soft)),
        ..container::Style::default()
    }
}

/// The color of what a person has to know: no box, since a triangle is
/// before the words.
pub fn status_banner(theme: &Theme, kind: BannerKind) -> container::Style {
    let t = tokens_of(theme);
    let color = match kind {
        BannerKind::Neutral => t.text_secondary,
        BannerKind::Success => t.success,
        BannerKind::Danger => t.danger,
    };
    container::Style {
        text_color: Some(color),
        ..Default::default()
    }
}

#[derive(Clone, Copy)]
pub enum BannerKind {
    Neutral,
    Success,
    Danger,
}

pub fn tooltip_box(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface_alt)),
        text_color: Some(t.text),
        border: Border {
            color: t.border_strong,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

// --- Buttons ---

pub fn accent_button(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens_of(theme);
    let bg = match status {
        button::Status::Active => t.accent,
        button::Status::Hovered => t.accent_hover,
        button::Status::Pressed => t.accent,
        button::Status::Disabled => t.surface_alt,
    };
    let fg = match status {
        button::Status::Disabled => t.text_muted,
        _ => t.accent_text,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens_of(theme);
    let bg = match status {
        button::Status::Active => t.surface,
        button::Status::Hovered => t.surface_hover,
        button::Status::Pressed => t.surface_alt,
        button::Status::Disabled => t.surface_alt,
    };
    let fg = match status {
        button::Status::Disabled => t.text_muted,
        _ => t.text,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border {
            color: match status {
                button::Status::Disabled => t.border,
                _ => t.border_strong,
            },
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn toggle_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens_of(theme);
        let (bg, border, fg) = if active {
            (t.accent_soft, t.accent, t.accent)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (t.surface_hover, t.border_strong, t.text)
                }
                button::Status::Disabled => (t.surface_alt, t.border, t.text_muted),
                button::Status::Active => (t.surface, t.border_strong, t.text),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border,
                width: 1.0,
                radius: RADIUS.into(),
            },
            ..Default::default()
        }
    }
}

pub fn ghost_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens_of(theme);
        let bg = if active {
            Some(Background::Color(t.surface_hover))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(t.surface_hover))
                }
                _ => None,
            }
        };
        let fg = match status {
            button::Status::Disabled => t.text_muted,
            button::Status::Hovered | button::Status::Pressed => t.text,
            button::Status::Active => {
                if active {
                    t.text
                } else {
                    t.text_secondary
                }
            }
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: RADIUS.into(),
            },
            ..Default::default()
        }
    }
}

pub fn danger_ghost_button(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens_of(theme);
    let (bg, fg) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (Some(Background::Color(t.danger_soft)), t.danger)
        }
        button::Status::Disabled => (None, t.text_muted),
        button::Status::Active => (None, t.text_muted),
    };
    button::Style {
        background: bg,
        text_color: fg,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn nav_item(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens_of(theme);
        let bg = if active {
            Some(Background::Color(t.surface_hover))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(t.surface_alt))
                }
                _ => None,
            }
        };
        let fg = if active {
            t.text
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => t.text,
                _ => t.text_secondary,
            }
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: RADIUS.into(),
            },
            ..Default::default()
        }
    }
}

pub fn result_row(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens_of(theme);
        let bg = match (selected, status) {
            (true, _) => Some(t.surface),
            (false, button::Status::Hovered | button::Status::Pressed) => Some(t.surface_alt),
            (false, _) => None,
        };
        button::Style {
            background: bg.map(Background::Color),
            text_color: t.text,
            ..Default::default()
        }
    }
}

// --- Text inputs ---

pub fn composer_input(theme: &Theme, _status: text_input::Status) -> text_input::Style {
    let t = tokens_of(theme);
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        icon: t.text_muted,
        placeholder: t.text_muted,
        value: t.text,
        selection: t.accent_soft,
    }
}

pub fn field_input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let t = tokens_of(theme);
    let border_color = match status {
        text_input::Status::Focused { .. } => t.accent,
        _ => t.border_strong,
    };
    text_input::Style {
        background: Background::Color(t.surface),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: RADIUS.into(),
        },
        icon: t.text_muted,
        placeholder: t.text_muted,
        value: t.text,
        selection: t.accent_soft,
    }
}

/// A box that is checked or not.
pub fn check(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let t = tokens_of(theme);
    let (checkbox::Status::Active { is_checked }
    | checkbox::Status::Hovered { is_checked }
    | checkbox::Status::Disabled { is_checked }) = status;
    let hovered = matches!(status, checkbox::Status::Hovered { .. });
    let (ground, border) = match (is_checked, hovered) {
        (true, false) => (t.accent, t.accent),
        (true, true) => (t.accent_hover, t.accent_hover),
        (false, true) => (t.surface_hover, t.border_strong),
        (false, false) => (t.surface, t.border_strong),
    };
    checkbox::Style {
        background: Background::Color(ground),
        icon_color: t.accent_text,
        border: Border {
            color: border,
            width: 1.0,
            radius: 2.0.into(),
        },
        text_color: Some(t.text),
    }
}

/// An input that takes one of a list, as `field_input` is drawn.
pub fn choice(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let t = tokens_of(theme);
    let open = matches!(status, pick_list::Status::Opened { .. });
    pick_list::Style {
        text_color: t.text,
        placeholder_color: t.text_muted,
        handle_color: t.text_secondary,
        background: Background::Color(t.surface),
        border: Border {
            color: if open { t.accent } else { t.border_strong },
            width: 1.0,
            radius: RADIUS.into(),
        },
    }
}

/// The list of it.
pub fn choice_menu(theme: &Theme) -> menu::Style {
    let t = tokens_of(theme);
    menu::Style {
        background: Background::Color(t.surface),
        border: Border {
            color: t.border_strong,
            width: 1.0,
            radius: RADIUS.into(),
        },
        text_color: t.text,
        selected_text_color: t.text,
        selected_background: Background::Color(t.surface_hover),
        shadow: Default::default(),
    }
}

/// How far a job is.
pub fn progress(theme: &Theme) -> progress_bar::Style {
    let t = tokens_of(theme);
    progress_bar::Style {
        background: Background::Color(t.surface_hover),
        bar: Background::Color(t.accent),
        border: Border::default(),
    }
}

// --- Text & Scrollable ---

pub fn primary_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens_of(theme).text),
    }
}

pub fn muted_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens_of(theme).text_muted),
    }
}

pub fn secondary_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens_of(theme).text_secondary),
    }
}

pub fn accent_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens_of(theme).accent),
    }
}

pub fn danger_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens_of(theme).danger),
    }
}

pub fn subtle_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    let t = tokens_of(theme);
    let scroller_color = match status {
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => t.border_strong,
        _ => t.border,
    };
    style.vertical_rail.background = None;
    style.vertical_rail.border = Border::default();
    style.vertical_rail.scroller.background = Background::Color(scroller_color);
    style.vertical_rail.scroller.border = Border {
        color: Color::TRANSPARENT,
        width: 0.0,
        radius: RADIUS.into(),
    };
    style.horizontal_rail.background = None;
    style.horizontal_rail.border = Border::default();
    style.horizontal_rail.scroller.background = Background::Color(scroller_color);
    style.horizontal_rail.scroller.border = Border {
        color: Color::TRANSPARENT,
        width: 0.0,
        radius: RADIUS.into(),
    };
    style
}
