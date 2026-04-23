//! Theme roles and visual modes shared across the widget layer.
//!
//! Free Vision's palette handling is more than a bag of colors: some modes
//! also change shadows, glyph choices, and button chrome. This module keeps
//! those concerns together so widgets can ask for intent-level roles instead
//! of baking visual policy into each control.

use super::{Color, Style};

/// Converts an ANSI/DOS 16-color slot into a fixed VGA RGB color.
///
/// Built-in themes should not depend on whatever palette remapping a terminal
/// emulator applies to its indexed colors. Resolving the classic 16-color
/// slots to explicit RGB values keeps the FV look stable across hosts.
const fn palette_color(index: u8) -> Color {
    match index & 0x0F {
        0x0 => Color::Rgb(0x00, 0x00, 0x00),
        0x1 => Color::Rgb(0xAA, 0x00, 0x00),
        0x2 => Color::Rgb(0x00, 0xAA, 0x00),
        0x3 => Color::Rgb(0xAA, 0x55, 0x00),
        0x4 => Color::Rgb(0x00, 0x00, 0xAA),
        0x5 => Color::Rgb(0xAA, 0x00, 0xAA),
        0x6 => Color::Rgb(0x00, 0xAA, 0xAA),
        0x7 => Color::Rgb(0xAA, 0xAA, 0xAA),
        0x8 => Color::Rgb(0x55, 0x55, 0x55),
        0x9 => Color::Rgb(0xFF, 0x55, 0x55),
        0xA => Color::Rgb(0x55, 0xFF, 0x55),
        0xB => Color::Rgb(0xFF, 0xFF, 0x55),
        0xC => Color::Rgb(0x55, 0x55, 0xFF),
        0xD => Color::Rgb(0xFF, 0x55, 0xFF),
        0xE => Color::Rgb(0x55, 0xFF, 0xFF),
        _ => Color::Rgb(0xFF, 0xFF, 0xFF),
    }
}

/// Converts a classic DOS text-mode attribute byte into the equivalent
/// fixed-color VGA style.
///
/// Free Vision palettes are authored in these attribute bytes, so using the
/// same encoding here lets the Rust theme stay aligned with the Pascal source
/// while still producing stable RGB output on modern terminals.
const fn dos_color_index(index: u8) -> u8 {
    match index & 0x0F {
        0x0 => 0,
        0x1 => 4,
        0x2 => 2,
        0x3 => 6,
        0x4 => 1,
        0x5 => 5,
        0x6 => 3,
        0x7 => 7,
        0x8 => 8,
        0x9 => 12,
        0xA => 10,
        0xB => 14,
        0xC => 9,
        0xD => 13,
        0xE => 11,
        _ => 15,
    }
}

const fn dos_style(attribute: u8) -> Style {
    Style::new(
        palette_color(dos_color_index(attribute & 0x0F)),
        palette_color(dos_color_index((attribute >> 4) & 0x0F)),
    )
}

/// High-level visual mode for the built-in theme families.
///
/// The mode is carried alongside resolved styles because some themes differ in
/// structure as well as color. Monochrome is the clearest example: it wants a
/// different button/shadow treatment, not just different palette entries.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    #[default]
    Color,
    BlackWhite,
    Monochrome,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PaletteFamily {
    #[default]
    Primary,
    Secondary,
    Tertiary,
}

/// A style modifier used for mnemonics and other highlighted text spans.
///
/// Widgets apply this on top of their current base style so highlighted text
/// stays visually coherent in normal, selected, disabled, and pressed states.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextEmphasis {
    pub bold: bool,
    pub underline: bool,
    pub reverse: bool,
}

impl TextEmphasis {
    #[must_use]
    pub const fn apply(self, base: Style) -> Style {
        base.with_bold(self.bold || base.bold)
            .with_underline(self.underline || base.underline)
            .with_reverse(self.reverse || base.reverse)
    }
}

/// Frame-drawing glyphs for windows and other bordered regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameGlyphs {
    pub top_left: char,
    pub top_right: char,
    pub bottom_left: char,
    pub bottom_right: char,
    pub horizontal: char,
    pub vertical: char,
    pub close: char,
    pub zoom: char,
    pub restore: char,
    pub grow_left: char,
    pub grow_right: char,
}

impl FrameGlyphs {
    pub const WINDOW_ACTIVE: Self = Self {
        top_left: '╔',
        top_right: '╗',
        bottom_left: '╚',
        bottom_right: '╝',
        horizontal: '═',
        vertical: '║',
        close: '■',
        zoom: '↑',
        restore: '↕',
        grow_left: '─',
        grow_right: '┘',
    };

    pub const WINDOW_INACTIVE: Self = Self {
        top_left: '┌',
        top_right: '┐',
        bottom_left: '└',
        bottom_right: '┘',
        horizontal: '─',
        vertical: '│',
        close: '·',
        zoom: '·',
        restore: '·',
        grow_left: '·',
        grow_right: '·',
    };

    pub const MONO_ACTIVE: Self = Self {
        top_left: '┌',
        top_right: '┐',
        bottom_left: '└',
        bottom_right: '┘',
        horizontal: '─',
        vertical: '│',
        close: '■',
        zoom: '■',
        restore: '■',
        grow_left: '■',
        grow_right: '■',
    };

    pub const MONO_INACTIVE: Self = Self {
        top_left: '┌',
        top_right: '┐',
        bottom_left: '└',
        bottom_right: '┘',
        horizontal: '─',
        vertical: '│',
        close: '·',
        zoom: '·',
        restore: '·',
        grow_left: '·',
        grow_right: '·',
    };
}

/// Popup menu frame and marker glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuPopupGlyphs {
    pub top_left: char,
    pub top_right: char,
    pub bottom_left: char,
    pub bottom_right: char,
    pub horizontal: char,
    pub vertical: char,
    pub separator_left: char,
    pub separator_right: char,
    pub separator_horizontal: char,
    pub submenu_marker: char,
}

impl MenuPopupGlyphs {
    pub const BOX: Self = Self {
        top_left: '┌',
        top_right: '┐',
        bottom_left: '└',
        bottom_right: '┘',
        horizontal: '─',
        vertical: '│',
        separator_left: '├',
        separator_right: '┤',
        separator_horizontal: '─',
        submenu_marker: '▶',
    };

    pub const MONO: Self = Self {
        top_left: '+',
        top_right: '+',
        bottom_left: '+',
        bottom_right: '+',
        horizontal: '-',
        vertical: '|',
        separator_left: '+',
        separator_right: '+',
        separator_horizontal: '-',
        submenu_marker: '>',
    };
}

/// Button-edge characters for normal and default buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ButtonChrome {
    pub normal_left: char,
    pub normal_right: char,
    pub default_left: char,
    pub default_right: char,
}

impl ButtonChrome {
    pub const BRACKETS: Self = Self {
        normal_left: ' ',
        normal_right: ' ',
        default_left: ' ',
        default_right: ' ',
    };

    pub const MONO: Self = Self {
        normal_left: '[',
        normal_right: ']',
        default_left: '<',
        default_right: '>',
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LabelTheme {
    pub normal_style: Style,
    pub light_style: Style,
    pub hotkey_style: Style,
    pub marker_char: char,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InputLineTheme {
    pub normal_style: Style,
    pub focused_style: Style,
    pub invalid_style: Style,
    pub selection_style: Style,
    pub cursor_style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HistoryTheme {
    pub arrow_style: Style,
    pub side_style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DropDownTheme {
    pub normal_style: Style,
    pub focused_style: Style,
    pub divider_style: Style,
    pub arrow_style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProgressBarTheme {
    pub empty_style: Style,
    pub filled_style: Style,
    pub label_style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GaugeTheme {
    pub normal_style: Style,
    pub other_style: Style,
    pub highlight_style: Style,
    pub empty_style: Style,
    pub filled_style: Style,
}

/// Palette roles for editor-style scrolling text views.
///
/// FV editors do not reuse input-line colors. Their selected text swaps to a
/// dedicated high-contrast attribute, so the editor needs its own role group
/// instead of borrowing single-line input styling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EditorTheme {
    pub normal_style: Style,
    pub focused_style: Style,
    pub selection_style: Style,
    pub indicator_style: Style,
    pub indicator_drag_style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListViewerTheme {
    pub normal_style: Style,
    pub focused_style: Style,
    pub selected_style: Style,
    pub divider_style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EmojiGridTheme {
    pub normal_style: Style,
    pub focused_style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OutlineTheme {
    pub normal_style: Style,
    pub expanded_style: Style,
    pub focused_style: Style,
    pub selected_style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ButtonTheme {
    pub normal_style: Style,
    pub default_style: Style,
    pub focused_style: Style,
    pub disabled_style: Style,
    pub pressed_style: Style,
    pub shadow_style: Style,
    pub hotkey_style: Style,
    pub chrome: ButtonChrome,
    pub default_emphasis: TextEmphasis,
    pub hotkey_emphasis: TextEmphasis,
    pub shadows_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClusterTheme {
    pub normal_style: Style,
    pub normal_hotkey_style: Style,
    pub selected_style: Style,
    pub selected_hotkey_style: Style,
    pub disabled_style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScrollBarTheme {
    pub track_style: Style,
    pub arrow_style: Style,
    pub thumb_style: Style,
    pub disabled_track_style: Style,
    pub horizontal_left_arrow: char,
    pub horizontal_right_arrow: char,
    pub vertical_up_arrow: char,
    pub vertical_down_arrow: char,
    pub track_char: char,
    pub thumb_char: char,
    pub disabled_track_char: char,
}

/// Contextual control palette family inherited from an owning container.
///
/// FV resolves most control colors through the owner chain, so the same
/// control type does not always have one global visual style. This groups the
/// control themes that tend to travel together inside a window/dialog family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlThemeSet {
    pub static_text_style: Style,
    pub file_info_pane_style: Style,
    pub label: LabelTheme,
    pub input_line: InputLineTheme,
    pub history: HistoryTheme,
    pub drop_down: DropDownTheme,
    pub progress_bar: ProgressBarTheme,
    pub gauge: GaugeTheme,
    pub editor: EditorTheme,
    pub list_viewer: ListViewerTheme,
    pub emoji_grid: EmojiGridTheme,
    pub outline: OutlineTheme,
    pub cluster: ClusterTheme,
    pub button: ButtonTheme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameTheme {
    pub active_frame_style: Style,
    pub inactive_frame_style: Style,
    pub dragging_frame_style: Style,
    pub active_icon_style: Style,
    pub inactive_icon_style: Style,
    pub dragging_icon_style: Style,
    pub timed_icon_style: Style,
    pub active_title_style: Style,
    pub inactive_title_style: Style,
    pub dragging_title_style: Style,
    pub active_content_style: Style,
    pub inactive_content_style: Style,
    pub dragging_content_style: Style,
    pub shadow_style: Style,
    pub active_glyphs: FrameGlyphs,
    pub inactive_glyphs: FrameGlyphs,
    pub dragging_glyphs: FrameGlyphs,
    pub shadows_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuBarTheme {
    pub normal_style: Style,
    pub normal_hotkey_style: Style,
    pub selected_style: Style,
    pub selected_hotkey_style: Style,
    pub disabled_style: Style,
    pub selected_disabled_style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuPopupTheme {
    pub normal_style: Style,
    pub normal_hotkey_style: Style,
    pub selected_style: Style,
    pub selected_hotkey_style: Style,
    pub disabled_style: Style,
    pub selected_disabled_style: Style,
    pub frame_style: Style,
    pub shadow_style: Style,
    pub glyphs: MenuPopupGlyphs,
    pub shadows_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StatusLineTheme {
    pub normal_style: Style,
    pub normal_hotkey_style: Style,
    pub selected_style: Style,
    pub selected_hotkey_style: Style,
    pub disabled_style: Style,
    pub selected_disabled_style: Style,
    pub feedback_error_style: Style,
    pub separator_style: Style,
    pub separator_text: &'static str,
}

/// Complete visual definition for the built-in widget set.
///
/// Applications can start from one of the built-in presets and then adjust the
/// individual role structs to produce custom palettes or full visual modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Theme {
    pub mode: ThemeMode,
    pub background_style: Style,
    pub background_pattern: char,
    pub desktop_controls: ControlThemeSet,
    pub window_controls: ControlThemeSet,
    pub dialog_controls: ControlThemeSet,
    pub scrollbar: ScrollBarTheme,
    pub window: FrameTheme,
    pub dialog: FrameTheme,
    pub menu_bar: MenuBarTheme,
    pub menu_popup: MenuPopupTheme,
    pub status_line: StatusLineTheme,
}

impl Theme {
    #[must_use]
    pub fn color() -> Self {
        Self {
            mode: ThemeMode::Color,
            background_style: Style::new(palette_color(4), palette_color(7)),
            background_pattern: '░',
            desktop_controls: ControlThemeSet {
                static_text_style: Style::new(Color::Default, Color::Default),
                file_info_pane_style: Style::new(Color::Default, Color::Default),
                label: LabelTheme {
                    normal_style: Style::new(Color::Default, Color::Default),
                    light_style: Style::new(Color::Default, Color::Default).with_bold(true),
                    hotkey_style: Style::new(Color::Default, Color::Default).with_bold(true),
                    marker_char: '»',
                },
                input_line: InputLineTheme {
                    normal_style: Style::new(palette_color(0), palette_color(7)),
                    focused_style: Style::new(palette_color(0), palette_color(7)),
                    invalid_style: Style::new(palette_color(15), palette_color(1)).with_bold(true),
                    selection_style: Style::new(palette_color(15), palette_color(4)),
                    cursor_style: Style::new(palette_color(0), palette_color(7)).with_reverse(true),
                },
                history: HistoryTheme {
                    arrow_style: Style::new(Color::Default, Color::Default),
                    side_style: Style::new(Color::Default, Color::Default),
                },
                drop_down: DropDownTheme {
                    normal_style: Style::new(Color::Default, Color::Default),
                    focused_style: Style::new(Color::Default, Color::Default),
                    divider_style: Style::new(Color::Default, Color::Default),
                    arrow_style: Style::new(Color::Default, Color::Default),
                },
                progress_bar: ProgressBarTheme {
                    empty_style: Style::new(palette_color(15), palette_color(4)),
                    filled_style: Style::new(palette_color(15), palette_color(2)),
                    label_style: Style::new(palette_color(15), Color::Default).with_bold(true),
                },
                gauge: GaugeTheme {
                    normal_style: Style::new(palette_color(15), palette_color(4)),
                    other_style: Style::new(palette_color(15), palette_color(4)),
                    highlight_style: Style::new(palette_color(14), palette_color(4))
                        .with_bold(true),
                    empty_style: Style::new(palette_color(15), palette_color(4)),
                    filled_style: Style::new(palette_color(15), palette_color(2)),
                },
                editor: EditorTheme {
                    normal_style: Style::new(palette_color(0), palette_color(7)),
                    focused_style: Style::new(palette_color(0), palette_color(7)),
                    selection_style: Style::new(palette_color(15), palette_color(4)),
                    indicator_style: Style::new(Color::Default, Color::Default),
                    indicator_drag_style: Style::new(Color::Default, Color::Default),
                },
                list_viewer: ListViewerTheme {
                    normal_style: Style::new(Color::Default, Color::Default),
                    focused_style: Style::new(Color::Default, Color::Default).with_reverse(true),
                    selected_style: Style::new(Color::Default, Color::Default),
                    divider_style: Style::new(Color::Default, Color::Default),
                },
                emoji_grid: EmojiGridTheme {
                    normal_style: Style::new(Color::Default, Color::Default),
                    focused_style: Style::new(Color::Default, Color::Default).with_reverse(true),
                },
                outline: OutlineTheme {
                    normal_style: Style::new(Color::Default, Color::Default),
                    expanded_style: Style::new(Color::Default, Color::Default),
                    focused_style: Style::new(Color::Default, Color::Default).with_reverse(true),
                    selected_style: Style::new(Color::Default, Color::Default),
                },
                cluster: ClusterTheme {
                    normal_style: Style::new(Color::Default, Color::Default),
                    normal_hotkey_style: Style::new(Color::Default, Color::Default).with_bold(true),
                    selected_style: Style::new(Color::Default, Color::Default).with_reverse(true),
                    selected_hotkey_style: Style::new(Color::Default, Color::Default)
                        .with_reverse(true)
                        .with_bold(true),
                    disabled_style: Style::new(palette_color(8), Color::Default),
                },
                button: ButtonTheme {
                    normal_style: Style::new(Color::Default, Color::Default),
                    default_style: Style::new(Color::Default, Color::Default),
                    focused_style: Style::new(Color::Default, Color::Default).with_reverse(true),
                    disabled_style: Style::new(palette_color(8), Color::Default),
                    pressed_style: Style::new(Color::Default, Color::Default)
                        .with_reverse(true)
                        .with_bold(true),
                    shadow_style: Style::new(palette_color(0), Color::Default),
                    hotkey_style: Style::new(Color::Default, Color::Default).with_bold(true),
                    chrome: ButtonChrome::BRACKETS,
                    default_emphasis: TextEmphasis {
                        bold: true,
                        underline: false,
                        reverse: false,
                    },
                    hotkey_emphasis: TextEmphasis {
                        bold: true,
                        underline: true,
                        reverse: false,
                    },
                    shadows_enabled: true,
                },
            },
            window_controls: ControlThemeSet {
                static_text_style: dos_style(0x1E),
                file_info_pane_style: dos_style(0x1E),
                label: LabelTheme {
                    normal_style: Style::new(Color::Default, Color::Default),
                    light_style: Style::new(Color::Default, Color::Default).with_bold(true),
                    hotkey_style: Style::new(Color::Default, Color::Default).with_bold(true),
                    marker_char: '»',
                },
                input_line: InputLineTheme {
                    normal_style: dos_style(0x17),
                    focused_style: dos_style(0x17),
                    invalid_style: Style::new(palette_color(15), palette_color(4)).with_bold(true),
                    selection_style: Style::new(palette_color(15), palette_color(4)),
                    cursor_style: dos_style(0x17).with_reverse(true),
                },
                history: HistoryTheme {
                    arrow_style: dos_style(0x10),
                    side_style: dos_style(0x17),
                },
                drop_down: DropDownTheme {
                    normal_style: dos_style(0x17),
                    focused_style: dos_style(0x1F),
                    divider_style: dos_style(0x17),
                    arrow_style: dos_style(0x17),
                },
                progress_bar: ProgressBarTheme {
                    empty_style: dos_style(0x17),
                    filled_style: dos_style(0x2F),
                    label_style: Style::new(palette_color(15), Color::Default).with_bold(true),
                },
                gauge: GaugeTheme {
                    normal_style: dos_style(0x1E),
                    other_style: dos_style(0x17),
                    highlight_style: dos_style(0x1F),
                    empty_style: dos_style(0x17),
                    filled_style: dos_style(0x2F),
                },
                editor: EditorTheme {
                    // FV resolves TEditor via:
                    // CEditor -> CBlueWindow -> CAppColor
                    //   normal text   (entry 6) -> $1E
                    //   selected text (entry 7) -> $71
                    normal_style: dos_style(0x1E),
                    focused_style: dos_style(0x1E),
                    selection_style: dos_style(0x71),
                    indicator_style: dos_style(0x1F),
                    indicator_drag_style: dos_style(0x1A),
                },
                list_viewer: ListViewerTheme {
                    normal_style: dos_style(0x17),
                    focused_style: dos_style(0x1F),
                    selected_style: dos_style(0x17),
                    divider_style: dos_style(0x17),
                },
                emoji_grid: EmojiGridTheme {
                    normal_style: dos_style(0x17),
                    focused_style: dos_style(0x0F),
                },
                outline: OutlineTheme {
                    // For consistency with the FV-style directory tree in the
                    // change-directory dialog, the concrete Rust `Outline`
                    // uses the same row palette contract as the owner list
                    // viewer family.
                    expanded_style: dos_style(0x17),
                    focused_style: dos_style(0x1F),
                    selected_style: dos_style(0x17),
                    normal_style: dos_style(0x17),
                },
                cluster: ClusterTheme {
                    normal_style: dos_style(0x17),
                    normal_hotkey_style: dos_style(0x1F),
                    selected_style: dos_style(0x1F),
                    selected_hotkey_style: dos_style(0x1F).with_bold(true),
                    disabled_style: dos_style(0x18),
                },
                button: ButtonTheme {
                    normal_style: dos_style(0x17),
                    default_style: dos_style(0x17).with_bold(true),
                    focused_style: dos_style(0x1F),
                    disabled_style: dos_style(0x18),
                    pressed_style: dos_style(0x1F).with_bold(true),
                    shadow_style: dos_style(0x08),
                    // FV button mnemonics stay yellow across normal and
                    // default button bodies; the active button background is
                    // borrowed later when the widget resolves the final style.
                    hotkey_style: dos_style(0x0E),
                    chrome: ButtonChrome::BRACKETS,
                    default_emphasis: TextEmphasis {
                        bold: true,
                        underline: false,
                        reverse: false,
                    },
                    hotkey_emphasis: TextEmphasis {
                        bold: true,
                        underline: true,
                        reverse: false,
                    },
                    shadows_enabled: true,
                },
            },
            dialog_controls: ControlThemeSet {
                static_text_style: dos_style(0x70),
                file_info_pane_style: dos_style(0x13),
                label: LabelTheme {
                    normal_style: dos_style(0x70),
                    light_style: dos_style(0x7F),
                    hotkey_style: dos_style(0x7E),
                    marker_char: '»',
                },
                input_line: InputLineTheme {
                    // FV resolves dialog input lines via:
                    // CInputLine -> CGrayDialog -> CAppColor
                    //   normal/focused text  (entry 19) -> $1F
                    //   selected text        (entry 20) -> $2F
                    // The Rust port draws the text cursor through the surface
                    // rather than a hardware cursor, so we keep a reverse
                    // version of the resolved focused field color here.
                    normal_style: dos_style(0x1F),
                    focused_style: dos_style(0x1F),
                    invalid_style: Style::new(palette_color(15), palette_color(4)).with_bold(true),
                    selection_style: dos_style(0x2F),
                    cursor_style: dos_style(0x1F).with_reverse(true),
                },
                history: HistoryTheme {
                    // FV resolves the dedicated history control through
                    // CHistory -> CGrayDialog -> CAppColor:
                    //   arrow cell (entry 22) -> black on green  ($20)
                    //   side cells (entry 23) -> gray on green   ($27)
                    arrow_style: dos_style(0x20),
                    side_style: dos_style(0x27),
                },
                drop_down: DropDownTheme {
                    // This is a Rust extension rather than a native FV
                    // control, but it is intentionally styled like a compact,
                    // read-only blue field with a spacer and a scrollbar-tip
                    // drop-arrow segment.
                    normal_style: dos_style(0x1F),
                    focused_style: dos_style(0x1F),
                    divider_style: dos_style(0x1F),
                    arrow_style: dos_style(0x31),
                },
                progress_bar: ProgressBarTheme {
                    // This is a Rust extension. Blue for the unfinished
                    // portion and green for completed work keeps it readable
                    // while still feeling at home in the FV palette.
                    empty_style: dos_style(0x1F),
                    filled_style: dos_style(0x2F),
                    label_style: Style::new(palette_color(15), Color::Default).with_bold(true),
                },
                gauge: GaugeTheme {
                    // FV's status family uses the owner's palette for normal
                    // text plus a dedicated filled/empty bar pair.
                    normal_style: dos_style(0x70),
                    other_style: dos_style(0x70),
                    highlight_style: dos_style(0x7F),
                    empty_style: dos_style(0x1F),
                    filled_style: dos_style(0x2F),
                },
                editor: EditorTheme {
                    // FV resolves TMemo via:
                    // CMemo -> CGrayDialog -> CAppColor
                    //   normal text   (entry 26) -> $30
                    //   selected text (entry 27) -> $2F
                    normal_style: dos_style(0x30),
                    focused_style: dos_style(0x30),
                    selection_style: dos_style(0x2F),
                    indicator_style: dos_style(0x1F),
                    indicator_drag_style: dos_style(0x1A),
                },
                list_viewer: ListViewerTheme {
                    // FV resolves dialog list viewers via:
                    // CListViewer -> CGrayDialog -> CAppColor
                    //   normal/inactive (entry 26) -> $30
                    //   focused         (entry 27) -> $2F
                    //   selected        (entry 28) -> $3E
                    //   divider         (entry 29) -> $31
                    normal_style: dos_style(0x30),
                    focused_style: dos_style(0x2F),
                    selected_style: dos_style(0x3E),
                    divider_style: dos_style(0x31),
                },
                emoji_grid: EmojiGridTheme {
                    // Emoji cells need a calmer highlight than the default
                    // green list focus, so the picker gets a dedicated slot.
                    normal_style: dos_style(0x30),
                    focused_style: dos_style(0x0F),
                },
                outline: OutlineTheme {
                    // Match the change-directory tree visual contract.
                    expanded_style: dos_style(0x30),
                    focused_style: dos_style(0x2F),
                    selected_style: dos_style(0x3E),
                    normal_style: dos_style(0x30),
                },
                cluster: ClusterTheme {
                    // FV resolves dialog clusters via:
                    // CCluster -> CGrayDialog -> CAppColor
                    //   normal text       (entry 16) -> $30
                    //   selected text     (entry 17) -> $3F
                    //   shortcut text     (entry 18) -> $3E
                    //   disabled text     (entry 31) -> $38
                    normal_style: dos_style(0x30),
                    normal_hotkey_style: dos_style(0x3E),
                    selected_style: dos_style(0x3F),
                    selected_hotkey_style: dos_style(0x3E),
                    disabled_style: dos_style(0x38),
                },
                button: ButtonTheme {
                    normal_style: dos_style(0x20),
                    default_style: dos_style(0x2B),
                    focused_style: dos_style(0x2F),
                    disabled_style: Style::new(palette_color(0), palette_color(8)),
                    pressed_style: Style::new(palette_color(0), palette_color(7)).with_bold(true),
                    shadow_style: Style::new(palette_color(0), palette_color(7)),
                    // FV keeps the button hotkey itself yellow, even on the
                    // green default button. The widget preserves the current
                    // button background while taking only the mnemonic
                    // foreground from this slot.
                    hotkey_style: dos_style(0x0E),
                    chrome: ButtonChrome::BRACKETS,
                    default_emphasis: TextEmphasis {
                        bold: false,
                        underline: false,
                        reverse: false,
                    },
                    hotkey_emphasis: TextEmphasis {
                        bold: true,
                        underline: true,
                        reverse: false,
                    },
                    shadows_enabled: true,
                },
            },
            scrollbar: ScrollBarTheme {
                track_style: dos_style(0x31),
                arrow_style: dos_style(0x31),
                thumb_style: dos_style(0x31),
                disabled_track_style: dos_style(0x31),
                horizontal_left_arrow: '◄',
                horizontal_right_arrow: '►',
                vertical_up_arrow: '▲',
                vertical_down_arrow: '▼',
                track_char: '▒',
                thumb_char: '■',
                disabled_track_char: '▓',
            },
            window: FrameTheme {
                active_frame_style: dos_style(0x1F),
                inactive_frame_style: dos_style(0x17),
                dragging_frame_style: dos_style(0x1A),
                active_icon_style: dos_style(0x1A),
                inactive_icon_style: dos_style(0x17),
                dragging_icon_style: dos_style(0x1A),
                timed_icon_style: dos_style(0x1A),
                active_title_style: dos_style(0x1F),
                inactive_title_style: dos_style(0x17),
                dragging_title_style: dos_style(0x1A),
                active_content_style: dos_style(0x17),
                inactive_content_style: dos_style(0x17),
                dragging_content_style: dos_style(0x17),
                shadow_style: dos_style(0x08),
                active_glyphs: FrameGlyphs::WINDOW_ACTIVE,
                inactive_glyphs: FrameGlyphs::WINDOW_INACTIVE,
                dragging_glyphs: FrameGlyphs::WINDOW_INACTIVE,
                shadows_enabled: true,
            },
            dialog: FrameTheme {
                active_frame_style: Style::new(palette_color(15), palette_color(7)),
                inactive_frame_style: Style::new(palette_color(8), palette_color(7)),
                dragging_frame_style: dos_style(0x7A),
                active_icon_style: Style::new(palette_color(2), palette_color(7)),
                inactive_icon_style: Style::new(palette_color(8), palette_color(7)),
                dragging_icon_style: dos_style(0x7A),
                timed_icon_style: dos_style(0x74),
                active_title_style: Style::new(palette_color(15), palette_color(7)).with_bold(true),
                inactive_title_style: Style::new(palette_color(8), palette_color(7)),
                dragging_title_style: dos_style(0x7A),
                active_content_style: Style::new(palette_color(0), palette_color(7)),
                inactive_content_style: Style::new(palette_color(8), palette_color(7)),
                dragging_content_style: Style::new(palette_color(0), palette_color(7)),
                shadow_style: dos_style(0x08),
                active_glyphs: FrameGlyphs::WINDOW_ACTIVE,
                inactive_glyphs: FrameGlyphs::WINDOW_INACTIVE,
                dragging_glyphs: FrameGlyphs::WINDOW_INACTIVE,
                shadows_enabled: true,
            },
            // Pascal `menus.pas` draws menu/status chrome from the shared
            // six-entry menu palette:
            //   normal           -> GetColor($0301)
            //   disabled         -> GetColor($0202)
            //   selected         -> GetColor($0604)
            //   selected disable -> GetColor($0505)
            // Encoding those resolved DOS attributes directly keeps the Rust
            // port aligned with FV's visual model instead of re-deriving the
            // colors ad hoc at each call site.
            menu_bar: MenuBarTheme {
                normal_style: dos_style(0x70),
                normal_hotkey_style: dos_style(0x74),
                selected_style: dos_style(0x20),
                selected_hotkey_style: dos_style(0x24),
                disabled_style: dos_style(0x78),
                selected_disabled_style: dos_style(0x28),
            },
            menu_popup: MenuPopupTheme {
                normal_style: dos_style(0x70),
                normal_hotkey_style: dos_style(0x74),
                selected_style: dos_style(0x20),
                selected_hotkey_style: dos_style(0x24),
                disabled_style: dos_style(0x78),
                selected_disabled_style: dos_style(0x28),
                frame_style: dos_style(0x70),
                shadow_style: dos_style(0x08),
                glyphs: MenuPopupGlyphs::BOX,
                shadows_enabled: true,
            },
            status_line: StatusLineTheme {
                normal_style: dos_style(0x70),
                normal_hotkey_style: dos_style(0x74),
                selected_style: dos_style(0x20),
                selected_hotkey_style: dos_style(0x24),
                disabled_style: dos_style(0x78),
                selected_disabled_style: dos_style(0x28),
                feedback_error_style: Style::new(palette_color(15), palette_color(1))
                    .with_bold(true),
                separator_style: dos_style(0x70),
                separator_text: "│ ",
            },
        }
    }

    #[must_use]
    pub fn black_white() -> Self {
        let mut theme = Self::color();
        theme.mode = ThemeMode::BlackWhite;
        theme.background_style = Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.file_info_pane_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.label.normal_style = Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.static_text_style = Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.label.light_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.desktop_controls.label.hotkey_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.desktop_controls.input_line.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.input_line.focused_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.history.side_style = Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.history.arrow_style = Style::new(palette_color(0), palette_color(7));
        theme.desktop_controls.drop_down.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.drop_down.focused_style =
            Style::new(palette_color(0), palette_color(7));
        theme.desktop_controls.drop_down.divider_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.drop_down.arrow_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.editor.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.editor.focused_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.editor.selection_style =
            Style::new(palette_color(0), palette_color(7));
        theme.desktop_controls.list_viewer.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.list_viewer.focused_style =
            Style::new(palette_color(0), palette_color(7));
        theme.desktop_controls.list_viewer.selected_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.list_viewer.divider_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.emoji_grid.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.emoji_grid.focused_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.desktop_controls.outline.expanded_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.outline.focused_style =
            Style::new(palette_color(0), palette_color(7));
        theme.desktop_controls.outline.selected_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.outline.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.cluster.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.cluster.normal_hotkey_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.desktop_controls.cluster.selected_style =
            Style::new(palette_color(0), palette_color(7));
        theme.desktop_controls.cluster.selected_hotkey_style =
            Style::new(palette_color(0), palette_color(7)).with_bold(true);
        theme.desktop_controls.cluster.disabled_style =
            Style::new(palette_color(7), palette_color(0));
        theme.desktop_controls.input_line.cursor_style =
            Style::new(palette_color(15), palette_color(0)).with_reverse(true);
        theme.desktop_controls.button.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.button.default_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.desktop_controls.button.focused_style =
            Style::new(palette_color(15), palette_color(0)).with_reverse(true);
        theme.desktop_controls.button.pressed_style =
            Style::new(palette_color(15), palette_color(0))
                .with_reverse(true)
                .with_bold(true);
        theme.desktop_controls.button.shadow_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.button.hotkey_style = dos_style(0x70);
        theme.desktop_controls.button.shadows_enabled = true;
        theme.window_controls = theme.desktop_controls;
        theme.window_controls.file_info_pane_style =
            Style::new(palette_color(15), palette_color(0));
        theme.window_controls.editor.normal_style = dos_style(0x07);
        theme.window_controls.editor.focused_style = dos_style(0x07);
        theme.window_controls.editor.selection_style = dos_style(0x70);
        theme.window_controls.editor.indicator_style = dos_style(0x0F);
        theme.window_controls.editor.indicator_drag_style = dos_style(0x07);
        theme.dialog_controls.label.normal_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog_controls.static_text_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog_controls.file_info_pane_style = dos_style(0x07);
        theme.dialog_controls.label.light_style =
            Style::new(palette_color(15), palette_color(7)).with_bold(true);
        theme.dialog_controls.label.hotkey_style =
            Style::new(palette_color(15), palette_color(7)).with_bold(true);
        theme.dialog_controls.input_line.normal_style = dos_style(0x0F);
        theme.dialog_controls.input_line.focused_style = dos_style(0x0F);
        theme.dialog_controls.input_line.selection_style = dos_style(0x70);
        theme.dialog_controls.history.side_style = dos_style(0x07);
        theme.dialog_controls.history.arrow_style = dos_style(0x70);
        theme.dialog_controls.drop_down.normal_style = dos_style(0x07);
        theme.dialog_controls.drop_down.focused_style = dos_style(0x70);
        theme.dialog_controls.drop_down.divider_style = dos_style(0x07);
        theme.dialog_controls.drop_down.arrow_style = dos_style(0x70);
        theme.dialog_controls.progress_bar.empty_style = dos_style(0x07);
        theme.dialog_controls.progress_bar.filled_style = dos_style(0x70);
        theme.dialog_controls.progress_bar.label_style = dos_style(0x0F);
        theme.dialog_controls.gauge.normal_style = dos_style(0x07);
        theme.dialog_controls.gauge.other_style = dos_style(0x07);
        theme.dialog_controls.gauge.highlight_style = dos_style(0x0F);
        theme.dialog_controls.gauge.empty_style = dos_style(0x07);
        theme.dialog_controls.gauge.filled_style = dos_style(0x70);
        theme.dialog_controls.editor.normal_style = dos_style(0x07);
        theme.dialog_controls.editor.focused_style = dos_style(0x07);
        theme.dialog_controls.editor.selection_style = dos_style(0x70);
        theme.dialog_controls.editor.indicator_style = dos_style(0x0F);
        theme.dialog_controls.editor.indicator_drag_style = dos_style(0x07);
        theme.dialog_controls.list_viewer.normal_style = dos_style(0x07);
        theme.dialog_controls.list_viewer.focused_style = dos_style(0x70);
        theme.dialog_controls.list_viewer.selected_style = dos_style(0x0F);
        theme.dialog_controls.list_viewer.divider_style = dos_style(0x07);
        theme.dialog_controls.emoji_grid.normal_style = dos_style(0x07);
        theme.dialog_controls.emoji_grid.focused_style = dos_style(0x0F);
        theme.dialog_controls.outline.expanded_style = dos_style(0x70);
        theme.dialog_controls.outline.focused_style = dos_style(0x70);
        theme.dialog_controls.outline.selected_style =
            Style::new(palette_color(15), palette_color(7));
        theme.dialog_controls.outline.normal_style =
            Style::new(palette_color(15), palette_color(7));
        theme.dialog_controls.cluster.normal_style = dos_style(0x07);
        theme.dialog_controls.cluster.normal_hotkey_style = dos_style(0x0F);
        theme.dialog_controls.cluster.selected_style = dos_style(0x0F);
        theme.dialog_controls.cluster.selected_hotkey_style = dos_style(0x0F);
        theme.dialog_controls.cluster.disabled_style = dos_style(0x78);
        theme.dialog_controls.input_line.cursor_style = dos_style(0x0F).with_reverse(true);
        theme.dialog_controls.button.normal_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog_controls.button.default_style =
            Style::new(palette_color(15), palette_color(7));
        theme.dialog_controls.button.focused_style =
            Style::new(palette_color(15), palette_color(7)).with_reverse(true);
        theme.dialog_controls.button.pressed_style =
            Style::new(palette_color(0), palette_color(7)).with_bold(true);
        theme.dialog_controls.button.shadow_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog_controls.button.hotkey_style = dos_style(0x70);
        theme.dialog_controls.button.shadows_enabled = true;
        theme.scrollbar.track_style = Style::new(palette_color(15), palette_color(0));
        theme.scrollbar.arrow_style = Style::new(palette_color(15), palette_color(0));
        theme.scrollbar.thumb_style = Style::new(palette_color(15), palette_color(0));
        theme.scrollbar.disabled_track_style = Style::new(palette_color(7), palette_color(0));
        theme.window.active_frame_style = Style::new(palette_color(15), palette_color(0));
        theme.window.active_icon_style = Style::new(palette_color(15), palette_color(0));
        theme.window.timed_icon_style = theme.window.active_icon_style;
        theme.window.active_title_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.window.active_content_style = Style::new(palette_color(15), palette_color(0));
        theme.window.inactive_frame_style = Style::new(palette_color(7), palette_color(0));
        theme.window.inactive_icon_style = Style::new(palette_color(7), palette_color(0));
        theme.window.inactive_title_style = Style::new(palette_color(7), palette_color(0));
        theme.window.inactive_content_style = Style::new(palette_color(7), palette_color(0));
        theme.window.dragging_frame_style = Style::new(palette_color(15), palette_color(0));
        theme.window.dragging_icon_style = Style::new(palette_color(15), palette_color(0));
        theme.window.dragging_title_style = Style::new(palette_color(15), palette_color(0));
        theme.window.dragging_content_style = Style::new(palette_color(15), palette_color(0));
        theme.dialog.active_frame_style = Style::new(palette_color(15), palette_color(7));
        theme.dialog.active_icon_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog.timed_icon_style = Style::new(palette_color(1), palette_color(7));
        theme.dialog.active_title_style =
            Style::new(palette_color(15), palette_color(7)).with_bold(true);
        theme.dialog.active_content_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog.dragging_frame_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog.dragging_icon_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog.dragging_title_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog.dragging_content_style = Style::new(palette_color(0), palette_color(7));
        theme.status_line.disabled_style = Style::new(palette_color(8), palette_color(0));
        theme.status_line.selected_disabled_style =
            Style::new(palette_color(8), palette_color(7)).with_bold(true);
        theme
    }

    #[must_use]
    pub fn monochrome() -> Self {
        let mut theme = Self::black_white();
        theme.mode = ThemeMode::Monochrome;
        theme.background_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog_controls.input_line.normal_style = dos_style(0x07);
        theme.dialog_controls.input_line.focused_style = dos_style(0x07);
        theme.dialog_controls.input_line.cursor_style = dos_style(0x07).with_reverse(true);
        theme.dialog_controls.history.side_style = dos_style(0x07);
        theme.dialog_controls.history.arrow_style = dos_style(0x70);
        theme.dialog_controls.drop_down.normal_style = dos_style(0x07);
        theme.dialog_controls.drop_down.focused_style = dos_style(0x70);
        theme.dialog_controls.drop_down.divider_style = dos_style(0x07);
        theme.dialog_controls.drop_down.arrow_style = dos_style(0x70);
        theme.dialog_controls.progress_bar.empty_style = dos_style(0x07);
        theme.dialog_controls.progress_bar.filled_style = dos_style(0x70);
        theme.dialog_controls.progress_bar.label_style = dos_style(0x0F);
        theme.dialog_controls.gauge.normal_style = dos_style(0x07);
        theme.dialog_controls.gauge.other_style = dos_style(0x07);
        theme.dialog_controls.gauge.highlight_style = dos_style(0x0F);
        theme.dialog_controls.gauge.empty_style = dos_style(0x07);
        theme.dialog_controls.gauge.filled_style = dos_style(0x70);
        theme.window_controls.editor.normal_style = dos_style(0x07);
        theme.window_controls.editor.focused_style = dos_style(0x07);
        theme.window_controls.editor.selection_style = dos_style(0x70);
        theme.window_controls.editor.indicator_style = dos_style(0x0F);
        theme.window_controls.editor.indicator_drag_style = dos_style(0x07);
        theme.dialog_controls.editor.normal_style = dos_style(0x07);
        theme.dialog_controls.editor.focused_style = dos_style(0x07);
        theme.dialog_controls.editor.selection_style = dos_style(0x70);
        theme.dialog_controls.editor.indicator_style = dos_style(0x0F);
        theme.dialog_controls.editor.indicator_drag_style = dos_style(0x07);
        theme.dialog_controls.list_viewer.normal_style = dos_style(0x07);
        theme.dialog_controls.list_viewer.focused_style = dos_style(0x70);
        theme.dialog_controls.list_viewer.selected_style = dos_style(0x0F);
        theme.dialog_controls.list_viewer.divider_style = dos_style(0x07);
        theme.dialog_controls.emoji_grid.normal_style = dos_style(0x07);
        theme.dialog_controls.emoji_grid.focused_style = dos_style(0x0F);
        theme.dialog_controls.cluster.normal_style = dos_style(0x07);
        theme.dialog_controls.cluster.normal_hotkey_style = dos_style(0x0F);
        theme.dialog_controls.cluster.selected_style = dos_style(0x0F);
        theme.dialog_controls.cluster.selected_hotkey_style = dos_style(0x0F);
        theme.dialog_controls.cluster.disabled_style = dos_style(0x70);
        theme.desktop_controls.button.chrome = ButtonChrome::MONO;
        theme.window_controls.button.chrome = ButtonChrome::MONO;
        theme.dialog_controls.button.chrome = ButtonChrome::MONO;
        theme.desktop_controls.button.shadows_enabled = false;
        theme.window_controls.button.shadows_enabled = false;
        theme.dialog_controls.button.shadows_enabled = false;
        theme.desktop_controls.button.shadow_style = Style::new(palette_color(0), Color::Default);
        theme.window_controls.button.shadow_style = Style::new(palette_color(0), palette_color(0));
        theme.dialog_controls.button.shadow_style = Style::new(palette_color(0), palette_color(7));
        theme.scrollbar.horizontal_left_arrow = '<';
        theme.scrollbar.horizontal_right_arrow = '>';
        theme.scrollbar.vertical_up_arrow = '^';
        theme.scrollbar.vertical_down_arrow = 'v';
        theme.desktop_controls.button.focused_style =
            theme.desktop_controls.button.focused_style.with_bold(true);
        theme.desktop_controls.button.disabled_style =
            Style::new(palette_color(7), palette_color(0));
        theme.window_controls.button.focused_style =
            theme.window_controls.button.focused_style.with_bold(true);
        theme.window_controls.button.disabled_style =
            Style::new(palette_color(7), palette_color(0));
        theme.dialog_controls.button.focused_style =
            theme.dialog_controls.button.focused_style.with_bold(true);
        theme.dialog_controls.button.disabled_style =
            Style::new(palette_color(7), palette_color(0));
        theme.desktop_controls.button.hotkey_emphasis = TextEmphasis {
            bold: true,
            underline: false,
            reverse: false,
        };
        theme.window_controls.button.hotkey_emphasis =
            theme.desktop_controls.button.hotkey_emphasis;
        theme.dialog_controls.button.hotkey_emphasis =
            theme.desktop_controls.button.hotkey_emphasis;
        // FV monochrome keeps the same frame/menu box characters; it changes
        // attributes and shadows rather than swapping to ASCII borders.
        theme.menu_popup.shadows_enabled = false;
        theme.menu_popup.shadow_style = Style::new(Color::Default, Color::Default);
        theme.window.active_icon_style = theme.window.active_frame_style;
        theme.window.inactive_icon_style = theme.window.inactive_frame_style;
        theme.window.dragging_icon_style = theme.window.dragging_frame_style;
        theme.window.timed_icon_style = theme.window.active_icon_style;
        theme.dialog.active_icon_style = theme.dialog.active_frame_style;
        theme.dialog.inactive_icon_style = theme.dialog.inactive_frame_style;
        theme.dialog.dragging_icon_style = theme.dialog.dragging_frame_style;
        theme.dialog.timed_icon_style = theme.dialog.active_icon_style;
        theme.window.shadows_enabled = false;
        theme.dialog.shadows_enabled = false;
        theme.window.shadow_style = Style::new(Color::Default, Color::Default);
        theme.dialog.shadow_style = Style::new(Color::Default, Color::Default);
        theme.status_line.selected_style = theme.status_line.selected_style.with_reverse(true);
        theme.menu_bar.selected_style = theme.menu_bar.selected_style.with_reverse(true);
        theme.menu_popup.selected_style = theme.menu_popup.selected_style.with_reverse(true);
        theme.menu_bar.normal_hotkey_style = theme.menu_bar.normal_style.with_bold(true);
        theme.menu_bar.selected_hotkey_style = theme.menu_bar.selected_style.with_bold(true);
        theme.menu_popup.normal_hotkey_style = theme.menu_popup.normal_style.with_bold(true);
        theme.menu_popup.selected_hotkey_style = theme.menu_popup.selected_style.with_bold(true);
        theme.status_line.normal_hotkey_style = theme.status_line.normal_style.with_bold(true);
        theme.status_line.selected_hotkey_style = theme.status_line.selected_style.with_bold(true);
        theme.desktop_controls.cluster.normal_hotkey_style = theme
            .desktop_controls
            .cluster
            .normal_hotkey_style
            .with_bold(true);
        theme.desktop_controls.cluster.selected_hotkey_style = theme
            .desktop_controls
            .cluster
            .selected_hotkey_style
            .with_bold(true);
        theme.window_controls.cluster.normal_hotkey_style = theme
            .window_controls
            .cluster
            .normal_hotkey_style
            .with_bold(true);
        theme.window_controls.cluster.selected_hotkey_style = theme
            .window_controls
            .cluster
            .selected_hotkey_style
            .with_bold(true);
        theme.dialog_controls.cluster.normal_hotkey_style = theme
            .dialog_controls
            .cluster
            .normal_hotkey_style
            .with_bold(true);
        theme.dialog_controls.cluster.selected_hotkey_style = theme
            .dialog_controls
            .cluster
            .selected_hotkey_style
            .with_bold(true);
        theme.desktop_controls.label.marker_char = ' ';
        theme.window_controls.label.marker_char = ' ';
        theme.dialog_controls.label.marker_char = ' ';
        theme
    }

    #[must_use]
    pub fn dark() -> Self {
        let mut theme = Self::color();
        theme.mode = ThemeMode::Dark;
        theme.background_style = Style::new(palette_color(8), palette_color(0));
        theme.desktop_controls.file_info_pane_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.label.normal_style = Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.label.light_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.desktop_controls.label.hotkey_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.desktop_controls.input_line.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.input_line.focused_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.history.side_style = Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.history.arrow_style = Style::new(palette_color(0), palette_color(6));
        theme.desktop_controls.drop_down.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.drop_down.focused_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.desktop_controls.drop_down.divider_style =
            Style::new(palette_color(8), palette_color(0));
        theme.desktop_controls.drop_down.arrow_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.editor.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.editor.focused_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.editor.selection_style =
            Style::new(palette_color(0), palette_color(7));
        theme.desktop_controls.list_viewer.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.list_viewer.focused_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.desktop_controls.list_viewer.selected_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.list_viewer.divider_style =
            Style::new(palette_color(8), palette_color(0));
        theme.desktop_controls.emoji_grid.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.emoji_grid.focused_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.desktop_controls.outline.expanded_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.outline.focused_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.desktop_controls.outline.selected_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.outline.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.cluster.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.cluster.normal_hotkey_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.desktop_controls.cluster.selected_style =
            Style::new(palette_color(0), palette_color(6));
        theme.desktop_controls.cluster.selected_hotkey_style =
            Style::new(palette_color(0), palette_color(6)).with_bold(true);
        theme.desktop_controls.cluster.disabled_style =
            Style::new(palette_color(8), palette_color(0));
        theme.desktop_controls.input_line.cursor_style =
            Style::new(palette_color(0), palette_color(15));
        theme.desktop_controls.button.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.button.default_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.desktop_controls.button.focused_style =
            Style::new(palette_color(0), palette_color(6));
        theme.desktop_controls.button.pressed_style =
            Style::new(palette_color(15), palette_color(4)).with_bold(true);
        theme.desktop_controls.button.shadow_style = Style::new(palette_color(8), palette_color(0));
        theme.desktop_controls.button.hotkey_style = dos_style(0x71);
        theme.desktop_controls.button.shadows_enabled = true;
        theme.scrollbar.track_style = Style::new(palette_color(14), palette_color(0));
        theme.scrollbar.arrow_style = Style::new(palette_color(14), palette_color(0));
        theme.scrollbar.thumb_style = Style::new(palette_color(15), palette_color(0));
        theme.scrollbar.disabled_track_style = Style::new(palette_color(8), palette_color(0));
        theme.window_controls = theme.desktop_controls;
        theme.window_controls.file_info_pane_style =
            Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.label.normal_style = Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.file_info_pane_style =
            Style::new(palette_color(15), palette_color(4));
        theme.dialog_controls.label.light_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.dialog_controls.label.hotkey_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.dialog_controls.input_line.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.input_line.focused_style =
            Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.input_line.selection_style =
            Style::new(palette_color(15), palette_color(6));
        theme.dialog_controls.history.side_style = Style::new(palette_color(8), palette_color(2));
        theme.dialog_controls.history.arrow_style = Style::new(palette_color(0), palette_color(2));
        theme.dialog_controls.drop_down.normal_style =
            Style::new(palette_color(15), palette_color(4));
        theme.dialog_controls.drop_down.focused_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.dialog_controls.drop_down.divider_style =
            Style::new(palette_color(15), palette_color(4));
        theme.dialog_controls.drop_down.arrow_style =
            Style::new(palette_color(4), palette_color(6));
        theme.dialog_controls.progress_bar.empty_style =
            Style::new(palette_color(15), palette_color(4));
        theme.dialog_controls.progress_bar.filled_style =
            Style::new(palette_color(15), palette_color(2));
        theme.dialog_controls.progress_bar.label_style =
            Style::new(palette_color(15), Color::Default).with_bold(true);
        theme.dialog_controls.gauge.normal_style = Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.gauge.other_style = Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.gauge.highlight_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.dialog_controls.gauge.empty_style = Style::new(palette_color(15), palette_color(4));
        theme.dialog_controls.gauge.filled_style = Style::new(palette_color(15), palette_color(2));
        theme.dialog_controls.editor.normal_style = Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.editor.focused_style =
            Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.editor.selection_style =
            Style::new(palette_color(0), palette_color(6));
        theme.dialog_controls.list_viewer.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.list_viewer.focused_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.dialog_controls.list_viewer.selected_style =
            Style::new(palette_color(15), palette_color(6));
        theme.dialog_controls.list_viewer.divider_style =
            Style::new(palette_color(8), palette_color(0));
        theme.dialog_controls.emoji_grid.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.emoji_grid.focused_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.dialog_controls.outline.expanded_style =
            Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.outline.focused_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.dialog_controls.outline.selected_style =
            Style::new(palette_color(15), palette_color(6));
        theme.dialog_controls.outline.normal_style =
            Style::new(palette_color(15), palette_color(6));
        theme.dialog_controls.cluster.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.dialog_controls.cluster.normal_hotkey_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.dialog_controls.cluster.selected_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.dialog_controls.cluster.selected_hotkey_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.dialog_controls.cluster.disabled_style =
            Style::new(palette_color(8), palette_color(0));
        theme.dialog_controls.input_line.cursor_style =
            Style::new(palette_color(0), palette_color(15));
        theme.dialog_controls.button.normal_style = Style::new(palette_color(15), palette_color(4));
        theme.dialog_controls.button.default_style =
            Style::new(palette_color(15), palette_color(4)).with_bold(true);
        theme.dialog_controls.button.focused_style = Style::new(palette_color(0), palette_color(6));
        theme.dialog_controls.button.pressed_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.dialog_controls.button.shadow_style = Style::new(palette_color(8), palette_color(0));
        theme.dialog_controls.button.hotkey_style = dos_style(0x71);
        theme.dialog_controls.button.shadows_enabled = true;
        theme.window.active_frame_style = Style::new(palette_color(15), palette_color(6));
        theme.window.active_icon_style = Style::new(palette_color(15), palette_color(6));
        theme.window.timed_icon_style = theme.window.active_icon_style;
        theme.window.active_title_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.window.active_content_style = Style::new(palette_color(15), palette_color(0));
        theme.window.inactive_frame_style = Style::new(palette_color(8), palette_color(0));
        theme.window.inactive_icon_style = Style::new(palette_color(8), palette_color(0));
        theme.window.inactive_title_style = Style::new(palette_color(8), palette_color(0));
        theme.window.inactive_content_style = Style::new(palette_color(15), palette_color(0));
        theme.dialog.active_frame_style = Style::new(palette_color(15), palette_color(4));
        theme.dialog.active_icon_style = Style::new(palette_color(2), palette_color(4));
        theme.dialog.timed_icon_style = Style::new(palette_color(1), palette_color(4));
        theme.dialog.active_title_style =
            Style::new(palette_color(15), palette_color(4)).with_bold(true);
        theme.dialog.active_content_style = Style::new(palette_color(15), palette_color(0));
        theme.dialog.inactive_frame_style = Style::new(palette_color(8), palette_color(0));
        theme.dialog.inactive_icon_style = Style::new(palette_color(8), palette_color(0));
        theme.dialog.inactive_title_style = Style::new(palette_color(8), palette_color(0));
        theme.dialog.inactive_content_style = Style::new(palette_color(15), palette_color(0));
        theme.menu_bar.normal_style = Style::new(palette_color(15), palette_color(0));
        theme.menu_bar.normal_hotkey_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.menu_bar.selected_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.menu_bar.selected_hotkey_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.menu_bar.disabled_style = Style::new(palette_color(8), palette_color(0));
        theme.menu_bar.selected_disabled_style =
            Style::new(palette_color(8), palette_color(6)).with_bold(true);
        theme.menu_popup.normal_style = Style::new(palette_color(15), palette_color(0));
        theme.menu_popup.normal_hotkey_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.menu_popup.selected_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.menu_popup.selected_hotkey_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.menu_popup.disabled_style = Style::new(palette_color(8), palette_color(0));
        theme.menu_popup.selected_disabled_style =
            Style::new(palette_color(8), palette_color(6)).with_bold(true);
        theme.menu_popup.frame_style = Style::new(palette_color(15), palette_color(0));
        theme.menu_popup.shadow_style = dos_style(0x08);
        theme.menu_popup.shadows_enabled = true;
        theme.status_line.normal_style = Style::new(palette_color(15), palette_color(0));
        theme.status_line.normal_hotkey_style =
            Style::new(palette_color(15), palette_color(0)).with_bold(true);
        theme.status_line.selected_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.status_line.selected_hotkey_style =
            Style::new(palette_color(15), palette_color(6)).with_bold(true);
        theme.status_line.disabled_style = Style::new(palette_color(8), palette_color(0));
        theme.status_line.selected_disabled_style =
            Style::new(palette_color(8), palette_color(6)).with_bold(true);
        theme.status_line.separator_style = Style::new(palette_color(8), palette_color(0));
        theme
    }

    #[must_use]
    pub fn control_themes(&self, context: ControlThemeContext) -> ControlThemeSet {
        match context {
            ControlThemeContext::Desktop => self.desktop_controls,
            ControlThemeContext::Window(PaletteFamily::Primary) => self.window_controls,
            ControlThemeContext::Window(PaletteFamily::Secondary) => {
                Theme::fv_secondary_window_controls()
            }
            ControlThemeContext::Window(PaletteFamily::Tertiary) => {
                Theme::fv_tertiary_window_controls()
            }
            ControlThemeContext::Dialog(PaletteFamily::Primary) => self.dialog_controls,
            ControlThemeContext::Dialog(PaletteFamily::Secondary) => {
                self.dialog_control_themes(PaletteFamily::Secondary)
            }
            ControlThemeContext::Dialog(PaletteFamily::Tertiary) => {
                self.dialog_control_themes(PaletteFamily::Tertiary)
            }
        }
    }

    #[must_use]
    pub fn scrollbar_theme(&self, context: ControlThemeContext) -> ScrollBarTheme {
        match (self.mode, context) {
            (ThemeMode::Color, ControlThemeContext::Window(PaletteFamily::Primary)) => {
                ScrollBarTheme {
                    track_style: dos_style(0x31),
                    arrow_style: dos_style(0x31),
                    thumb_style: dos_style(0x31),
                    disabled_track_style: dos_style(0x31),
                    ..self.scrollbar
                }
            }
            (ThemeMode::Color, ControlThemeContext::Window(PaletteFamily::Secondary)) => {
                ScrollBarTheme {
                    track_style: dos_style(0x13),
                    arrow_style: dos_style(0x13),
                    thumb_style: dos_style(0x13),
                    disabled_track_style: dos_style(0x13),
                    ..self.scrollbar
                }
            }
            (ThemeMode::Color, ControlThemeContext::Window(PaletteFamily::Tertiary)) => {
                ScrollBarTheme {
                    track_style: dos_style(0x13),
                    arrow_style: dos_style(0x13),
                    thumb_style: dos_style(0x13),
                    disabled_track_style: dos_style(0x13),
                    ..self.scrollbar
                }
            }
            (ThemeMode::Color, ControlThemeContext::Dialog(PaletteFamily::Primary)) => {
                ScrollBarTheme {
                    track_style: dos_style(0x13),
                    arrow_style: dos_style(0x13),
                    thumb_style: dos_style(0x13),
                    disabled_track_style: dos_style(0x13),
                    ..self.scrollbar
                }
            }
            (ThemeMode::Color, ControlThemeContext::Dialog(PaletteFamily::Secondary)) => {
                ScrollBarTheme {
                    track_style: dos_style(0x43),
                    arrow_style: dos_style(0x43),
                    thumb_style: dos_style(0x43),
                    disabled_track_style: dos_style(0x43),
                    ..self.scrollbar
                }
            }
            (ThemeMode::Color, ControlThemeContext::Dialog(PaletteFamily::Tertiary)) => {
                ScrollBarTheme {
                    track_style: dos_style(0x13),
                    arrow_style: dos_style(0x13),
                    thumb_style: dos_style(0x13),
                    disabled_track_style: dos_style(0x13),
                    ..self.scrollbar
                }
            }
            (ThemeMode::BlackWhite, ControlThemeContext::Window(_)) => ScrollBarTheme {
                track_style: dos_style(0x70),
                arrow_style: dos_style(0x70),
                thumb_style: dos_style(0x70),
                disabled_track_style: dos_style(0x70),
                ..self.scrollbar
            },
            (ThemeMode::BlackWhite, ControlThemeContext::Dialog(_)) => ScrollBarTheme {
                track_style: dos_style(0x70),
                arrow_style: dos_style(0x07),
                thumb_style: dos_style(0x07),
                disabled_track_style: dos_style(0x70),
                ..self.scrollbar
            },
            (ThemeMode::Monochrome, ControlThemeContext::Window(_)) => ScrollBarTheme {
                track_style: dos_style(0x70),
                arrow_style: dos_style(0x70),
                thumb_style: dos_style(0x70),
                disabled_track_style: dos_style(0x70),
                ..self.scrollbar
            },
            (ThemeMode::Monochrome, ControlThemeContext::Dialog(_)) => ScrollBarTheme {
                track_style: dos_style(0x07),
                arrow_style: dos_style(0x07),
                thumb_style: dos_style(0x07),
                disabled_track_style: dos_style(0x07),
                ..self.scrollbar
            },
            _ => self.scrollbar,
        }
    }

    #[must_use]
    pub fn window_frame_theme(&self, family: PaletteFamily) -> FrameTheme {
        match family {
            PaletteFamily::Primary => self.window,
            PaletteFamily::Secondary => Theme::fv_secondary_window_frame(),
            PaletteFamily::Tertiary => Theme::fv_tertiary_window_frame(),
        }
    }

    #[must_use]
    pub fn window_control_themes(&self, family: PaletteFamily) -> ControlThemeSet {
        match family {
            PaletteFamily::Primary => self.window_controls,
            PaletteFamily::Secondary => Theme::fv_secondary_window_controls(),
            PaletteFamily::Tertiary => Theme::fv_tertiary_window_controls(),
        }
    }

    #[must_use]
    pub fn dialog_frame_theme(&self, family: PaletteFamily) -> FrameTheme {
        match (self.mode, family) {
            (_, PaletteFamily::Primary) => self.dialog,
            (ThemeMode::Color, PaletteFamily::Secondary) => Theme::fv_secondary_dialog_frame(),
            (ThemeMode::Color, PaletteFamily::Tertiary) => Theme::fv_tertiary_dialog_frame(),
            _ => self.dialog,
        }
    }

    #[must_use]
    pub fn dialog_control_themes(&self, family: PaletteFamily) -> ControlThemeSet {
        match (self.mode, family) {
            (_, PaletteFamily::Primary) => self.dialog_controls,
            (ThemeMode::Color, PaletteFamily::Secondary) => Theme::fv_secondary_dialog_controls(),
            (ThemeMode::Color, PaletteFamily::Tertiary) => Theme::fv_tertiary_dialog_controls(),
            _ => self.dialog_controls,
        }
    }

    #[must_use]
    pub fn fv_secondary_window_frame() -> FrameTheme {
        FrameTheme {
            active_frame_style: dos_style(0x3F),
            inactive_frame_style: dos_style(0x37),
            dragging_frame_style: dos_style(0x3A),
            active_icon_style: dos_style(0x3A),
            inactive_icon_style: dos_style(0x37),
            dragging_icon_style: dos_style(0x3A),
            timed_icon_style: dos_style(0x3A),
            active_title_style: dos_style(0x3F),
            inactive_title_style: dos_style(0x37),
            dragging_title_style: dos_style(0x3A),
            active_content_style: dos_style(0x37),
            inactive_content_style: dos_style(0x37),
            dragging_content_style: dos_style(0x37),
            shadow_style: dos_style(0x08),
            active_glyphs: FrameGlyphs::WINDOW_ACTIVE,
            inactive_glyphs: FrameGlyphs::WINDOW_INACTIVE,
            dragging_glyphs: FrameGlyphs::WINDOW_INACTIVE,
            shadows_enabled: true,
        }
    }

    #[must_use]
    pub fn fv_secondary_window_controls() -> ControlThemeSet {
        let mut controls = Self::color().window_controls;
        controls.static_text_style = dos_style(0x3E);
        controls.file_info_pane_style = dos_style(0x3E);
        controls.label.normal_style = dos_style(0x37);
        controls.label.light_style = dos_style(0x3F);
        controls.label.hotkey_style = dos_style(0x3F);
        controls.input_line.normal_style = dos_style(0x37);
        controls.input_line.focused_style = dos_style(0x37);
        controls.input_line.selection_style = dos_style(0x21);
        controls.input_line.cursor_style = dos_style(0x37).with_reverse(true);
        controls.history.arrow_style = dos_style(0x13);
        controls.history.side_style = dos_style(0x13);
        controls.drop_down.normal_style = dos_style(0x37);
        controls.drop_down.focused_style = dos_style(0x3F);
        controls.drop_down.divider_style = dos_style(0x37);
        controls.drop_down.arrow_style = dos_style(0x37);
        controls.gauge.normal_style = dos_style(0x3E);
        controls.gauge.other_style = dos_style(0x37);
        controls.gauge.highlight_style = dos_style(0x3F);
        controls.editor.normal_style = dos_style(0x3E);
        controls.editor.focused_style = dos_style(0x3E);
        controls.editor.selection_style = dos_style(0x21);
        controls.editor.indicator_style = dos_style(0x3F);
        controls.editor.indicator_drag_style = dos_style(0x3A);
        controls.list_viewer.normal_style = dos_style(0x37);
        controls.list_viewer.focused_style = dos_style(0x3F);
        controls.list_viewer.selected_style = dos_style(0x37);
        controls.list_viewer.divider_style = dos_style(0x37);
        controls.emoji_grid.normal_style = dos_style(0x37);
        controls.emoji_grid.focused_style = dos_style(0x0F);
        controls.outline.expanded_style = dos_style(0x37);
        controls.outline.focused_style = dos_style(0x3F);
        controls.outline.selected_style = dos_style(0x37);
        controls.outline.normal_style = dos_style(0x37);
        controls.cluster.normal_style = dos_style(0x37);
        controls.cluster.normal_hotkey_style = dos_style(0x3F);
        controls.cluster.selected_style = dos_style(0x3F);
        controls.cluster.selected_hotkey_style = dos_style(0x3F);
        controls.button.normal_style = dos_style(0x37);
        controls.button.default_style = dos_style(0x3F);
        controls.button.focused_style = dos_style(0x3F);
        controls.button.pressed_style = dos_style(0x3F).with_bold(true);
        controls.button.hotkey_style = dos_style(0x3F);
        controls
    }

    #[must_use]
    pub fn fv_tertiary_window_frame() -> FrameTheme {
        FrameTheme {
            active_frame_style: dos_style(0x7F),
            inactive_frame_style: dos_style(0x70),
            dragging_frame_style: dos_style(0x7A),
            active_icon_style: dos_style(0x7A),
            inactive_icon_style: dos_style(0x70),
            dragging_icon_style: dos_style(0x7A),
            timed_icon_style: dos_style(0x7A),
            active_title_style: dos_style(0x7F),
            inactive_title_style: dos_style(0x70),
            dragging_title_style: dos_style(0x7A),
            active_content_style: dos_style(0x70),
            inactive_content_style: dos_style(0x70),
            dragging_content_style: dos_style(0x70),
            shadow_style: dos_style(0x08),
            active_glyphs: FrameGlyphs::WINDOW_ACTIVE,
            inactive_glyphs: FrameGlyphs::WINDOW_INACTIVE,
            dragging_glyphs: FrameGlyphs::WINDOW_INACTIVE,
            shadows_enabled: true,
        }
    }

    #[must_use]
    pub fn fv_tertiary_window_controls() -> ControlThemeSet {
        let mut controls = Self::color().window_controls;
        controls.static_text_style = dos_style(0x70);
        controls.file_info_pane_style = dos_style(0x70);
        controls.label.normal_style = dos_style(0x70);
        controls.label.light_style = dos_style(0x7F);
        controls.label.hotkey_style = dos_style(0x7F);
        controls.input_line.normal_style = dos_style(0x70);
        controls.input_line.focused_style = dos_style(0x70);
        controls.input_line.selection_style = dos_style(0x7F);
        controls.input_line.cursor_style = dos_style(0x70).with_reverse(true);
        controls.history.arrow_style = dos_style(0x13);
        controls.history.side_style = dos_style(0x13);
        controls.drop_down.normal_style = dos_style(0x70);
        controls.drop_down.focused_style = dos_style(0x7F);
        controls.drop_down.divider_style = dos_style(0x70);
        controls.drop_down.arrow_style = dos_style(0x70);
        controls.gauge.normal_style = dos_style(0x70);
        controls.gauge.other_style = dos_style(0x70);
        controls.gauge.highlight_style = dos_style(0x7F);
        controls.editor.normal_style = dos_style(0x70);
        controls.editor.focused_style = dos_style(0x70);
        controls.editor.selection_style = dos_style(0x7F);
        controls.editor.indicator_style = dos_style(0x7F);
        controls.editor.indicator_drag_style = dos_style(0x7A);
        controls.list_viewer.normal_style = dos_style(0x70);
        controls.list_viewer.focused_style = dos_style(0x7F);
        controls.list_viewer.selected_style = dos_style(0x70);
        controls.list_viewer.divider_style = dos_style(0x70);
        controls.emoji_grid.normal_style = dos_style(0x70);
        controls.emoji_grid.focused_style = dos_style(0x0F);
        controls.outline.expanded_style = dos_style(0x70);
        controls.outline.focused_style = dos_style(0x7F);
        controls.outline.selected_style = dos_style(0x70);
        controls.outline.normal_style = dos_style(0x70);
        controls.cluster.normal_style = dos_style(0x70);
        controls.cluster.normal_hotkey_style = dos_style(0x7F);
        controls.cluster.selected_style = dos_style(0x7F);
        controls.cluster.selected_hotkey_style = dos_style(0x7F);
        controls.button.normal_style = dos_style(0x70);
        controls.button.default_style = dos_style(0x7F);
        controls.button.focused_style = dos_style(0x7F);
        controls.button.pressed_style = dos_style(0x7F).with_bold(true);
        controls.button.hotkey_style = dos_style(0x7F);
        controls
    }

    #[must_use]
    pub fn fv_secondary_dialog_frame() -> FrameTheme {
        FrameTheme {
            active_frame_style: dos_style(0x4F),
            inactive_frame_style: dos_style(0x40),
            dragging_frame_style: dos_style(0x4A),
            active_icon_style: dos_style(0x4E),
            inactive_icon_style: dos_style(0x40),
            dragging_icon_style: dos_style(0x4A),
            timed_icon_style: dos_style(0x4E),
            active_title_style: dos_style(0x4F),
            inactive_title_style: dos_style(0x40),
            dragging_title_style: dos_style(0x4A),
            active_content_style: dos_style(0x40),
            inactive_content_style: dos_style(0x40),
            dragging_content_style: dos_style(0x40),
            shadow_style: dos_style(0x08),
            active_glyphs: FrameGlyphs::WINDOW_ACTIVE,
            inactive_glyphs: FrameGlyphs::WINDOW_INACTIVE,
            dragging_glyphs: FrameGlyphs::WINDOW_INACTIVE,
            shadows_enabled: true,
        }
    }

    #[must_use]
    pub fn fv_secondary_dialog_controls() -> ControlThemeSet {
        let mut controls = Self::color().dialog_controls;
        controls.static_text_style = dos_style(0x40);
        controls.file_info_pane_style = dos_style(0x43);
        controls.label.normal_style = dos_style(0x40);
        controls.label.light_style = dos_style(0x4F);
        controls.label.hotkey_style = dos_style(0x4E);
        controls.input_line.selection_style = dos_style(0x4F);
        controls.history.side_style = dos_style(0x43);
        controls.history.arrow_style = dos_style(0x40);
        controls.drop_down.arrow_style = dos_style(0x43);
        controls.gauge.normal_style = dos_style(0x40);
        controls.gauge.other_style = dos_style(0x40);
        controls.gauge.highlight_style = dos_style(0x4F);
        controls.list_viewer.normal_style = dos_style(0x40);
        controls.list_viewer.focused_style = dos_style(0x4F);
        controls.list_viewer.selected_style = dos_style(0x4E);
        controls.list_viewer.divider_style = dos_style(0x43);
        controls.emoji_grid.normal_style = dos_style(0x40);
        controls.emoji_grid.focused_style = dos_style(0x0F);
        controls.outline.expanded_style = dos_style(0x40);
        controls.outline.focused_style = dos_style(0x4F);
        controls.outline.selected_style = dos_style(0x4E);
        controls.outline.normal_style = dos_style(0x40);
        controls.cluster.normal_style = dos_style(0x40);
        controls.cluster.normal_hotkey_style = dos_style(0x4E);
        controls.cluster.selected_style = dos_style(0x4F);
        controls.cluster.selected_hotkey_style = dos_style(0x4E);
        controls.button.normal_style = Style::new(palette_color(0), palette_color(7));
        controls.button.default_style =
            Style::new(palette_color(0), palette_color(7)).with_bold(true);
        controls.button.focused_style =
            Style::new(palette_color(15), palette_color(7)).with_bold(true);
        controls.button.disabled_style = Style::new(palette_color(0), palette_color(8));
        controls.button.pressed_style =
            Style::new(palette_color(0), palette_color(7)).with_bold(true);
        controls.button.shadow_style = Style::new(palette_color(0), palette_color(1));
        controls.button.hotkey_style = dos_style(0x4E);
        controls
    }

    #[must_use]
    pub fn fv_tertiary_dialog_frame() -> FrameTheme {
        FrameTheme {
            active_frame_style: dos_style(0x1F),
            inactive_frame_style: dos_style(0x10),
            dragging_frame_style: dos_style(0x1A),
            active_icon_style: dos_style(0x12),
            inactive_icon_style: dos_style(0x10),
            dragging_icon_style: dos_style(0x1A),
            timed_icon_style: dos_style(0x14),
            active_title_style: dos_style(0x1F),
            inactive_title_style: dos_style(0x10),
            dragging_title_style: dos_style(0x1A),
            active_content_style: dos_style(0x10),
            inactive_content_style: dos_style(0x10),
            dragging_content_style: dos_style(0x10),
            shadow_style: dos_style(0x08),
            active_glyphs: FrameGlyphs::WINDOW_ACTIVE,
            inactive_glyphs: FrameGlyphs::WINDOW_INACTIVE,
            dragging_glyphs: FrameGlyphs::WINDOW_INACTIVE,
            shadows_enabled: true,
        }
    }

    #[must_use]
    pub fn fv_tertiary_dialog_controls() -> ControlThemeSet {
        let mut controls = Self::color().dialog_controls;
        controls.static_text_style = dos_style(0x10);
        controls.file_info_pane_style = dos_style(0x13);
        controls.label.normal_style = dos_style(0x10);
        controls.label.light_style = dos_style(0x1F);
        controls.label.hotkey_style = dos_style(0x1E);
        controls.input_line.normal_style = dos_style(0x70);
        controls.input_line.focused_style = dos_style(0x70);
        controls.input_line.selection_style = dos_style(0x2F);
        controls.input_line.cursor_style = dos_style(0x70).with_reverse(true);
        controls.history.side_style = dos_style(0x12);
        controls.history.arrow_style = dos_style(0x20);
        controls.drop_down.normal_style = dos_style(0x70);
        controls.drop_down.focused_style = dos_style(0x70);
        controls.drop_down.divider_style = dos_style(0x70);
        controls.drop_down.arrow_style = dos_style(0x12);
        controls.gauge.normal_style = dos_style(0x10);
        controls.gauge.other_style = dos_style(0x10);
        controls.gauge.highlight_style = dos_style(0x1F);
        controls.list_viewer.normal_style = dos_style(0x30);
        controls.list_viewer.focused_style = dos_style(0x2F);
        controls.list_viewer.selected_style = dos_style(0x3E);
        controls.list_viewer.divider_style = dos_style(0x31);
        controls.emoji_grid.normal_style = dos_style(0x30);
        controls.emoji_grid.focused_style = dos_style(0x0F);
        controls.outline.expanded_style = dos_style(0x30);
        controls.outline.focused_style = dos_style(0x2F);
        controls.outline.selected_style = dos_style(0x3E);
        controls.outline.normal_style = dos_style(0x30);
        controls.cluster.normal_style = dos_style(0x30);
        controls.cluster.normal_hotkey_style = dos_style(0x3E);
        controls.cluster.selected_style = dos_style(0x3F);
        controls.cluster.selected_hotkey_style = dos_style(0x3E);
        controls.button.disabled_style = Style::new(palette_color(0), palette_color(8));
        controls.button.normal_style = dos_style(0x20);
        controls.button.default_style = dos_style(0x2B);
        controls.button.focused_style = dos_style(0x2F);
        controls.button.pressed_style = dos_style(0x70).with_bold(true);
        controls.button.hotkey_style = dos_style(0x0E);
        controls
    }
}

/// Owner context used to choose contextual control palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlThemeContext {
    Desktop,
    Window(PaletteFamily),
    Dialog(PaletteFamily),
}

impl Default for Theme {
    fn default() -> Self {
        Self::color()
    }
}

#[cfg(test)]
mod tests {
    use super::{ControlThemeContext, PaletteFamily, Theme, dos_style, palette_color};

    #[test]
    fn color_dialog_input_line_and_cluster_match_fv_palette_chain() {
        let theme = Theme::color();

        assert_eq!(
            theme.dialog_controls.input_line.normal_style,
            dos_style(0x1F)
        );
        assert_eq!(
            theme.dialog_controls.input_line.focused_style,
            dos_style(0x1F)
        );
        assert_eq!(
            theme.dialog_controls.input_line.selection_style,
            dos_style(0x2F)
        );
        assert_eq!(theme.dialog_controls.history.arrow_style, dos_style(0x20));
        assert_eq!(theme.dialog_controls.history.side_style, dos_style(0x27));

        assert_eq!(theme.dialog_controls.cluster.normal_style, dos_style(0x30));
        assert_eq!(
            theme.dialog_controls.cluster.normal_hotkey_style,
            dos_style(0x3E)
        );
        assert_eq!(
            theme.dialog_controls.cluster.selected_style,
            dos_style(0x3F)
        );
        assert_eq!(
            theme.dialog_controls.cluster.selected_hotkey_style,
            dos_style(0x3E)
        );
        assert_eq!(
            theme.dialog_controls.cluster.disabled_style,
            dos_style(0x38)
        );

        assert_eq!(
            theme.dialog_controls.list_viewer.normal_style,
            dos_style(0x30)
        );
        assert_eq!(
            theme.dialog_controls.list_viewer.focused_style,
            dos_style(0x2F)
        );
        assert_eq!(
            theme.dialog_controls.list_viewer.selected_style,
            dos_style(0x3E)
        );
        assert_eq!(
            theme.dialog_controls.list_viewer.divider_style,
            dos_style(0x31)
        );
        assert_eq!(
            theme.dialog_controls.emoji_grid.normal_style,
            dos_style(0x30)
        );
        assert_eq!(
            theme.dialog_controls.emoji_grid.focused_style,
            dos_style(0x0F)
        );

        assert_eq!(theme.window_controls.editor.normal_style, dos_style(0x1E));
        assert_eq!(theme.window_controls.editor.focused_style, dos_style(0x1E));
        assert_eq!(
            theme.window_controls.editor.selection_style,
            dos_style(0x71)
        );
        assert_eq!(theme.dialog_controls.editor.normal_style, dos_style(0x30));
        assert_eq!(theme.dialog_controls.editor.focused_style, dos_style(0x30));
        assert_eq!(
            theme.dialog_controls.editor.selection_style,
            dos_style(0x2F)
        );
    }

    #[test]
    fn black_white_dialog_input_line_and_cluster_match_fv_palette_chain() {
        let theme = Theme::black_white();

        assert_eq!(
            theme.dialog_controls.input_line.normal_style,
            dos_style(0x0F)
        );
        assert_eq!(
            theme.dialog_controls.input_line.focused_style,
            dos_style(0x0F)
        );
        assert_eq!(
            theme.dialog_controls.input_line.selection_style,
            dos_style(0x70)
        );
        assert_eq!(theme.dialog_controls.history.arrow_style, dos_style(0x70));
        assert_eq!(theme.dialog_controls.history.side_style, dos_style(0x07));

        assert_eq!(theme.dialog_controls.cluster.normal_style, dos_style(0x07));
        assert_eq!(
            theme.dialog_controls.cluster.normal_hotkey_style,
            dos_style(0x0F)
        );
        assert_eq!(
            theme.dialog_controls.cluster.selected_style,
            dos_style(0x0F)
        );
        assert_eq!(
            theme.dialog_controls.cluster.selected_hotkey_style,
            dos_style(0x0F)
        );
        assert_eq!(
            theme.dialog_controls.cluster.disabled_style,
            dos_style(0x78)
        );

        assert_eq!(
            theme.dialog_controls.list_viewer.normal_style,
            dos_style(0x07)
        );
        assert_eq!(
            theme.dialog_controls.list_viewer.focused_style,
            dos_style(0x70)
        );
        assert_eq!(
            theme.dialog_controls.list_viewer.selected_style,
            dos_style(0x0F)
        );
        assert_eq!(
            theme.dialog_controls.list_viewer.divider_style,
            dos_style(0x07)
        );
        assert_eq!(
            theme.dialog_controls.emoji_grid.normal_style,
            dos_style(0x07)
        );
        assert_eq!(
            theme.dialog_controls.emoji_grid.focused_style,
            dos_style(0x0F)
        );

        assert_eq!(theme.window_controls.editor.normal_style, dos_style(0x07));
        assert_eq!(theme.window_controls.editor.focused_style, dos_style(0x07));
        assert_eq!(
            theme.window_controls.editor.selection_style,
            dos_style(0x70)
        );
        assert_eq!(theme.dialog_controls.editor.normal_style, dos_style(0x07));
        assert_eq!(theme.dialog_controls.editor.focused_style, dos_style(0x07));
        assert_eq!(
            theme.dialog_controls.editor.selection_style,
            dos_style(0x70)
        );
    }

    #[test]
    fn monochrome_dialog_input_line_and_cluster_match_fv_palette_chain() {
        let theme = Theme::monochrome();

        assert_eq!(
            theme.dialog_controls.input_line.normal_style,
            dos_style(0x07)
        );
        assert_eq!(
            theme.dialog_controls.input_line.focused_style,
            dos_style(0x07)
        );
        assert_eq!(
            theme.dialog_controls.input_line.selection_style,
            dos_style(0x70)
        );
        assert_eq!(theme.dialog_controls.history.arrow_style, dos_style(0x70));
        assert_eq!(theme.dialog_controls.history.side_style, dos_style(0x07));

        assert_eq!(theme.dialog_controls.cluster.normal_style, dos_style(0x07));
        assert_eq!(
            theme.dialog_controls.cluster.normal_hotkey_style,
            dos_style(0x0F).with_bold(true)
        );
        assert_eq!(
            theme.dialog_controls.cluster.selected_style,
            dos_style(0x0F)
        );
        assert_eq!(
            theme.dialog_controls.cluster.selected_hotkey_style,
            dos_style(0x0F).with_bold(true)
        );
        assert_eq!(
            theme.dialog_controls.cluster.disabled_style,
            dos_style(0x70)
        );

        assert_eq!(
            theme.dialog_controls.list_viewer.normal_style,
            dos_style(0x07)
        );
        assert_eq!(
            theme.dialog_controls.list_viewer.focused_style,
            dos_style(0x70)
        );
        assert_eq!(
            theme.dialog_controls.list_viewer.selected_style,
            dos_style(0x0F)
        );
        assert_eq!(
            theme.dialog_controls.list_viewer.divider_style,
            dos_style(0x07)
        );
        assert_eq!(
            theme.dialog_controls.emoji_grid.normal_style,
            dos_style(0x07)
        );
        assert_eq!(
            theme.dialog_controls.emoji_grid.focused_style,
            dos_style(0x0F)
        );

        assert_eq!(theme.window_controls.editor.normal_style, dos_style(0x07));
        assert_eq!(theme.window_controls.editor.focused_style, dos_style(0x07));
        assert_eq!(
            theme.window_controls.editor.selection_style,
            dos_style(0x70)
        );
        assert_eq!(theme.dialog_controls.editor.normal_style, dos_style(0x07));
        assert_eq!(theme.dialog_controls.editor.focused_style, dos_style(0x07));
        assert_eq!(
            theme.dialog_controls.editor.selection_style,
            dos_style(0x70)
        );
    }

    #[test]
    fn color_scrollbars_follow_owner_palette_family() {
        let theme = Theme::color();

        let window_scrollbar =
            theme.scrollbar_theme(ControlThemeContext::Window(PaletteFamily::Primary));
        assert_eq!(window_scrollbar.track_style, dos_style(0x31));
        assert_eq!(window_scrollbar.arrow_style, dos_style(0x31));
        assert_eq!(window_scrollbar.thumb_style, dos_style(0x31));

        let dialog_scrollbar =
            theme.scrollbar_theme(ControlThemeContext::Dialog(PaletteFamily::Primary));
        assert_eq!(dialog_scrollbar.track_style, dos_style(0x13));
        assert_eq!(dialog_scrollbar.arrow_style, dos_style(0x13));
        assert_eq!(dialog_scrollbar.thumb_style, dos_style(0x13));
    }

    #[test]
    fn monochrome_and_bw_scrollbars_follow_owner_palette_family() {
        let black_white = Theme::black_white();
        let bw_window_scrollbar =
            black_white.scrollbar_theme(ControlThemeContext::Window(PaletteFamily::Primary));
        assert_eq!(bw_window_scrollbar.track_style, dos_style(0x70));
        assert_eq!(bw_window_scrollbar.arrow_style, dos_style(0x70));
        let bw_dialog_scrollbar =
            black_white.scrollbar_theme(ControlThemeContext::Dialog(PaletteFamily::Primary));
        assert_eq!(bw_dialog_scrollbar.track_style, dos_style(0x70));
        assert_eq!(bw_dialog_scrollbar.arrow_style, dos_style(0x07));

        let mono = Theme::monochrome();
        let mono_window_scrollbar =
            mono.scrollbar_theme(ControlThemeContext::Window(PaletteFamily::Primary));
        assert_eq!(mono_window_scrollbar.track_style, dos_style(0x70));
        assert_eq!(mono_window_scrollbar.arrow_style, dos_style(0x70));
        let mono_dialog_scrollbar =
            mono.scrollbar_theme(ControlThemeContext::Dialog(PaletteFamily::Primary));
        assert_eq!(mono_dialog_scrollbar.track_style, dos_style(0x07));
        assert_eq!(mono_dialog_scrollbar.arrow_style, dos_style(0x07));
    }

    #[test]
    fn primary_dialog_buttons_use_dark_gray_disabled_face() {
        let controls = Theme::color().dialog_control_themes(PaletteFamily::Primary);

        assert_eq!(controls.button.disabled_style.foreground, palette_color(0));
        assert_eq!(controls.button.disabled_style.background, palette_color(8));
    }

    #[test]
    fn secondary_dialog_buttons_use_gray_faces_and_red_shadow() {
        let controls = Theme::fv_secondary_dialog_controls();

        assert_eq!(controls.button.normal_style.background, palette_color(7));
        assert_eq!(controls.button.focused_style.foreground, palette_color(15));
        assert_eq!(controls.button.disabled_style.background, palette_color(8));
        assert_eq!(controls.button.shadow_style.background, palette_color(1));
    }
}
