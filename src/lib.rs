//! `fvision` is a portable text UI toolkit inspired by Free Vision.
//!
//! The crate is intentionally starting as a single library crate with internal
//! module boundaries. This keeps the public integration story simple for
//! clients while letting the internals evolve as the architecture solidifies.
//!
//! # Driver model
//!
//! The widget/runtime layer is device-agnostic. Applications render into a
//! retained [`Surface`] and consume normalized [`Event`] values, while host
//! integration happens through separate [`InputDriver`] and [`OutputDriver`]
//! traits.
//!
//! This means a client can:
//! - use the built-in ANSI/VT terminal drivers for ordinary console programs
//! - plug in an emulator that draws an FV screen into a GUI window
//! - map the same UI onto an embedded character display and a few buttons
//!
//! The built-in drivers are:
//! - [`AnsiInputDriver`] / [`AnsiOutputDriver`] for interactive terminals
//! - [`MemoryInputDriver`] / [`MemoryOutputDriver`] for tests and scripted
//!   non-terminal hosts
//! - [`WindowsInputDriver`] / [`WindowsOutputDriver`] as the current public
//!   Windows skeleton
//!
//! [`Application::run_with_drivers`] and
//! [`Application::run_until_command_with_drivers`] are the main integration
//! points for custom hosts.
//!
//! # Example
//!
//! The runnable example at `examples/custom_driver.rs` shows the smallest
//! useful custom host: it replays a fixed event sequence and records the final
//! rendered frame instead of talking to a real terminal.

#[path = "backend/mod.rs"]
pub mod driver;

pub mod app;
pub mod core;
pub mod declarative;
pub mod widgets;

pub use app::Application;
pub use core::*;
pub use driver::{
    AnsiInputDriver, AnsiOutputDriver, InputDriver, MemoryInputDriver, MemoryOutputDriver,
    OutputDriver, WindowsInputDriver, WindowsOutputDriver,
};
pub use widgets::{
    Button, ButtonRole, CheckBoxes, Dialog, DropDown, EditWindow, Feedback, FeedbackLevel,
    FilterValidator, HC_NO_CONTEXT, HelpContext, History, HistoryViewer, HistoryWindow, InputLine,
    InputValidator, Label, ListBox, MenuBar, MenuItem, MultiCheckBoxes, PictureValidator,
    ProgressBar, RadioButtons, RangeValidator, Root, ScrollBarOrientation, Scroller,
    StandardScrollBarOptions, StaticText, StatusDef, StatusItem, StatusLine, StringLookupValidator,
    ValidationResult, WidgetId, WidgetNode, Window,
};
