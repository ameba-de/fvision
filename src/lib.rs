//! `fvision` is a portable text UI toolkit inspired by Free Vision.
//!
//! The crate is intentionally starting as a single library crate with internal
//! module boundaries. This keeps the public integration story simple for
//! clients while letting the internals evolve as the architecture solidifies.

mod backend;

pub mod app;
pub mod core;
pub mod declarative;
pub mod widgets;

pub use app::Application;
pub use core::{
    ButtonChrome, ButtonTheme, Cell, Color, CommandId, ControlThemeContext, ControlThemeSet, Event,
    FrameGlyphs, FrameTheme, InputLineTheme, KeyCode, KeyEvent, LabelTheme, MenuBarTheme,
    MenuPopupGlyphs, MenuPopupTheme, Modifiers, Point, Rect, ScrollBarTheme, Size, StatusLineTheme,
    Style, Surface, TextEmphasis, Theme, ThemeMode,
};
pub use widgets::{
    Button, ButtonRole, Dialog, Feedback, FeedbackLevel, HC_NO_CONTEXT, HelpContext, InputLine,
    InputValidator, Label, MenuBar, MenuItem, Root, ScrollBarOrientation, Scroller,
    StandardScrollBarOptions, StaticText, StatusDef, StatusItem, StatusLine, ValidationResult,
    WidgetId, WidgetNode, Window,
};
