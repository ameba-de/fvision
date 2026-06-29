//! Core runtime types shared across the library.

mod cell;
mod event;
mod geometry;
mod style;
mod syntax;
mod theme;

pub use cell::{Cell, Surface, terminal_cell_width};
pub use event::*;
pub use geometry::{Point, Rect, Size};
pub use style::{Color, Style};
pub use syntax::{
    RustLikeSyntaxHighlighter, SyntaxAccent, SyntaxColorHint, SyntaxHighlighter, SyntaxLineTokens,
    SyntaxRole, SyntaxScope, SyntaxScopeStyle, SyntaxScopeStyleRule, SyntaxState, SyntaxTokenSpan,
};
pub use theme::{
    ButtonChrome, ButtonTheme, ControlThemeContext, ControlThemeSet, EditorTheme, FrameGlyphs,
    FrameTheme, GaugeTheme, HistoryTheme, InputLineTheme, LabelTheme, ListViewerTheme,
    MenuBarTheme, MenuPopupGlyphs, MenuPopupTheme, PaletteFamily, ProgressBarTheme, ScrollBarTheme,
    StatusLineTheme, SyntaxStyle, SyntaxTheme, TextEmphasis, Theme, ThemeMode,
};
