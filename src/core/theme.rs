//! Theme roles and visual modes shared across the widget layer.
//!
//! Free Vision's palette handling is more than a bag of colors: some modes
//! also change shadows, glyph choices, and button chrome. This module keeps
//! those concerns together so widgets can ask for intent-level roles instead
//! of baking visual policy into each control.

use super::{Color, ColorTable16, Style, SyntaxAccent, SyntaxColorHint, SyntaxRole};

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

const DARK_DESKTOP: Color = Color::Rgb(0x1E, 0x1E, 0x1E);
const DARK_PANEL: Color = Color::Rgb(0x29, 0x29, 0x2A);
const DARK_WINDOW: Color = Color::Rgb(0x22, 0x22, 0x24);
const DARK_DIALOG: Color = Color::Rgb(0x2D, 0x2D, 0x30);
const DARK_ALERT_DIALOG: Color = Color::Rgb(0x3A, 0x25, 0x28);
const DARK_SECONDARY_WINDOW: Color = Color::Rgb(0x10, 0x3A, 0x5A);
const DARK_FIELD: Color = Color::Rgb(0x1B, 0x1B, 0x1B);
const DARK_BORDER: Color = Color::Rgb(0x3C, 0x3C, 0x3C);
const DARK_FOREGROUND: Color = Color::Rgb(0xD4, 0xD4, 0xD4);
const DARK_BRIGHT_FOREGROUND: Color = Color::Rgb(0xFF, 0xFF, 0xFF);
const DARK_MUTED: Color = Color::Rgb(0x85, 0x85, 0x85);
pub(crate) const DARK_DISABLED: Color = Color::Rgb(0x6A, 0x6A, 0x6A);
const DARK_ACCENT: Color = Color::Rgb(0x00, 0x7A, 0xCC);
const DARK_ACCENT_ACTIVE: Color = Color::Rgb(0x0E, 0x63, 0x9C);
const DARK_SELECTION: Color = Color::Rgb(0x26, 0x4F, 0x78);
const DARK_HOTKEY: Color = Color::Rgb(0xD7, 0xBA, 0x7D);
const DARK_GREEN: Color = Color::Rgb(0x89, 0xD1, 0x85);
const DARK_CYAN: Color = Color::Rgb(0x4E, 0xC9, 0xB0);
const DARK_RED: Color = Color::Rgb(0xF4, 0x87, 0x71);
const DARK_SHADOW: Color = Color::Rgb(0x00, 0x00, 0x00);

// Sixteen physical colors selected for the dark theme's most important
// surfaces and syntax roles. Programmable consoles use these actual RGB
// values instead of mapping the theme onto the much brighter VGA defaults.
pub(crate) const DARK_COLOR_TABLE_16: ColorTable16 = ColorTable16::new([
    [0x1B, 0x1B, 0x1B], // field / desktop
    [0x3A, 0x25, 0x28], // alarm dialog / dark red
    [0x89, 0xD1, 0x85], // green
    [0xD7, 0xC5, 0x90], // hotkey / function gold
    [0x26, 0x4F, 0x78], // selection
    [0xC5, 0x86, 0xC0], // keyword
    [0x4E, 0xC9, 0xB0], // cyan / type
    [0xD4, 0xD4, 0xD4], // normal foreground
    [0x3C, 0x3C, 0x3C], // button / border gray
    [0xCE, 0x91, 0x78], // string / warm bright red
    [0xB5, 0xCE, 0xA8], // number
    [0x85, 0x85, 0x85], // muted / comment
    [0x00, 0x7A, 0xCC], // active accent
    [0x2D, 0x2D, 0x30], // dialog / border
    [0x10, 0x3A, 0x5A], // secondary window / blue
    [0xFF, 0xFF, 0xFF], // bright foreground
]);

const fn dark_style(foreground: Color, background: Color) -> Style {
    Style::new(foreground, background)
}

const fn syntax_style(foreground: Color) -> SyntaxStyle {
    SyntaxStyle {
        foreground,
        emphasis: TextEmphasis {
            bold: false,
            underline: false,
            reverse: false,
        },
    }
}

const fn syntax_bold_style(foreground: Color) -> SyntaxStyle {
    SyntaxStyle {
        foreground,
        emphasis: TextEmphasis {
            bold: true,
            underline: false,
            reverse: false,
        },
    }
}

fn dark_control_theme(background: Color, field_background: Color) -> ControlThemeSet {
    let normal = dark_style(DARK_FOREGROUND, background);
    let hotkey = dark_style(DARK_HOTKEY, background).with_bold(true);
    let selected = dark_style(DARK_BRIGHT_FOREGROUND, DARK_SELECTION);
    let selected_hotkey = dark_style(DARK_HOTKEY, DARK_SELECTION).with_bold(true);
    let field = dark_style(DARK_FOREGROUND, field_background);

    ControlThemeSet {
        static_text_style: normal,
        file_info_pane_style: dark_style(DARK_FOREGROUND, background),
        label: LabelTheme {
            normal_style: normal,
            light_style: dark_style(DARK_BRIGHT_FOREGROUND, background).with_bold(true),
            hotkey_style: hotkey,
            marker_char: '»',
        },
        input_line: InputLineTheme {
            normal_style: field,
            focused_style: field,
            invalid_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_RED).with_bold(true),
            selection_style: selected,
            cursor_style: field.with_reverse(true),
        },
        history: HistoryTheme {
            arrow_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE),
            side_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE),
        },
        drop_down: DropDownTheme {
            normal_style: field,
            focused_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_SELECTION).with_bold(true),
            divider_style: dark_style(DARK_MUTED, field_background),
            arrow_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE),
        },
        progress_bar: ProgressBarTheme {
            empty_style: dark_style(DARK_FOREGROUND, field_background),
            filled_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE),
            label_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE).with_bold(true),
        },
        gauge: GaugeTheme {
            normal_style: normal,
            other_style: dark_style(DARK_MUTED, background),
            highlight_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_SELECTION).with_bold(true),
            empty_style: dark_style(DARK_FOREGROUND, field_background),
            filled_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE),
        },
        editor: EditorTheme {
            normal_style: field,
            focused_style: field,
            selection_style: selected,
            indicator_style: dark_style(DARK_FOREGROUND, DARK_ACCENT_ACTIVE),
            indicator_drag_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_SELECTION),
            syntax: SyntaxTheme::dark(),
        },
        list_viewer: ListViewerTheme {
            normal_style: field,
            focused_style: selected,
            selected_style: dark_style(DARK_CYAN, field_background),
            divider_style: dark_style(DARK_MUTED, field_background),
        },
        emoji_grid: EmojiGridTheme {
            normal_style: field,
            focused_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_SELECTION).with_bold(true),
        },
        outline: OutlineTheme {
            expanded_style: dark_style(DARK_CYAN, field_background),
            focused_style: selected,
            selected_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_SELECTION),
            normal_style: field,
        },
        cluster: ClusterTheme {
            normal_style: dark_style(DARK_FOREGROUND, field_background),
            normal_hotkey_style: dark_style(DARK_HOTKEY, field_background).with_bold(true),
            selected_style: selected,
            selected_hotkey_style: selected_hotkey,
            disabled_style: dark_style(DARK_DISABLED, field_background),
        },
        button: ButtonTheme {
            normal_style: dark_style(DARK_FOREGROUND, DARK_BORDER),
            default_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE).with_bold(true),
            focused_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT),
            disabled_style: dark_style(DARK_DISABLED, DARK_BORDER),
            pressed_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_SELECTION).with_bold(true),
            shadow_style: dark_style(DARK_SHADOW, background),
            hotkey_style: dark_style(DARK_HOTKEY, DARK_BORDER).with_bold(true),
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
    }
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
        close: '▪',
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
    pub focused_left: char,
    pub focused_right: char,
}

impl ButtonChrome {
    pub const BRACKETS: Self = Self {
        normal_left: ' ',
        normal_right: ' ',
        default_left: ' ',
        default_right: ' ',
        focused_left: ' ',
        focused_right: ' ',
    };

    pub const MONO: Self = Self {
        normal_left: '[',
        normal_right: ']',
        default_left: '→',
        default_right: '←',
        focused_left: '»',
        focused_right: '«',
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
    pub syntax: SyntaxTheme,
}

/// Foreground/emphasis style for one syntax role or accent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SyntaxStyle {
    pub foreground: Color,
    pub emphasis: TextEmphasis,
}

impl SyntaxStyle {
    #[must_use]
    pub const fn apply(self, base: Style) -> Style {
        self.emphasis.apply(Style {
            foreground: self.foreground,
            background: base.background,
            bold: base.bold,
            underline: base.underline,
            reverse: base.reverse,
        })
    }
}

/// Theme-provided syntax role and accent colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SyntaxTheme {
    pub text: SyntaxStyle,
    pub keyword: SyntaxStyle,
    pub type_name: SyntaxStyle,
    pub function: SyntaxStyle,
    pub variable: SyntaxStyle,
    pub string: SyntaxStyle,
    pub number: SyntaxStyle,
    pub comment: SyntaxStyle,
    pub operator: SyntaxStyle,
    pub punctuation: SyntaxStyle,
    pub delimiter: SyntaxStyle,
    pub red: SyntaxStyle,
    pub orange: SyntaxStyle,
    pub yellow: SyntaxStyle,
    pub green: SyntaxStyle,
    pub cyan: SyntaxStyle,
    pub blue: SyntaxStyle,
    pub purple: SyntaxStyle,
    pub gray: SyntaxStyle,
}

impl SyntaxTheme {
    #[must_use]
    pub const fn color() -> Self {
        Self {
            text: syntax_style(palette_color(0)),
            keyword: syntax_bold_style(palette_color(11)),
            type_name: syntax_style(palette_color(14)),
            function: syntax_style(palette_color(15)),
            variable: syntax_style(palette_color(15)),
            string: syntax_style(palette_color(10)),
            number: syntax_style(palette_color(13)),
            comment: syntax_style(palette_color(7)),
            operator: syntax_style(palette_color(15)),
            punctuation: syntax_style(palette_color(15)),
            delimiter: syntax_style(palette_color(15)),
            red: syntax_style(palette_color(12)),
            orange: syntax_style(palette_color(6)),
            yellow: syntax_style(palette_color(11)),
            green: syntax_style(palette_color(10)),
            cyan: syntax_style(palette_color(14)),
            blue: syntax_style(palette_color(9)),
            purple: syntax_style(palette_color(13)),
            gray: syntax_style(palette_color(7)),
        }
    }

    #[must_use]
    pub const fn black_white() -> Self {
        Self {
            text: syntax_style(palette_color(15)),
            keyword: syntax_style(palette_color(15)),
            type_name: syntax_style(palette_color(15)),
            function: syntax_style(palette_color(15)),
            variable: syntax_style(palette_color(15)),
            string: syntax_style(palette_color(15)),
            number: syntax_style(palette_color(15)),
            comment: syntax_style(palette_color(7)),
            operator: syntax_style(palette_color(15)),
            punctuation: syntax_style(palette_color(15)),
            delimiter: syntax_style(palette_color(15)),
            red: syntax_style(palette_color(7)),
            orange: syntax_style(palette_color(7)),
            yellow: syntax_style(palette_color(15)),
            green: syntax_style(palette_color(15)),
            cyan: syntax_style(palette_color(15)),
            blue: syntax_style(palette_color(7)),
            purple: syntax_style(palette_color(7)),
            gray: syntax_style(palette_color(7)),
        }
    }

    #[must_use]
    pub const fn monochrome() -> Self {
        Self {
            text: syntax_style(palette_color(15)),
            keyword: syntax_style(palette_color(15)),
            type_name: syntax_style(palette_color(15)),
            function: syntax_style(palette_color(15)),
            variable: syntax_style(palette_color(15)),
            string: syntax_style(palette_color(15)),
            number: syntax_style(palette_color(15)),
            comment: syntax_style(palette_color(8)),
            operator: syntax_style(palette_color(15)),
            punctuation: syntax_style(palette_color(15)),
            delimiter: syntax_style(palette_color(15)),
            red: syntax_style(palette_color(8)),
            orange: syntax_style(palette_color(8)),
            yellow: syntax_style(palette_color(15)),
            green: syntax_style(palette_color(15)),
            cyan: syntax_style(palette_color(15)),
            blue: syntax_style(palette_color(8)),
            purple: syntax_style(palette_color(8)),
            gray: syntax_style(palette_color(8)),
        }
    }

    #[must_use]
    pub const fn dark() -> Self {
        Self {
            text: syntax_style(DARK_FOREGROUND),
            keyword: syntax_bold_style(Color::Rgb(0xC5, 0x86, 0xC0)),
            type_name: syntax_style(Color::Rgb(0x4E, 0xC9, 0xB0)),
            function: syntax_style(Color::Rgb(0xDC, 0xDC, 0xAA)),
            variable: syntax_style(DARK_FOREGROUND),
            string: syntax_style(Color::Rgb(0xCE, 0x91, 0x78)),
            number: syntax_style(Color::Rgb(0xB5, 0xCE, 0xA8)),
            comment: syntax_style(DARK_MUTED),
            operator: syntax_style(DARK_FOREGROUND),
            punctuation: syntax_style(DARK_FOREGROUND),
            delimiter: syntax_style(DARK_MUTED),
            red: syntax_style(DARK_RED),
            orange: syntax_style(Color::Rgb(0xD1, 0x9A, 0x66)),
            yellow: syntax_style(DARK_HOTKEY),
            green: syntax_style(DARK_GREEN),
            cyan: syntax_style(DARK_CYAN),
            blue: syntax_style(Color::Rgb(0x56, 0x9C, 0xD6)),
            purple: syntax_style(Color::Rgb(0xC5, 0x86, 0xC0)),
            gray: syntax_style(DARK_MUTED),
        }
    }

    #[must_use]
    pub const fn role(self, role: SyntaxRole) -> SyntaxStyle {
        match role {
            SyntaxRole::Text => self.text,
            SyntaxRole::Keyword => self.keyword,
            SyntaxRole::TypeName => self.type_name,
            SyntaxRole::Function => self.function,
            SyntaxRole::Variable => self.variable,
            SyntaxRole::String => self.string,
            SyntaxRole::Number => self.number,
            SyntaxRole::Comment => self.comment,
            SyntaxRole::Operator => self.operator,
            SyntaxRole::Punctuation => self.punctuation,
            SyntaxRole::Delimiter => self.delimiter,
        }
    }

    #[must_use]
    pub const fn accent(self, accent: SyntaxAccent) -> SyntaxStyle {
        match accent {
            SyntaxAccent::Red => self.red,
            SyntaxAccent::Orange => self.orange,
            SyntaxAccent::Yellow => self.yellow,
            SyntaxAccent::Green => self.green,
            SyntaxAccent::Cyan => self.cyan,
            SyntaxAccent::Blue => self.blue,
            SyntaxAccent::Purple => self.purple,
            SyntaxAccent::Gray => self.gray,
        }
    }

    #[must_use]
    pub const fn hint(self, hint: SyntaxColorHint) -> Option<SyntaxStyle> {
        match hint {
            SyntaxColorHint::Inherit => None,
            SyntaxColorHint::Role(role) => Some(self.role(role)),
            SyntaxColorHint::Accent(accent) => Some(self.accent(accent)),
            SyntaxColorHint::Color(foreground) => Some(syntax_style(foreground)),
        }
    }

    #[must_use]
    pub const fn hint_for_mode(
        self,
        hint: SyntaxColorHint,
        theme_mode: ThemeMode,
    ) -> Option<SyntaxStyle> {
        match hint {
            SyntaxColorHint::Color(foreground) => {
                Some(syntax_style(degrade_syntax_color(foreground, theme_mode)))
            }
            _ => self.hint(hint),
        }
    }
}

const fn degrade_syntax_color(color: Color, theme_mode: ThemeMode) -> Color {
    match theme_mode {
        ThemeMode::Color | ThemeMode::Dark => color,
        ThemeMode::BlackWhite => {
            if color_brightness(color) >= 128 {
                palette_color(15)
            } else {
                palette_color(7)
            }
        }
        ThemeMode::Monochrome => {
            if color_brightness(color) >= 160 {
                palette_color(15)
            } else {
                palette_color(8)
            }
        }
    }
}

const fn color_brightness(color: Color) -> u16 {
    match color {
        Color::Default => 255,
        Color::Indexed(index) => indexed_color_brightness(index),
        Color::Rgb(red, green, blue) => {
            (red as u16 * 30 + green as u16 * 59 + blue as u16 * 11) / 100
        }
    }
}

const fn indexed_color_brightness(index: u8) -> u16 {
    match index & 0x0F {
        0x0 => 0,
        0x1 => 51,
        0x2 => 100,
        0x3 => 111,
        0x4 => 12,
        0x5 => 62,
        0x6 => 112,
        0x7 => 170,
        0x8 => 85,
        0x9 => 145,
        0xA => 206,
        0xB => 239,
        0xC => 97,
        0xD => 158,
        0xE => 208,
        _ => 255,
    }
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
    /// Optional physical palette for programmable 16-color output devices.
    pub color_table_16: Option<ColorTable16>,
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
            color_table_16: None,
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
                    syntax: SyntaxTheme::color(),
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
                    syntax: SyntaxTheme::color(),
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
                    syntax: SyntaxTheme::color(),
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
        theme.desktop_controls.input_line.invalid_style = dos_style(0x0F).with_bold(true);
        theme.desktop_controls.input_line.selection_style = dos_style(0x70);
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
        theme.desktop_controls.progress_bar.empty_style = dos_style(0x07);
        theme.desktop_controls.progress_bar.filled_style = dos_style(0x70);
        theme.desktop_controls.progress_bar.label_style = dos_style(0x0F);
        theme.desktop_controls.gauge.normal_style = dos_style(0x07);
        theme.desktop_controls.gauge.other_style = dos_style(0x07);
        theme.desktop_controls.gauge.highlight_style = dos_style(0x0F);
        theme.desktop_controls.gauge.empty_style = dos_style(0x07);
        theme.desktop_controls.gauge.filled_style = dos_style(0x70);
        theme.desktop_controls.editor.normal_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.editor.focused_style =
            Style::new(palette_color(15), palette_color(0));
        theme.desktop_controls.editor.selection_style =
            Style::new(palette_color(0), palette_color(7));
        theme.desktop_controls.editor.syntax = SyntaxTheme::black_white();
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
        theme.window_controls.editor.syntax = SyntaxTheme::black_white();
        theme.dialog_controls.label.normal_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog_controls.static_text_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog_controls.file_info_pane_style = dos_style(0x07);
        theme.dialog_controls.label.light_style =
            Style::new(palette_color(15), palette_color(7)).with_bold(true);
        theme.dialog_controls.label.hotkey_style =
            Style::new(palette_color(15), palette_color(7)).with_bold(true);
        theme.dialog_controls.input_line.normal_style = dos_style(0x0F);
        theme.dialog_controls.input_line.focused_style = dos_style(0x0F);
        theme.dialog_controls.input_line.invalid_style = dos_style(0x0F).with_bold(true);
        theme.dialog_controls.input_line.selection_style = dos_style(0x70);
        theme.dialog_controls.history.side_style = dos_style(0x07);
        theme.dialog_controls.history.arrow_style = dos_style(0x0F);
        theme.dialog_controls.drop_down.normal_style = dos_style(0x07);
        theme.dialog_controls.drop_down.focused_style = dos_style(0x70);
        theme.dialog_controls.drop_down.divider_style = dos_style(0x07);
        theme.dialog_controls.drop_down.arrow_style = dos_style(0x0F);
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
        theme.dialog_controls.editor.syntax = SyntaxTheme::black_white();
        theme.dialog_controls.list_viewer.normal_style = dos_style(0x07);
        theme.dialog_controls.list_viewer.focused_style = dos_style(0x70);
        theme.dialog_controls.list_viewer.selected_style = dos_style(0x0F);
        theme.dialog_controls.list_viewer.divider_style = dos_style(0x07);
        theme.desktop_controls.emoji_grid.focused_style = dos_style(0x0F);
        theme.window_controls.emoji_grid.focused_style = dos_style(0x0F);
        theme.dialog_controls.emoji_grid.normal_style = dos_style(0x07);
        theme.dialog_controls.emoji_grid.focused_style = dos_style(0x0F);
        theme.dialog_controls.outline.expanded_style = dos_style(0x07);
        theme.dialog_controls.outline.focused_style = dos_style(0x0F);
        theme.dialog_controls.outline.selected_style = dos_style(0x0F);
        theme.dialog_controls.outline.normal_style = dos_style(0x07);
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
        theme.dialog.timed_icon_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog.active_title_style =
            Style::new(palette_color(15), palette_color(7)).with_bold(true);
        theme.dialog.active_content_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog.dragging_frame_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog.dragging_icon_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog.dragging_title_style = Style::new(palette_color(0), palette_color(7));
        theme.dialog.dragging_content_style = Style::new(palette_color(0), palette_color(7));
        theme.menu_bar.normal_style = dos_style(0x70);
        theme.menu_bar.normal_hotkey_style = dos_style(0x0F).with_bold(true);
        theme.menu_bar.selected_style = dos_style(0x0F);
        theme.menu_bar.selected_hotkey_style = dos_style(0x0F).with_bold(true);
        theme.menu_bar.disabled_style = dos_style(0x78);
        theme.menu_bar.selected_disabled_style = dos_style(0x08);
        theme.menu_popup.normal_style = dos_style(0x70);
        theme.menu_popup.normal_hotkey_style = dos_style(0x0F).with_bold(true);
        theme.menu_popup.selected_style = dos_style(0x0F);
        theme.menu_popup.selected_hotkey_style = dos_style(0x0F).with_bold(true);
        theme.menu_popup.disabled_style = dos_style(0x78);
        theme.menu_popup.selected_disabled_style = dos_style(0x08);
        theme.menu_popup.frame_style = dos_style(0x70);
        theme.menu_popup.shadow_style = dos_style(0x08);
        theme.status_line.normal_style = dos_style(0x70);
        theme.status_line.normal_hotkey_style = dos_style(0x0F).with_bold(true);
        theme.status_line.selected_style = dos_style(0x0F);
        theme.status_line.selected_hotkey_style = dos_style(0x0F).with_bold(true);
        theme.status_line.disabled_style = Style::new(palette_color(8), palette_color(0));
        theme.status_line.selected_disabled_style =
            Style::new(palette_color(8), palette_color(7)).with_bold(true);
        theme.status_line.feedback_error_style = dos_style(0x0F).with_bold(true);
        theme.status_line.separator_style = dos_style(0x70);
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
        theme.dialog_controls.history.arrow_style = dos_style(0x0F);
        theme.dialog_controls.drop_down.normal_style = dos_style(0x07);
        theme.dialog_controls.drop_down.focused_style = dos_style(0x70);
        theme.dialog_controls.drop_down.divider_style = dos_style(0x07);
        theme.dialog_controls.drop_down.arrow_style = dos_style(0x0F);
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
        theme.desktop_controls.editor.syntax = SyntaxTheme::monochrome();
        theme.window_controls.editor.syntax = SyntaxTheme::monochrome();
        theme.dialog_controls.editor.normal_style = dos_style(0x07);
        theme.dialog_controls.editor.focused_style = dos_style(0x07);
        theme.dialog_controls.editor.selection_style = dos_style(0x70);
        theme.dialog_controls.editor.indicator_style = dos_style(0x0F);
        theme.dialog_controls.editor.indicator_drag_style = dos_style(0x07);
        theme.dialog_controls.editor.syntax = SyntaxTheme::monochrome();
        theme.dialog_controls.list_viewer.normal_style = dos_style(0x07);
        theme.dialog_controls.list_viewer.focused_style = dos_style(0x70);
        theme.dialog_controls.list_viewer.selected_style = dos_style(0x0F);
        theme.dialog_controls.list_viewer.divider_style = dos_style(0x07);
        theme.dialog_controls.emoji_grid.normal_style = dos_style(0x07);
        theme.dialog_controls.emoji_grid.focused_style = dos_style(0x0F);
        theme.dialog_controls.label.normal_style = dos_style(0x70);
        theme.dialog_controls.label.light_style = dos_style(0x70);
        theme.dialog_controls.label.hotkey_style = dos_style(0x0F);
        theme.desktop_controls.label.light_style = theme.desktop_controls.label.normal_style;
        theme.desktop_controls.label.hotkey_style = dos_style(0x0F);
        theme.window_controls.label.light_style = theme.window_controls.label.normal_style;
        theme.window_controls.label.hotkey_style = dos_style(0x0F);
        theme.desktop_controls.input_line.invalid_style = dos_style(0x0F);
        theme.window_controls.input_line.invalid_style = dos_style(0x0F);
        theme.dialog_controls.input_line.invalid_style = dos_style(0x0F);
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
        theme.desktop_controls.button.default_style =
            theme.desktop_controls.button.default_style.with_bold(false);
        theme.desktop_controls.button.pressed_style =
            theme.desktop_controls.button.pressed_style.with_bold(false);
        theme.desktop_controls.button.hotkey_style =
            theme.desktop_controls.button.hotkey_style.with_bold(false);
        theme.window_controls.button.default_style =
            theme.window_controls.button.default_style.with_bold(false);
        theme.window_controls.button.pressed_style =
            theme.window_controls.button.pressed_style.with_bold(false);
        theme.window_controls.button.hotkey_style =
            theme.window_controls.button.hotkey_style.with_bold(false);
        theme.desktop_controls.button.shadow_style = Style::new(palette_color(0), Color::Default);
        theme.window_controls.button.shadow_style = Style::new(palette_color(0), palette_color(0));
        theme.dialog_controls.button.shadow_style = Style::new(palette_color(0), palette_color(7));
        theme.desktop_controls.button.focused_style =
            theme.desktop_controls.button.focused_style.with_bold(false);
        theme.desktop_controls.button.disabled_style =
            Style::new(palette_color(0), palette_color(7));
        theme.window_controls.button.focused_style =
            theme.window_controls.button.focused_style.with_bold(false);
        theme.window_controls.button.disabled_style =
            Style::new(palette_color(0), palette_color(7));
        theme.dialog_controls.button.normal_style = dos_style(0x07);
        theme.dialog_controls.button.default_style = dos_style(0x07);
        theme.dialog_controls.button.focused_style = dos_style(0x0F);
        theme.dialog_controls.button.pressed_style = dos_style(0x70);
        theme.dialog_controls.button.disabled_style =
            Style::new(palette_color(0), palette_color(7));
        theme.dialog_controls.button.hotkey_style = dos_style(0x0F);
        theme.desktop_controls.button.hotkey_emphasis = TextEmphasis {
            bold: false,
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
        theme.window.active_title_style = theme.window.active_title_style.with_bold(false);
        theme.window.inactive_title_style = theme.window.inactive_title_style.with_bold(false);
        theme.window.dragging_title_style = theme.window.dragging_title_style.with_bold(false);
        theme.dialog.active_icon_style = theme.dialog.active_frame_style;
        theme.dialog.inactive_icon_style = theme.dialog.inactive_frame_style;
        theme.dialog.dragging_icon_style = theme.dialog.dragging_frame_style;
        theme.dialog.timed_icon_style = theme.dialog.active_icon_style;
        theme.dialog.active_frame_style = dos_style(0x70);
        theme.dialog.inactive_frame_style = dos_style(0x70);
        theme.dialog.dragging_frame_style = dos_style(0x70);
        theme.dialog.active_icon_style = dos_style(0x70);
        theme.dialog.inactive_icon_style = dos_style(0x70);
        theme.dialog.dragging_icon_style = dos_style(0x70);
        theme.dialog.timed_icon_style = dos_style(0x70);
        theme.dialog.active_title_style = dos_style(0x70);
        theme.dialog.inactive_title_style = dos_style(0x70);
        theme.dialog.dragging_title_style = dos_style(0x70);
        theme.window.shadows_enabled = false;
        theme.dialog.shadows_enabled = false;
        theme.window.shadow_style = Style::new(Color::Default, Color::Default);
        theme.dialog.shadow_style = Style::new(Color::Default, Color::Default);
        theme.menu_bar.normal_style = dos_style(0x07);
        theme.menu_bar.selected_style = dos_style(0x70);
        theme.menu_bar.disabled_style = dos_style(0x08);
        theme.menu_bar.selected_disabled_style = dos_style(0x78);
        theme.menu_popup.normal_style = dos_style(0x07);
        theme.menu_popup.selected_style = dos_style(0x70);
        theme.menu_popup.disabled_style = dos_style(0x08);
        theme.menu_popup.selected_disabled_style = dos_style(0x78);
        theme.menu_popup.frame_style = dos_style(0x07);
        theme.status_line.normal_style = dos_style(0x07);
        theme.status_line.selected_style = dos_style(0x70);
        theme.status_line.disabled_style = dos_style(0x08);
        theme.status_line.selected_disabled_style = dos_style(0x78);
        theme.menu_bar.normal_hotkey_style = dos_style(0x0F);
        theme.menu_bar.selected_hotkey_style = theme.menu_bar.selected_style;
        theme.menu_popup.normal_hotkey_style = dos_style(0x0F);
        theme.menu_popup.selected_hotkey_style = theme.menu_popup.selected_style;
        theme.status_line.normal_hotkey_style = dos_style(0x0F);
        theme.status_line.selected_hotkey_style = theme.status_line.selected_style;
        theme.status_line.separator_style = dos_style(0x07);
        theme.status_line.feedback_error_style = dos_style(0x0F);
        theme.desktop_controls.cluster.normal_hotkey_style = theme
            .desktop_controls
            .cluster
            .normal_hotkey_style
            .with_bold(false);
        theme.desktop_controls.cluster.selected_hotkey_style = theme
            .desktop_controls
            .cluster
            .selected_hotkey_style
            .with_bold(false);
        theme.window_controls.cluster.normal_hotkey_style = theme
            .window_controls
            .cluster
            .normal_hotkey_style
            .with_bold(false);
        theme.window_controls.cluster.selected_hotkey_style = theme
            .window_controls
            .cluster
            .selected_hotkey_style
            .with_bold(false);
        theme.dialog_controls.cluster.normal_hotkey_style = theme
            .dialog_controls
            .cluster
            .normal_hotkey_style
            .with_bold(false);
        theme.dialog_controls.cluster.selected_hotkey_style = theme
            .dialog_controls
            .cluster
            .selected_hotkey_style
            .with_bold(false);
        theme.desktop_controls.label.marker_char = ' ';
        theme.window_controls.label.marker_char = ' ';
        theme.dialog_controls.label.marker_char = ' ';
        theme
    }

    #[must_use]
    pub fn dark() -> Self {
        let mut theme = Self::color();
        theme.mode = ThemeMode::Dark;
        theme.color_table_16 = Some(DARK_COLOR_TABLE_16);
        theme.background_style = dark_style(DARK_MUTED, DARK_DESKTOP);
        theme.background_pattern = ' ';
        theme.desktop_controls = dark_control_theme(DARK_DESKTOP, DARK_FIELD);
        theme.window_controls = dark_control_theme(DARK_WINDOW, DARK_FIELD);
        theme.window_controls.editor.indicator_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_WINDOW).with_bold(true);
        theme.window_controls.editor.indicator_drag_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_WINDOW).with_bold(true);
        theme.dialog_controls = dark_control_theme(DARK_DIALOG, DARK_FIELD);
        theme.dialog_controls.file_info_pane_style = dark_style(DARK_CYAN, DARK_DIALOG);
        theme.dialog_controls.button.normal_style = dark_style(DARK_FOREGROUND, DARK_BORDER);
        theme.dialog_controls.button.default_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE).with_bold(true);
        theme.dialog_controls.button.focused_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT);
        theme.scrollbar.track_style = dark_style(DARK_BORDER, DARK_WINDOW);
        theme.scrollbar.arrow_style = dark_style(DARK_FOREGROUND, DARK_WINDOW);
        theme.scrollbar.thumb_style = dark_style(DARK_ACCENT, DARK_WINDOW);
        theme.scrollbar.disabled_track_style = dark_style(DARK_DISABLED, DARK_WINDOW);
        theme.window.active_frame_style = dark_style(DARK_BRIGHT_FOREGROUND, DARK_WINDOW);
        theme.window.active_icon_style = dark_style(DARK_GREEN, DARK_WINDOW);
        theme.window.timed_icon_style = theme.window.active_icon_style;
        theme.window.active_title_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_WINDOW).with_bold(true);
        theme.window.active_content_style = dark_style(DARK_FOREGROUND, DARK_WINDOW);
        theme.window.inactive_frame_style = dark_style(DARK_MUTED, DARK_WINDOW);
        theme.window.inactive_icon_style = dark_style(DARK_MUTED, DARK_WINDOW);
        theme.window.inactive_title_style = dark_style(DARK_MUTED, DARK_WINDOW);
        theme.window.inactive_content_style = dark_style(DARK_FOREGROUND, DARK_WINDOW);
        theme.window.dragging_frame_style = dark_style(DARK_GREEN, DARK_WINDOW);
        theme.window.dragging_icon_style = dark_style(DARK_GREEN, DARK_WINDOW);
        theme.window.dragging_title_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_WINDOW).with_bold(true);
        theme.window.dragging_content_style = dark_style(DARK_FOREGROUND, DARK_WINDOW);
        theme.window.shadow_style = dark_style(DARK_SHADOW, DARK_SHADOW);
        theme.dialog.active_frame_style = dark_style(DARK_BRIGHT_FOREGROUND, DARK_DIALOG);
        theme.dialog.active_icon_style = dark_style(DARK_GREEN, DARK_DIALOG);
        theme.dialog.timed_icon_style = dark_style(DARK_RED, DARK_DIALOG);
        theme.dialog.active_title_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_DIALOG).with_bold(true);
        theme.dialog.active_content_style = dark_style(DARK_FOREGROUND, DARK_DIALOG);
        theme.dialog.inactive_frame_style = dark_style(DARK_MUTED, DARK_DIALOG);
        theme.dialog.inactive_icon_style = dark_style(DARK_MUTED, DARK_DIALOG);
        theme.dialog.inactive_title_style = dark_style(DARK_MUTED, DARK_DIALOG);
        theme.dialog.inactive_content_style = dark_style(DARK_FOREGROUND, DARK_DIALOG);
        theme.dialog.dragging_frame_style = dark_style(DARK_GREEN, DARK_DIALOG);
        theme.dialog.dragging_icon_style = dark_style(DARK_GREEN, DARK_DIALOG);
        theme.dialog.dragging_title_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_DIALOG).with_bold(true);
        theme.dialog.dragging_content_style = dark_style(DARK_FOREGROUND, DARK_DIALOG);
        theme.dialog.shadow_style = dark_style(DARK_SHADOW, DARK_SHADOW);
        theme.menu_bar.normal_style = dark_style(DARK_FOREGROUND, DARK_PANEL);
        theme.menu_bar.normal_hotkey_style = dark_style(DARK_HOTKEY, DARK_PANEL).with_bold(true);
        theme.menu_bar.selected_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE).with_bold(true);
        theme.menu_bar.selected_hotkey_style =
            dark_style(DARK_HOTKEY, DARK_ACCENT_ACTIVE).with_bold(true);
        theme.menu_bar.disabled_style = dark_style(DARK_DISABLED, DARK_PANEL);
        theme.menu_bar.selected_disabled_style =
            dark_style(DARK_DISABLED, DARK_ACCENT_ACTIVE).with_bold(true);
        theme.menu_popup.normal_style = dark_style(DARK_FOREGROUND, DARK_DIALOG);
        theme.menu_popup.normal_hotkey_style = dark_style(DARK_HOTKEY, DARK_DIALOG).with_bold(true);
        theme.menu_popup.selected_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE).with_bold(true);
        theme.menu_popup.selected_hotkey_style =
            dark_style(DARK_HOTKEY, DARK_ACCENT_ACTIVE).with_bold(true);
        theme.menu_popup.disabled_style = dark_style(DARK_DISABLED, DARK_DIALOG);
        theme.menu_popup.selected_disabled_style =
            dark_style(DARK_DISABLED, DARK_ACCENT_ACTIVE).with_bold(true);
        theme.menu_popup.frame_style = dark_style(DARK_FOREGROUND, DARK_DIALOG);
        theme.menu_popup.shadow_style = dark_style(DARK_SHADOW, DARK_SHADOW);
        theme.menu_popup.shadows_enabled = true;
        theme.status_line.normal_style = dark_style(DARK_FOREGROUND, DARK_PANEL);
        theme.status_line.normal_hotkey_style = dark_style(DARK_HOTKEY, DARK_PANEL).with_bold(true);
        theme.status_line.selected_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE).with_bold(true);
        theme.status_line.selected_hotkey_style =
            dark_style(DARK_HOTKEY, DARK_ACCENT_ACTIVE).with_bold(true);
        theme.status_line.disabled_style = dark_style(DARK_DISABLED, DARK_PANEL);
        theme.status_line.selected_disabled_style =
            dark_style(DARK_DISABLED, DARK_ACCENT_ACTIVE).with_bold(true);
        theme.status_line.feedback_error_style =
            dark_style(DARK_BRIGHT_FOREGROUND, DARK_RED).with_bold(true);
        theme.status_line.separator_style = dark_style(DARK_MUTED, DARK_PANEL);
        theme
    }

    #[must_use]
    pub fn control_themes(&self, context: ControlThemeContext) -> ControlThemeSet {
        match context {
            ControlThemeContext::Desktop => self.desktop_controls,
            ControlThemeContext::Window(family) => self.window_control_themes(family),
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
            (ThemeMode::Dark, ControlThemeContext::Dialog(family)) => {
                let background = match family {
                    PaletteFamily::Secondary => DARK_ALERT_DIALOG,
                    PaletteFamily::Primary | PaletteFamily::Tertiary => DARK_DIALOG,
                };
                ScrollBarTheme {
                    track_style: dark_style(DARK_MUTED, background),
                    arrow_style: dark_style(DARK_BRIGHT_FOREGROUND, background),
                    thumb_style: dark_style(DARK_ACCENT, background),
                    disabled_track_style: dark_style(DARK_BORDER, background),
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
                track_style: dos_style(0x07),
                arrow_style: dos_style(0x0F),
                thumb_style: dos_style(0x0F),
                disabled_track_style: dos_style(0x08),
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
        match (self.mode, family) {
            (_, PaletteFamily::Primary) => self.window,
            (ThemeMode::Color, PaletteFamily::Secondary) => Theme::fv_secondary_window_frame(),
            (ThemeMode::Color, PaletteFamily::Tertiary) => Theme::fv_tertiary_window_frame(),
            (ThemeMode::Dark, PaletteFamily::Secondary) => Theme::dark_secondary_window_frame(),
            _ => self.window,
        }
    }

    #[must_use]
    pub fn window_control_themes(&self, family: PaletteFamily) -> ControlThemeSet {
        match (self.mode, family) {
            (_, PaletteFamily::Primary) => self.window_controls,
            (ThemeMode::Color, PaletteFamily::Secondary) => Theme::fv_secondary_window_controls(),
            (ThemeMode::Color, PaletteFamily::Tertiary) => Theme::fv_tertiary_window_controls(),
            (ThemeMode::Dark, PaletteFamily::Secondary) => {
                let mut controls = dark_control_theme(DARK_SECONDARY_WINDOW, DARK_FIELD);
                controls.editor.indicator_style =
                    dark_style(DARK_BRIGHT_FOREGROUND, DARK_SECONDARY_WINDOW).with_bold(true);
                controls.editor.indicator_drag_style =
                    dark_style(DARK_BRIGHT_FOREGROUND, DARK_SECONDARY_WINDOW).with_bold(true);
                controls
            }
            _ => self.window_controls,
        }
    }

    #[must_use]
    pub fn dialog_frame_theme(&self, family: PaletteFamily) -> FrameTheme {
        match (self.mode, family) {
            (_, PaletteFamily::Primary) => self.dialog,
            (ThemeMode::Color, PaletteFamily::Secondary) => Theme::fv_secondary_dialog_frame(),
            (ThemeMode::Color, PaletteFamily::Tertiary) => Theme::fv_tertiary_dialog_frame(),
            (ThemeMode::Dark, PaletteFamily::Secondary) => Theme::dark_secondary_dialog_frame(),
            _ => self.dialog,
        }
    }

    #[must_use]
    pub fn dialog_control_themes(&self, family: PaletteFamily) -> ControlThemeSet {
        match (self.mode, family) {
            (_, PaletteFamily::Primary) => self.dialog_controls,
            (ThemeMode::Color, PaletteFamily::Secondary) => Theme::fv_secondary_dialog_controls(),
            (ThemeMode::Color, PaletteFamily::Tertiary) => Theme::fv_tertiary_dialog_controls(),
            (ThemeMode::Dark, PaletteFamily::Secondary) => {
                dark_control_theme(DARK_ALERT_DIALOG, DARK_FIELD)
            }
            _ => self.dialog_controls,
        }
    }

    #[must_use]
    pub fn dark_secondary_window_frame() -> FrameTheme {
        FrameTheme {
            active_frame_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_SECONDARY_WINDOW),
            active_icon_style: dark_style(DARK_GREEN, DARK_SECONDARY_WINDOW),
            timed_icon_style: dark_style(DARK_GREEN, DARK_SECONDARY_WINDOW),
            active_title_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_SECONDARY_WINDOW)
                .with_bold(true),
            active_content_style: dark_style(DARK_FOREGROUND, DARK_SECONDARY_WINDOW),
            inactive_frame_style: dark_style(DARK_MUTED, DARK_SECONDARY_WINDOW),
            inactive_icon_style: dark_style(DARK_MUTED, DARK_SECONDARY_WINDOW),
            inactive_title_style: dark_style(DARK_MUTED, DARK_SECONDARY_WINDOW),
            inactive_content_style: dark_style(DARK_FOREGROUND, DARK_SECONDARY_WINDOW),
            dragging_frame_style: dark_style(DARK_GREEN, DARK_SECONDARY_WINDOW),
            dragging_icon_style: dark_style(DARK_GREEN, DARK_SECONDARY_WINDOW),
            dragging_title_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_SECONDARY_WINDOW)
                .with_bold(true),
            dragging_content_style: dark_style(DARK_FOREGROUND, DARK_SECONDARY_WINDOW),
            shadow_style: dark_style(DARK_SHADOW, DARK_SHADOW),
            shadows_enabled: true,
            active_glyphs: FrameGlyphs::WINDOW_ACTIVE,
            inactive_glyphs: FrameGlyphs::WINDOW_INACTIVE,
            dragging_glyphs: FrameGlyphs::WINDOW_INACTIVE,
        }
    }

    #[must_use]
    pub fn dark_secondary_dialog_frame() -> FrameTheme {
        FrameTheme {
            active_frame_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ALERT_DIALOG),
            active_icon_style: dark_style(DARK_GREEN, DARK_ALERT_DIALOG),
            timed_icon_style: dark_style(DARK_RED, DARK_ALERT_DIALOG),
            active_title_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ALERT_DIALOG)
                .with_bold(true),
            active_content_style: dark_style(DARK_FOREGROUND, DARK_ALERT_DIALOG),
            inactive_frame_style: dark_style(DARK_MUTED, DARK_ALERT_DIALOG),
            inactive_icon_style: dark_style(DARK_MUTED, DARK_ALERT_DIALOG),
            inactive_title_style: dark_style(DARK_MUTED, DARK_ALERT_DIALOG),
            inactive_content_style: dark_style(DARK_FOREGROUND, DARK_ALERT_DIALOG),
            dragging_frame_style: dark_style(DARK_GREEN, DARK_ALERT_DIALOG),
            dragging_icon_style: dark_style(DARK_GREEN, DARK_ALERT_DIALOG),
            dragging_title_style: dark_style(DARK_BRIGHT_FOREGROUND, DARK_ALERT_DIALOG)
                .with_bold(true),
            dragging_content_style: dark_style(DARK_FOREGROUND, DARK_ALERT_DIALOG),
            shadow_style: dark_style(DARK_SHADOW, DARK_SHADOW),
            shadows_enabled: true,
            active_glyphs: FrameGlyphs::WINDOW_ACTIVE,
            inactive_glyphs: FrameGlyphs::WINDOW_INACTIVE,
            dragging_glyphs: FrameGlyphs::WINDOW_INACTIVE,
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
    use super::{
        Color, ControlThemeContext, ControlThemeSet, DARK_ACCENT, DARK_ACCENT_ACTIVE,
        DARK_ALERT_DIALOG, DARK_BORDER, DARK_BRIGHT_FOREGROUND, DARK_DESKTOP, DARK_DIALOG,
        DARK_DISABLED, DARK_FIELD, DARK_FOREGROUND, DARK_GREEN, DARK_HOTKEY, DARK_MUTED,
        DARK_PANEL, DARK_SECONDARY_WINDOW, DARK_SELECTION, DARK_SHADOW, DARK_WINDOW, FrameGlyphs,
        FrameTheme, MenuBarTheme, MenuPopupTheme, PaletteFamily, ScrollBarTheme, StatusLineTheme,
        Style, Theme, ThemeMode, dos_style, palette_color,
    };

    fn assert_achromatic_color(name: &str, color: Color) {
        assert!(
            matches!(color, Color::Default)
                || color == palette_color(0)
                || color == palette_color(7)
                || color == palette_color(8)
                || color == palette_color(15),
            "{name} must be achromatic, got {color:?}",
        );
    }

    fn assert_achromatic_style(name: &str, style: Style) {
        assert_achromatic_color(&format!("{name}.foreground"), style.foreground);
        assert_achromatic_color(&format!("{name}.background"), style.background);
        assert!(!style.bold, "{name} must not use bold");
    }

    fn assert_control_theme_achromatic(prefix: &str, controls: ControlThemeSet) {
        assert_achromatic_style(&format!("{prefix}.static_text"), controls.static_text_style);
        assert_achromatic_style(
            &format!("{prefix}.file_info"),
            controls.file_info_pane_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.label.normal"),
            controls.label.normal_style,
        );
        assert_achromatic_style(&format!("{prefix}.label.light"), controls.label.light_style);
        assert_achromatic_style(
            &format!("{prefix}.label.hotkey"),
            controls.label.hotkey_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.input.normal"),
            controls.input_line.normal_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.input.focused"),
            controls.input_line.focused_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.input.invalid"),
            controls.input_line.invalid_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.input.selection"),
            controls.input_line.selection_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.input.cursor"),
            controls.input_line.cursor_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.history.side"),
            controls.history.side_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.history.arrow"),
            controls.history.arrow_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.drop.normal"),
            controls.drop_down.normal_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.drop.focused"),
            controls.drop_down.focused_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.drop.divider"),
            controls.drop_down.divider_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.drop.arrow"),
            controls.drop_down.arrow_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.progress.empty"),
            controls.progress_bar.empty_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.progress.filled"),
            controls.progress_bar.filled_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.progress.label"),
            controls.progress_bar.label_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.gauge.normal"),
            controls.gauge.normal_style,
        );
        assert_achromatic_style(&format!("{prefix}.gauge.other"), controls.gauge.other_style);
        assert_achromatic_style(
            &format!("{prefix}.gauge.highlight"),
            controls.gauge.highlight_style,
        );
        assert_achromatic_style(&format!("{prefix}.gauge.empty"), controls.gauge.empty_style);
        assert_achromatic_style(
            &format!("{prefix}.gauge.filled"),
            controls.gauge.filled_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.editor.normal"),
            controls.editor.normal_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.editor.focused"),
            controls.editor.focused_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.editor.selection"),
            controls.editor.selection_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.editor.indicator"),
            controls.editor.indicator_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.editor.indicator_drag"),
            controls.editor.indicator_drag_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.list.normal"),
            controls.list_viewer.normal_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.list.focused"),
            controls.list_viewer.focused_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.list.selected"),
            controls.list_viewer.selected_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.list.divider"),
            controls.list_viewer.divider_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.emoji.normal"),
            controls.emoji_grid.normal_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.emoji.focused"),
            controls.emoji_grid.focused_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.outline.normal"),
            controls.outline.normal_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.outline.expanded"),
            controls.outline.expanded_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.outline.focused"),
            controls.outline.focused_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.outline.selected"),
            controls.outline.selected_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.cluster.normal"),
            controls.cluster.normal_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.cluster.normal_hotkey"),
            controls.cluster.normal_hotkey_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.cluster.selected"),
            controls.cluster.selected_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.cluster.selected_hotkey"),
            controls.cluster.selected_hotkey_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.cluster.disabled"),
            controls.cluster.disabled_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.button.normal"),
            controls.button.normal_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.button.default"),
            controls.button.default_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.button.focused"),
            controls.button.focused_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.button.disabled"),
            controls.button.disabled_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.button.pressed"),
            controls.button.pressed_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.button.shadow"),
            controls.button.shadow_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.button.hotkey"),
            controls.button.hotkey_style,
        );
    }

    fn assert_scrollbar_achromatic(prefix: &str, scrollbar: ScrollBarTheme) {
        assert_achromatic_style(&format!("{prefix}.track"), scrollbar.track_style);
        assert_achromatic_style(&format!("{prefix}.arrow"), scrollbar.arrow_style);
        assert_achromatic_style(&format!("{prefix}.thumb"), scrollbar.thumb_style);
        assert_achromatic_style(
            &format!("{prefix}.disabled_track"),
            scrollbar.disabled_track_style,
        );
    }

    fn assert_frame_achromatic(prefix: &str, frame: FrameTheme) {
        assert_achromatic_style(&format!("{prefix}.active_frame"), frame.active_frame_style);
        assert_achromatic_style(
            &format!("{prefix}.inactive_frame"),
            frame.inactive_frame_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.dragging_frame"),
            frame.dragging_frame_style,
        );
        assert_achromatic_style(&format!("{prefix}.active_icon"), frame.active_icon_style);
        assert_achromatic_style(
            &format!("{prefix}.inactive_icon"),
            frame.inactive_icon_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.dragging_icon"),
            frame.dragging_icon_style,
        );
        assert_achromatic_style(&format!("{prefix}.timed_icon"), frame.timed_icon_style);
        assert_achromatic_style(&format!("{prefix}.active_title"), frame.active_title_style);
        assert_achromatic_style(
            &format!("{prefix}.inactive_title"),
            frame.inactive_title_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.dragging_title"),
            frame.dragging_title_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.active_content"),
            frame.active_content_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.inactive_content"),
            frame.inactive_content_style,
        );
        assert_achromatic_style(
            &format!("{prefix}.dragging_content"),
            frame.dragging_content_style,
        );
        assert_achromatic_style(&format!("{prefix}.shadow"), frame.shadow_style);
    }

    fn assert_menu_bar_achromatic(prefix: &str, menu: MenuBarTheme) {
        assert_achromatic_style(&format!("{prefix}.normal"), menu.normal_style);
        assert_achromatic_style(&format!("{prefix}.normal_hotkey"), menu.normal_hotkey_style);
        assert_achromatic_style(&format!("{prefix}.selected"), menu.selected_style);
        assert_achromatic_style(
            &format!("{prefix}.selected_hotkey"),
            menu.selected_hotkey_style,
        );
        assert_achromatic_style(&format!("{prefix}.disabled"), menu.disabled_style);
        assert_achromatic_style(
            &format!("{prefix}.selected_disabled"),
            menu.selected_disabled_style,
        );
    }

    fn assert_menu_popup_achromatic(prefix: &str, menu: MenuPopupTheme) {
        assert_menu_bar_achromatic(
            prefix,
            MenuBarTheme {
                normal_style: menu.normal_style,
                normal_hotkey_style: menu.normal_hotkey_style,
                selected_style: menu.selected_style,
                selected_hotkey_style: menu.selected_hotkey_style,
                disabled_style: menu.disabled_style,
                selected_disabled_style: menu.selected_disabled_style,
            },
        );
        assert_achromatic_style(&format!("{prefix}.frame"), menu.frame_style);
        assert_achromatic_style(&format!("{prefix}.shadow"), menu.shadow_style);
    }

    fn assert_status_line_achromatic(prefix: &str, status: StatusLineTheme) {
        assert_menu_bar_achromatic(
            prefix,
            MenuBarTheme {
                normal_style: status.normal_style,
                normal_hotkey_style: status.normal_hotkey_style,
                selected_style: status.selected_style,
                selected_hotkey_style: status.selected_hotkey_style,
                disabled_style: status.disabled_style,
                selected_disabled_style: status.selected_disabled_style,
            },
        );
        assert_achromatic_style(
            &format!("{prefix}.feedback_error"),
            status.feedback_error_style,
        );
        assert_achromatic_style(&format!("{prefix}.separator"), status.separator_style);
    }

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
        assert_eq!(theme.dialog_controls.history.arrow_style, dos_style(0x0F));
        assert_eq!(theme.dialog_controls.history.side_style, dos_style(0x07));
        assert_eq!(theme.dialog_controls.drop_down.arrow_style, dos_style(0x0F));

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
        assert_eq!(theme.dialog_controls.outline.normal_style, dos_style(0x07));
        assert_eq!(
            theme.dialog_controls.outline.expanded_style,
            dos_style(0x07)
        );
        assert_eq!(theme.dialog_controls.outline.focused_style, dos_style(0x0F));
        assert_eq!(
            theme.dialog_controls.outline.selected_style,
            dos_style(0x0F)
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
        assert_eq!(theme.dialog_controls.history.arrow_style, dos_style(0x0F));
        assert_eq!(theme.dialog_controls.history.side_style, dos_style(0x07));
        assert_eq!(theme.dialog_controls.drop_down.arrow_style, dos_style(0x0F));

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
    fn monochrome_dialog_controls_match_turbo_pascal_6_file_dialog_palette() {
        let theme = Theme::monochrome();
        let controls = theme.dialog_controls;

        assert_eq!(theme.dialog.active_frame_style, dos_style(0x70));
        assert_eq!(theme.dialog.active_icon_style, dos_style(0x70));
        assert_eq!(theme.dialog.active_title_style, dos_style(0x70));
        assert_eq!(theme.dialog.active_content_style, dos_style(0x70));
        assert_eq!(controls.label.normal_style, dos_style(0x70));
        assert_eq!(controls.label.light_style, dos_style(0x70));
        assert_eq!(controls.label.hotkey_style, dos_style(0x0F));

        assert_eq!(controls.input_line.normal_style, dos_style(0x07));
        assert_eq!(controls.input_line.focused_style, dos_style(0x07));
        assert_eq!(controls.file_info_pane_style, dos_style(0x07));
        assert_eq!(controls.list_viewer.normal_style, dos_style(0x07));
        assert_eq!(controls.list_viewer.focused_style, dos_style(0x70));

        assert_eq!(controls.button.normal_style, dos_style(0x07));
        assert_eq!(controls.button.default_style, dos_style(0x07));
        assert_eq!(controls.button.focused_style, dos_style(0x0F));
        assert_eq!(
            controls.button.disabled_style,
            Style::new(palette_color(0), palette_color(7))
        );
        assert_eq!(controls.button.hotkey_style, dos_style(0x0F));
    }

    #[test]
    fn monochrome_theme_roles_are_achromatic() {
        let theme = Theme::monochrome();

        assert_achromatic_style("background", theme.background_style);
        assert_control_theme_achromatic("desktop_controls", theme.desktop_controls);
        assert_control_theme_achromatic("window_controls", theme.window_controls);
        assert_control_theme_achromatic("dialog_controls", theme.dialog_controls);
        assert_scrollbar_achromatic("scrollbar", theme.scrollbar);
        assert_scrollbar_achromatic(
            "window_secondary_scrollbar",
            theme.scrollbar_theme(ControlThemeContext::Window(PaletteFamily::Secondary)),
        );
        assert_scrollbar_achromatic(
            "dialog_tertiary_scrollbar",
            theme.scrollbar_theme(ControlThemeContext::Dialog(PaletteFamily::Tertiary)),
        );
        assert_frame_achromatic("window", theme.window);
        assert_frame_achromatic("dialog", theme.dialog);
        assert_frame_achromatic(
            "secondary_window",
            theme.window_frame_theme(PaletteFamily::Secondary),
        );
        assert_frame_achromatic(
            "secondary_dialog",
            theme.dialog_frame_theme(PaletteFamily::Secondary),
        );
        assert_control_theme_achromatic(
            "secondary_window_controls",
            theme.window_control_themes(PaletteFamily::Secondary),
        );
        assert_control_theme_achromatic(
            "tertiary_dialog_controls",
            theme.dialog_control_themes(PaletteFamily::Tertiary),
        );
        assert_control_theme_achromatic(
            "context_secondary_window_controls",
            theme.control_themes(ControlThemeContext::Window(PaletteFamily::Secondary)),
        );
        assert_menu_bar_achromatic("menu_bar", theme.menu_bar);
        assert_menu_popup_achromatic("menu_popup", theme.menu_popup);
        assert_status_line_achromatic("status_line", theme.status_line);
    }

    #[test]
    fn monochrome_menu_matches_turbo_pascal_6_hercules_menu_palette() {
        let theme = Theme::monochrome();

        assert_eq!(
            theme.background_style,
            Style::new(palette_color(0), palette_color(7))
        );
        assert_eq!(theme.background_pattern, '░');
        assert_eq!(theme.menu_bar.normal_style, dos_style(0x07));
        assert_eq!(theme.menu_bar.selected_style, dos_style(0x70));
        assert_eq!(theme.menu_bar.normal_hotkey_style, dos_style(0x0F));
        assert_eq!(theme.menu_bar.selected_hotkey_style, dos_style(0x70));
        assert_eq!(theme.menu_popup.normal_style, dos_style(0x07));
        assert_eq!(theme.menu_popup.selected_style, dos_style(0x70));
        assert_eq!(theme.menu_popup.frame_style, dos_style(0x07));
        assert_eq!(theme.menu_popup.normal_hotkey_style, dos_style(0x0F));
        assert_eq!(theme.menu_popup.selected_hotkey_style, dos_style(0x70));
        assert_eq!(theme.status_line.normal_style, dos_style(0x07));
        assert_eq!(theme.status_line.normal_hotkey_style, dos_style(0x0F));
    }

    #[test]
    fn dark_theme_uses_modern_rgb_roles() {
        let theme = Theme::dark();

        assert_eq!(theme.mode, ThemeMode::Dark);
        assert_eq!(theme.background_style, Style::new(DARK_MUTED, DARK_DESKTOP));
        assert_eq!(theme.background_pattern, ' ');
        assert_eq!(
            theme.menu_bar.normal_style,
            Style::new(DARK_FOREGROUND, DARK_PANEL)
        );
        assert_eq!(
            theme.window.active_frame_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_WINDOW)
        );
        assert_eq!(
            theme.window.active_title_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_WINDOW).with_bold(true)
        );
        assert_eq!(
            theme.window.active_icon_style,
            Style::new(DARK_GREEN, DARK_WINDOW)
        );
        assert_eq!(
            theme.window.dragging_frame_style,
            Style::new(DARK_GREEN, DARK_WINDOW)
        );
        assert_eq!(theme.window.dragging_glyphs, FrameGlyphs::WINDOW_INACTIVE);
        assert_eq!(
            theme.window.dragging_title_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_WINDOW).with_bold(true)
        );
        assert_eq!(
            theme.window.dragging_icon_style,
            Style::new(DARK_GREEN, DARK_WINDOW)
        );
        assert_eq!(
            theme.dialog.dragging_frame_style,
            Style::new(DARK_GREEN, DARK_DIALOG)
        );
        assert_eq!(theme.dialog.dragging_glyphs, FrameGlyphs::WINDOW_INACTIVE);
        assert_eq!(
            theme.dialog.dragging_title_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_DIALOG).with_bold(true)
        );
        assert_eq!(
            theme.dialog.dragging_icon_style,
            Style::new(DARK_GREEN, DARK_DIALOG)
        );
        assert_eq!(
            theme.window.active_content_style,
            Style::new(DARK_FOREGROUND, DARK_WINDOW)
        );
        assert_eq!(
            theme.dialog_controls.button.focused_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_ACCENT)
        );
        assert_eq!(
            theme.dialog_controls.button.disabled_style,
            Style::new(DARK_DISABLED, DARK_BORDER)
        );
        assert_eq!(
            theme.window_controls.button.shadow_style,
            Style::new(DARK_SHADOW, DARK_WINDOW)
        );
        assert_eq!(
            theme.window_controls.editor.indicator_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_WINDOW).with_bold(true)
        );
        assert_eq!(
            theme.window_controls.editor.indicator_drag_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_WINDOW).with_bold(true)
        );
        assert_eq!(
            theme.dialog_controls.button.shadow_style,
            Style::new(DARK_SHADOW, DARK_DIALOG)
        );
        assert_eq!(
            theme.dialog_controls.input_line.selection_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_SELECTION)
        );
        assert_eq!(
            theme.dialog_controls.cluster.normal_style,
            Style::new(DARK_FOREGROUND, DARK_FIELD)
        );
        assert_eq!(
            theme.dialog_controls.cluster.normal_hotkey_style,
            Style::new(DARK_HOTKEY, DARK_FIELD).with_bold(true)
        );
        assert_eq!(
            theme.dialog_controls.cluster.disabled_style,
            Style::new(DARK_DISABLED, DARK_FIELD)
        );
        assert_eq!(
            theme.dialog_controls.history.side_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE)
        );
        assert_eq!(
            theme.dialog_controls.history.arrow_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE)
        );
        assert_eq!(
            theme.dialog_controls.drop_down.arrow_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_ACCENT_ACTIVE)
        );
        let dialog_scrollbar =
            theme.scrollbar_theme(ControlThemeContext::Dialog(PaletteFamily::Primary));
        assert_eq!(
            dialog_scrollbar.track_style,
            Style::new(DARK_MUTED, DARK_DIALOG)
        );
        assert_eq!(
            dialog_scrollbar.thumb_style,
            Style::new(DARK_ACCENT, DARK_DIALOG)
        );
        let alert_scrollbar =
            theme.scrollbar_theme(ControlThemeContext::Dialog(PaletteFamily::Secondary));
        assert_eq!(
            alert_scrollbar.track_style,
            Style::new(DARK_MUTED, DARK_ALERT_DIALOG)
        );
        assert_eq!(
            alert_scrollbar.thumb_style,
            Style::new(DARK_ACCENT, DARK_ALERT_DIALOG)
        );
        assert_eq!(
            theme
                .dialog_frame_theme(PaletteFamily::Secondary)
                .active_content_style,
            Style::new(DARK_FOREGROUND, DARK_ALERT_DIALOG)
        );
        assert_eq!(
            theme
                .dialog_control_themes(PaletteFamily::Secondary)
                .static_text_style,
            Style::new(DARK_FOREGROUND, DARK_ALERT_DIALOG)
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
        assert_eq!(mono_window_scrollbar.track_style, dos_style(0x07));
        assert_eq!(mono_window_scrollbar.arrow_style, dos_style(0x0F));
        assert_eq!(mono_window_scrollbar.thumb_style, dos_style(0x0F));
        assert_eq!(mono_window_scrollbar.disabled_track_style, dos_style(0x08));
        assert_eq!(mono_window_scrollbar.horizontal_left_arrow, '◄');
        assert_eq!(mono_window_scrollbar.horizontal_right_arrow, '►');
        assert_eq!(mono_window_scrollbar.vertical_up_arrow, '▲');
        assert_eq!(mono_window_scrollbar.vertical_down_arrow, '▼');
        let mono_dialog_scrollbar =
            mono.scrollbar_theme(ControlThemeContext::Dialog(PaletteFamily::Primary));
        assert_eq!(mono_dialog_scrollbar.track_style, dos_style(0x07));
        assert_eq!(mono_dialog_scrollbar.arrow_style, dos_style(0x07));
        assert_eq!(mono_dialog_scrollbar.horizontal_left_arrow, '◄');
        assert_eq!(mono_dialog_scrollbar.horizontal_right_arrow, '►');
        assert_eq!(mono_dialog_scrollbar.vertical_up_arrow, '▲');
        assert_eq!(mono_dialog_scrollbar.vertical_down_arrow, '▼');
    }

    #[test]
    fn non_color_modes_keep_window_palette_families_in_current_theme() {
        let dark = Theme::dark();
        assert_eq!(
            dark.window_frame_theme(PaletteFamily::Secondary),
            Theme::dark_secondary_window_frame()
        );
        assert_eq!(
            dark.window_frame_theme(PaletteFamily::Secondary)
                .active_content_style,
            Style::new(DARK_FOREGROUND, DARK_SECONDARY_WINDOW)
        );
        assert_eq!(
            dark.window_frame_theme(PaletteFamily::Secondary)
                .dragging_frame_style,
            Style::new(DARK_GREEN, DARK_SECONDARY_WINDOW)
        );
        assert_eq!(
            dark.window_frame_theme(PaletteFamily::Secondary)
                .dragging_glyphs,
            FrameGlyphs::WINDOW_INACTIVE
        );
        assert_eq!(
            dark.window_frame_theme(PaletteFamily::Secondary)
                .active_icon_style,
            Style::new(DARK_GREEN, DARK_SECONDARY_WINDOW)
        );
        assert_eq!(
            dark.dialog_frame_theme(PaletteFamily::Secondary),
            Theme::dark_secondary_dialog_frame()
        );
        assert_eq!(
            dark.dialog_frame_theme(PaletteFamily::Secondary)
                .dragging_frame_style,
            Style::new(DARK_GREEN, DARK_ALERT_DIALOG)
        );
        assert_eq!(
            dark.dialog_frame_theme(PaletteFamily::Secondary)
                .dragging_glyphs,
            FrameGlyphs::WINDOW_INACTIVE
        );
        assert_eq!(
            dark.window_control_themes(PaletteFamily::Secondary)
                .static_text_style,
            Style::new(DARK_FOREGROUND, DARK_SECONDARY_WINDOW)
        );
        assert_eq!(
            dark.window_control_themes(PaletteFamily::Secondary)
                .button
                .shadow_style,
            Style::new(DARK_SHADOW, DARK_SECONDARY_WINDOW)
        );
        assert_eq!(
            dark.window_control_themes(PaletteFamily::Secondary)
                .editor
                .indicator_drag_style,
            Style::new(DARK_BRIGHT_FOREGROUND, DARK_SECONDARY_WINDOW).with_bold(true)
        );
        assert_eq!(
            dark.window_control_themes(PaletteFamily::Tertiary),
            dark.window_controls
        );

        let monochrome = Theme::monochrome();
        assert_eq!(
            monochrome.window_frame_theme(PaletteFamily::Secondary),
            monochrome.window
        );
        assert_eq!(
            monochrome.window_control_themes(PaletteFamily::Tertiary),
            monochrome.window_controls
        );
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
