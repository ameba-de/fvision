//! Core runtime types shared across the library.

mod cell;
mod event;
mod geometry;
mod layout;
mod style;
mod syntax;
mod theme;

pub use cell::{Cell, Surface, terminal_cell_width};
pub use event::*;
pub use geometry::{Point, Rect, Size};
pub use layout::{
    AxisConstraints, AxisSizePolicy, AxisSizeTarget, LayoutAlignment, LayoutChildOptions,
    LayoutDirection, LayoutInsets, LayoutInvalidation, LayoutKind, LayoutVisibility,
    MeasureContext, SizeConstraints, WeightedAllocation, distribute_weighted_surplus,
};
pub use style::{Color, ColorTable16, Style};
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
pub(crate) use theme::{DARK_COLOR_TABLE_16, DARK_DISABLED};
