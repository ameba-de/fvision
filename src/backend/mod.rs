//! Driver abstractions and built-in ANSI terminal drivers.
//!
//! The widget/runtime layer works only with normalized [`Event`] values and a
//! retained [`Surface`]. Input and output are therefore replaceable: a client
//! can keep the default ANSI terminal drivers, swap in a graphical host that
//! emulates an FV screen, or map the same UI onto an embedded display and a
//! handful of hardware buttons.

use std::collections::VecDeque;
use std::env;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
use crate::core::Color;
use crate::core::{Event, KeyEvent, MouseEvent, Point, Size, Style, Surface};
#[cfg(test)]
use crate::core::{KeyCode, Modifiers, MouseButton};

mod capabilities;
mod color;
#[cfg_attr(windows, allow(dead_code))]
mod control;
mod freebsd_console;
mod glyph;
#[cfg(any(target_os = "linux", all(test, unix)))]
#[cfg_attr(all(test, unix, not(target_os = "linux")), allow(dead_code))]
mod gpm;
#[cfg_attr(windows, allow(dead_code))]
mod input;
#[cfg(target_os = "linux")]
mod linux_console;
mod renderer;
#[cfg(any(target_os = "freebsd", all(test, unix)))]
#[cfg_attr(all(test, unix, not(target_os = "freebsd")), allow(dead_code))]
mod sysmouse;
mod terminfo;

#[cfg(test)]
use capabilities::terminal_capabilities_from_values;
pub use capabilities::{
    TerminalCapabilities, TerminalCapabilitySourceKind, TerminalColorMode, TerminalDetection,
    TerminalDetectionKind, TerminalFamily, TerminalGlyphMode, TerminalMouseTrackingMode,
    TerminalProfile, TerminalProfileOverride, TerminalRuntimeProbe, TerminalSessionOptions,
};
#[cfg(test)]
use color::{TerminalOutputColor, terminal_output_color};
#[cfg(test)]
use control::{
    TerminalControl, control_transcript_for_profile, emitted_controls_for_profile,
    input_session_enter_controls, input_session_exit_controls, mouse_reporting_tracking_control,
    output_session_enter_controls, output_session_exit_controls, sgr_mouse_reporting_control,
    write_cursor_position_with_profile, write_style_with_profile,
};
pub use control::{TerminalControlProfile, TerminalSessionControl, TerminalSessionPlan};
#[cfg(test)]
use glyph::{TerminalOutputGlyph, terminal_output_glyph, write_glyph_with_profile};
#[cfg(test)]
use input::{
    ALT_MODIFIERS, CONTROL_MODIFIERS, SHIFT_MODIFIERS, TERMINAL_ESCAPE_SEQUENCES,
    bracketed_paste_char_event, decode_alt_byte, decode_alt_bytes,
    decode_alt_escape_sequence_with_capabilities, decode_byte, decode_escape_sequence,
    decode_known_escape_sequence, decode_known_escape_sequence_with_capabilities, decode_meta_byte,
    decode_text_bytes, is_known_escape_prefix, is_known_escape_prefix_of_longer,
    is_known_escape_prefix_with_capabilities, terminal_escape_sequence_action,
};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix::{AnsiInputSession, AnsiOutputSession};
#[cfg(all(test, unix))]
use unix::{configure_raw_mode, poll_error_from_revents};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::{AnsiInputSession, AnsiOutputSession, WindowsInputSession, WindowsOutputSession};

#[cfg(unix)]
type AnsiInputPlatformState = AnsiInputSession;
#[cfg(windows)]
type AnsiInputPlatformState = AnsiInputSession;
#[cfg(not(any(unix, windows)))]
type AnsiInputPlatformState = ();

#[cfg(unix)]
type AnsiOutputPlatformState = AnsiOutputSession;
#[cfg(windows)]
type AnsiOutputPlatformState = AnsiOutputSession;
#[cfg(not(any(unix, windows)))]
type AnsiOutputPlatformState = ();

impl TerminalDetection {
    /// Terminal-control profile selected for this detection result.
    #[must_use]
    pub fn control_profile(&self) -> TerminalControlProfile {
        TerminalControlProfile::from_capabilities(self.capabilities)
    }

    /// Default session controls this detected terminal profile can emit.
    #[must_use]
    pub fn session_plan(&self) -> TerminalSessionPlan {
        TerminalSessionPlan::from_capabilities(self.capabilities)
    }
}

/// Terminal-originated events before the app decides how to route them.
///
/// Keeping this separate from the widget/runtime `Event` model gives the
/// backend an explicit place for terminal lifecycle signals such as resize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(dead_code)]
pub(crate) enum TerminalEvent {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Resize(Size),
    FocusGained,
    FocusLost,
    CloseRequested,
}

impl TerminalEvent {
    #[must_use]
    #[cfg_attr(windows, allow(dead_code))]
    pub const fn into_runtime_event(self) -> Option<Event> {
        match self {
            Self::Key(key) => Some(Event::Key(key)),
            Self::Mouse(mouse) => Some(Event::Mouse(mouse)),
            Self::Resize(size) => Some(Event::Resize(size)),
            Self::FocusGained => Some(Event::FocusGained),
            Self::FocusLost => Some(Event::FocusLost),
            Self::CloseRequested => Some(Event::CloseRequested),
        }
    }
}

/// A replaceable source of normalized framework events.
///
/// Drivers are expected to translate device-specific input into the crate's
/// stable [`Event`] model. A keyboard-and-mouse terminal, a GUI host window,
/// or an embedded keypad can therefore all drive the same retained widget
/// tree.
pub trait InputDriver {
    /// Performs driver-specific setup before the application loop starts.
    ///
    /// ANSI terminal input uses this to enter raw mode and enable mouse and
    /// resize reporting. Simpler drivers can keep the default no-op
    /// implementation.
    fn enter(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Performs driver-specific cleanup after the application loop ends.
    ///
    /// The default no-op implementation keeps simple drivers lightweight while
    /// still letting terminal-oriented drivers restore device state.
    fn exit(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Blocks until the next normalized input event is available.
    fn read_event(&mut self) -> io::Result<Event>;

    /// Waits up to the requested duration for the next normalized input event.
    ///
    /// This gives passive widgets such as clocks a way to trigger periodic
    /// redraws without forcing every host to implement its own outer poll
    /// loop. Drivers that do not support timed waits can keep the default
    /// implementation, which simply blocks for the next event.
    fn read_event_timeout(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        let _ = timeout;
        self.read_event().map(Some)
    }
}

/// A replaceable renderer for the retained FV surface.
///
/// The runtime always renders into the same cell grid abstraction. Output
/// drivers decide how that surface reaches the user, whether via ANSI escape
/// sequences, a simulated DOS window, or a custom character LCD.
pub trait OutputDriver {
    /// Performs driver-specific setup before rendering starts.
    fn enter(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Performs driver-specific cleanup after rendering stops.
    fn exit(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Performs optional session-finalization work after an interactive run.
    ///
    /// This is distinct from `exit()`: a terminal driver may want to clear and
    /// reset the screen when an application session ends, while a one-shot
    /// render path should generally leave its output visible.
    fn finish_session(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Invalidates any cached frame state so the next render repaints the
    /// whole visible surface.
    fn invalidate_render_cache(&mut self) {}

    /// Returns the current drawable size of the output target.
    fn size(&mut self) -> io::Result<Size>;

    /// Whether the application should draw a cell-based mouse pointer into the
    /// retained surface before handing it to this output driver.
    fn uses_software_mouse_cursor(&self) -> bool {
        false
    }

    /// Renders one retained frame and optional text cursor position.
    fn render(&mut self, surface: &Surface, cursor_position: Option<Point>) -> io::Result<()>;
}

/// Combined host driver for integrations that own input and output together.
///
/// The lower-level [`InputDriver`] and [`OutputDriver`] traits stay separate so
/// tests and advanced hosts can mix implementations freely. This trait models
/// the common case: one terminal, GUI window, console, or embedded device owns
/// both event input and surface output as a single host integration.
pub trait HostDriver {
    /// Borrows the input and output halves of this host for one application
    /// loop or modal helper.
    fn split(&mut self) -> (&mut dyn InputDriver, &mut dyn OutputDriver);

    /// Fallible variant used by built-in auto-detected hosts.
    ///
    /// Custom hosts can usually rely on the default implementation. The
    /// platform-neutral built-in host overrides this so unsupported targets
    /// fail with `io::ErrorKind::Unsupported` instead of panicking during
    /// application startup.
    fn try_split(&mut self) -> io::Result<(&mut dyn InputDriver, &mut dyn OutputDriver)> {
        Ok(self.split())
    }
}

/// Small adapter that combines any input and output driver pair into one host.
#[derive(Debug, Clone)]
pub struct DriverPair<I, O> {
    input: I,
    output: O,
}

impl<I, O> DriverPair<I, O> {
    #[must_use]
    pub const fn new(input: I, output: O) -> Self {
        Self { input, output }
    }

    #[must_use]
    pub const fn input(&self) -> &I {
        &self.input
    }

    pub fn input_mut(&mut self) -> &mut I {
        &mut self.input
    }

    #[must_use]
    pub const fn output(&self) -> &O {
        &self.output
    }

    pub fn output_mut(&mut self) -> &mut O {
        &mut self.output
    }

    #[must_use]
    pub fn into_parts(self) -> (I, O) {
        (self.input, self.output)
    }
}

impl<I: Default, O: Default> Default for DriverPair<I, O> {
    fn default() -> Self {
        Self::new(I::default(), O::default())
    }
}

impl<I: InputDriver, O: OutputDriver> HostDriver for DriverPair<I, O> {
    fn split(&mut self) -> (&mut dyn InputDriver, &mut dyn OutputDriver) {
        (&mut self.input, &mut self.output)
    }
}

impl DriverPair<AnsiInputDriver, AnsiOutputDriver> {
    /// Builds the default ANSI/VT terminal host from the current environment.
    ///
    /// This is the constructor ordinary terminal applications should use. It
    /// detects the terminal family/capabilities once and gives both the input
    /// and output halves the same profile, so a Linux console, a FreeBSD
    /// console, Alacritty, or a weaker VT-style terminal all start from one
    /// synchronized decision.
    #[must_use]
    pub fn autodetect() -> Self {
        Self::from_detection(TerminalDetection::from_environment())
    }

    /// Builds the default ANSI/VT terminal host from an explicit detection result.
    ///
    /// This keeps diagnostic detection and driver construction synchronized
    /// when startup code has already inspected the terminal environment.
    #[must_use]
    pub fn from_detection(detection: TerminalDetection) -> Self {
        Self::from_detection_and_options(detection, TerminalSessionOptions::default())
    }

    /// Builds an ANSI/VT terminal host from explicit detection and session options.
    #[must_use]
    pub fn from_detection_and_options(
        detection: TerminalDetection,
        options: TerminalSessionOptions,
    ) -> Self {
        Self::new(
            AnsiInputDriver::from_detection_and_options(detection.clone(), options),
            AnsiOutputDriver::from_detection_and_options(detection, options),
        )
    }

    /// Builds an ANSI/VT terminal host with explicit capabilities.
    ///
    /// This is mainly for tests, diagnostics, and forced fallback modes. Custom
    /// devices such as embedded LCD/button hosts should usually implement
    /// [`InputDriver`] and [`OutputDriver`] directly and combine them with
    /// [`DriverPair::new`].
    #[must_use]
    pub fn with_capabilities(capabilities: TerminalCapabilities) -> Self {
        Self::with_capabilities_and_options(capabilities, TerminalSessionOptions::default())
    }

    /// Builds an ANSI/VT terminal host with autodetected capabilities and
    /// explicit session options.
    ///
    /// This is useful for terminal applications that want to opt into or out
    /// of session behavior such as alternate-screen use while still relying on
    /// platform/terminal autodetection.
    #[must_use]
    pub fn with_options(options: TerminalSessionOptions) -> Self {
        Self::with_capabilities_and_options(TerminalCapabilities::from_environment(), options)
    }

    /// Builds an ANSI/VT terminal host with fully explicit capabilities and
    /// session options.
    ///
    /// Prefer [`Self::autodetect`] for normal applications.
    #[must_use]
    pub fn with_capabilities_and_options(
        capabilities: TerminalCapabilities,
        options: TerminalSessionOptions,
    ) -> Self {
        Self::new(
            AnsiInputDriver::with_capabilities_and_options(capabilities, options),
            AnsiOutputDriver::with_capabilities_and_options(capabilities, options),
        )
    }
}

/// Built-in ANSI/VT terminal host driver.
pub type AnsiTerminalDriver = DriverPair<AnsiInputDriver, AnsiOutputDriver>;

/// In-memory host driver for tests and scripted non-terminal integrations.
pub type MemoryDriver = DriverPair<MemoryInputDriver, MemoryOutputDriver>;

/// Native Windows Console API host driver.
#[cfg(windows)]
pub type WindowsNativeConsoleDriver = DriverPair<WindowsInputDriver, WindowsOutputDriver>;

#[cfg(windows)]
impl DriverPair<WindowsInputDriver, WindowsOutputDriver> {
    /// Builds a native Windows Console API host with explicit session options.
    #[must_use]
    pub fn with_options(options: TerminalSessionOptions) -> Self {
        Self::new(
            WindowsInputDriver::with_options(options),
            WindowsOutputDriver::with_options(options),
        )
    }
}

/// Platform-level host selected by built-in autodetection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutoHostKind {
    /// ANSI/VT terminal backend.
    AnsiTerminal,
    /// Native Windows Console API backend.
    WindowsNativeConsole,
    /// Windows console host with virtual-terminal processing enabled.
    WindowsVirtualTerminal,
    /// No built-in host is available for this target.
    Unsupported,
}

impl AutoHostKind {
    /// Whether this built-in host choice carries terminal-environment details.
    #[must_use]
    pub const fn uses_terminal_detection(self) -> bool {
        matches!(self, Self::AnsiTerminal | Self::WindowsVirtualTerminal)
    }

    /// Whether this built-in host choice can be constructed on the current target.
    #[must_use]
    pub const fn is_supported_on_current_target(self) -> bool {
        match self {
            Self::AnsiTerminal => cfg!(unix),
            Self::WindowsNativeConsole | Self::WindowsVirtualTerminal => cfg!(windows),
            Self::Unsupported => false,
        }
    }
}

/// Inspectable result of built-in host autodetection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoHostDetection {
    pub kind: AutoHostKind,
    pub terminal: Option<TerminalDetection>,
}

impl AutoHostDetection {
    /// Whether this built-in host choice carries terminal-environment details.
    #[must_use]
    pub const fn uses_terminal_detection(&self) -> bool {
        self.kind.uses_terminal_detection()
    }

    /// Whether this built-in host choice can be constructed on the current target.
    #[must_use]
    pub const fn is_supported_on_current_target(&self) -> bool {
        self.kind.is_supported_on_current_target()
    }

    /// Terminal family selected for this built-in host decision, when known.
    #[must_use]
    pub fn terminal_family(&self) -> Option<TerminalFamily> {
        self.capabilities().map(|capabilities| capabilities.family)
    }

    #[must_use]
    pub fn ansi_terminal(terminal: TerminalDetection) -> Self {
        Self {
            kind: AutoHostKind::AnsiTerminal,
            terminal: Some(terminal),
        }
    }

    #[must_use]
    pub fn windows_virtual_terminal(terminal: TerminalDetection) -> Self {
        Self {
            kind: AutoHostKind::WindowsVirtualTerminal,
            terminal: Some(terminal_for_windows_virtual_terminal_host(terminal)),
        }
    }

    #[must_use]
    pub fn windows_virtual_terminal_from_environment() -> Self {
        Self::windows_virtual_terminal(TerminalDetection::from_environment_for_family(
            TerminalFamily::WindowsVirtualTerminal,
        ))
    }

    #[must_use]
    pub const fn windows_native_console() -> Self {
        Self {
            kind: AutoHostKind::WindowsNativeConsole,
            terminal: None,
        }
    }

    #[must_use]
    pub const fn unsupported() -> Self {
        Self {
            kind: AutoHostKind::Unsupported,
            terminal: None,
        }
    }

    /// Capabilities selected for this built-in host decision, when available.
    ///
    /// Native console hosts do not have terminal-environment details, but they
    /// still have a backend capability shape. Unsupported hosts return `None`.
    #[must_use]
    pub fn capabilities(&self) -> Option<TerminalCapabilities> {
        match self.kind {
            AutoHostKind::AnsiTerminal => {
                self.terminal.as_ref().map(|terminal| terminal.capabilities)
            }
            AutoHostKind::WindowsVirtualTerminal => self.terminal.as_ref().map_or_else(
                || Some(TerminalCapabilities::windows_virtual_terminal()),
                |terminal| Some(terminal.capabilities),
            ),
            AutoHostKind::WindowsNativeConsole => {
                Some(TerminalCapabilities::windows_native_console())
            }
            AutoHostKind::Unsupported => None,
        }
    }

    /// Terminal-control profile selected for this built-in host, when available.
    #[must_use]
    pub fn control_profile(&self) -> Option<TerminalControlProfile> {
        self.capabilities()
            .map(TerminalControlProfile::from_capabilities)
    }

    /// Default session controls this built-in host can emit, when available.
    #[must_use]
    pub fn session_plan(&self) -> Option<TerminalSessionPlan> {
        self.capabilities()
            .map(TerminalSessionPlan::from_capabilities)
    }

    #[must_use]
    pub fn autodetect() -> Self {
        #[cfg(unix)]
        {
            Self::ansi_terminal(TerminalDetection::from_environment())
        }

        #[cfg(windows)]
        {
            windows::autodetect_host()
        }

        #[cfg(not(any(unix, windows)))]
        {
            Self::unsupported()
        }
    }
}

fn terminal_for_windows_virtual_terminal_host(
    mut terminal: TerminalDetection,
) -> TerminalDetection {
    match terminal.kind {
        TerminalDetectionKind::WindowsVirtualTerminal => {}
        TerminalDetectionKind::XtermLike => {
            terminal.kind = TerminalDetectionKind::WindowsVirtualTerminal;
            terminal.capabilities.family = TerminalFamily::WindowsVirtualTerminal;
        }
        TerminalDetectionKind::ForcedProfile(TerminalProfile::XtermLike) => {
            terminal.capabilities.family = TerminalFamily::WindowsVirtualTerminal;
        }
        TerminalDetectionKind::MissingTerm
        | TerminalDetectionKind::Dumb
        | TerminalDetectionKind::LinuxConsole
        | TerminalDetectionKind::FreeBsdConsole
        | TerminalDetectionKind::BasicAnsi
        | TerminalDetectionKind::ForcedProfile(_) => {}
    }
    terminal
}

/// Platform-neutral built-in host selected for the current target.
///
/// This is the app-facing automatic driver. Application startup code should be
/// able to call `Application::run()` or use `AutoHostDriver::autodetect()`
/// without branching on Unix vs. Windows. Platform-specific drivers remain
/// available underneath for tests, diagnostics, and explicit fallback modes.
#[derive(Debug)]
pub enum AutoHostDriver {
    #[cfg(unix)]
    AnsiTerminal(Box<AnsiTerminalDriver>),
    #[cfg(windows)]
    WindowsNativeConsole(Box<WindowsNativeConsoleDriver>),
    #[cfg(windows)]
    WindowsVirtualTerminal(Box<AnsiTerminalDriver>),
    Unsupported,
}

impl AutoHostDriver {
    #[must_use]
    pub fn autodetect() -> Self {
        Self::autodetect_with_options(TerminalSessionOptions::default())
    }

    /// Builds the built-in platform host from autodetection and session options.
    #[must_use]
    pub fn autodetect_with_options(options: TerminalSessionOptions) -> Self {
        Self::from_detection_and_options(AutoHostDetection::autodetect(), options)
    }

    #[must_use]
    pub fn detection() -> AutoHostDetection {
        AutoHostDetection::autodetect()
    }

    /// Platform-level host kind represented by this constructed driver.
    #[must_use]
    pub const fn kind(&self) -> AutoHostKind {
        match self {
            #[cfg(unix)]
            Self::AnsiTerminal(_) => AutoHostKind::AnsiTerminal,
            #[cfg(windows)]
            Self::WindowsNativeConsole(_) => AutoHostKind::WindowsNativeConsole,
            #[cfg(windows)]
            Self::WindowsVirtualTerminal(_) => AutoHostKind::WindowsVirtualTerminal,
            Self::Unsupported => AutoHostKind::Unsupported,
        }
    }

    /// Whether this constructed driver can split into usable input/output drivers.
    #[must_use]
    pub const fn is_supported(&self) -> bool {
        !matches!(self, Self::Unsupported)
    }

    /// Capabilities selected for this constructed built-in host, when available.
    #[must_use]
    pub fn capabilities(&self) -> Option<TerminalCapabilities> {
        match self {
            #[cfg(unix)]
            Self::AnsiTerminal(driver) => Some(driver.input().capabilities()),
            #[cfg(windows)]
            Self::WindowsNativeConsole(_) => Some(TerminalCapabilities::windows_native_console()),
            #[cfg(windows)]
            Self::WindowsVirtualTerminal(driver) => Some(driver.input().capabilities()),
            Self::Unsupported => None,
        }
    }

    /// Session options stored by this constructed built-in host, when available.
    #[must_use]
    pub fn options(&self) -> Option<TerminalSessionOptions> {
        match self {
            #[cfg(unix)]
            Self::AnsiTerminal(driver) => Some(driver.input().options()),
            #[cfg(windows)]
            Self::WindowsNativeConsole(driver) => Some(driver.input().options()),
            #[cfg(windows)]
            Self::WindowsVirtualTerminal(driver) => Some(driver.input().options()),
            Self::Unsupported => None,
        }
    }

    /// Terminal family selected for this constructed built-in host, when known.
    #[must_use]
    pub fn terminal_family(&self) -> Option<TerminalFamily> {
        self.capabilities().map(|capabilities| capabilities.family)
    }

    /// Terminal-control profile selected for this constructed built-in host.
    #[must_use]
    pub fn control_profile(&self) -> Option<TerminalControlProfile> {
        self.capabilities()
            .map(TerminalControlProfile::from_capabilities)
    }

    /// Default session controls this constructed built-in host can emit.
    #[must_use]
    pub fn session_plan(&self) -> Option<TerminalSessionPlan> {
        self.capabilities()
            .zip(self.options())
            .map(|(capabilities, options)| {
                TerminalSessionPlan::from_capabilities_and_options(capabilities, options)
            })
    }

    /// Builds the selected built-in host, reporting unsupported choices.
    ///
    /// This is useful for diagnostics and explicit host setup paths that want
    /// to fail before entering an application loop. [`Self::from_detection`]
    /// preserves the older sentinel behavior by returning
    /// [`Self::Unsupported`] for these same cases.
    pub fn try_from_detection(detection: AutoHostDetection) -> io::Result<Self> {
        Self::try_from_detection_and_options(detection, TerminalSessionOptions::default())
    }

    /// Builds the selected built-in host with session options, reporting unsupported choices.
    pub fn try_from_detection_and_options(
        detection: AutoHostDetection,
        options: TerminalSessionOptions,
    ) -> io::Result<Self> {
        try_auto_host_driver_from_detection_and_options(detection, options)
    }

    #[must_use]
    pub fn from_detection(detection: AutoHostDetection) -> Self {
        Self::from_detection_and_options(detection, TerminalSessionOptions::default())
    }

    /// Builds the selected built-in host with session options.
    ///
    /// Unsupported choices preserve the sentinel behavior of [`Self::from_detection`].
    #[must_use]
    pub fn from_detection_and_options(
        detection: AutoHostDetection,
        options: TerminalSessionOptions,
    ) -> Self {
        match Self::try_from_detection_and_options(detection, options) {
            Ok(driver) => driver,
            Err(_) => Self::Unsupported,
        }
    }
}

#[cfg(unix)]
fn try_auto_host_driver_from_detection_and_options(
    detection: AutoHostDetection,
    options: TerminalSessionOptions,
) -> io::Result<AutoHostDriver> {
    if detection.kind != AutoHostKind::AnsiTerminal {
        return Err(unsupported_auto_host_detection_error(detection.kind));
    }

    let driver = detection.terminal.map_or_else(
        || AnsiTerminalDriver::with_options(options),
        |terminal| AnsiTerminalDriver::from_detection_and_options(terminal, options),
    );
    Ok(AutoHostDriver::AnsiTerminal(Box::new(driver)))
}

#[cfg(windows)]
fn try_auto_host_driver_from_detection_and_options(
    detection: AutoHostDetection,
    options: TerminalSessionOptions,
) -> io::Result<AutoHostDriver> {
    match detection.kind {
        AutoHostKind::WindowsNativeConsole => Ok(AutoHostDriver::WindowsNativeConsole(Box::new(
            WindowsNativeConsoleDriver::with_options(options),
        ))),
        AutoHostKind::WindowsVirtualTerminal => {
            let capabilities = detection.terminal.map_or_else(
                || {
                    TerminalDetection::from_environment_for_family(
                        TerminalFamily::WindowsVirtualTerminal,
                    )
                    .capabilities
                },
                |terminal| terminal.capabilities,
            );
            Ok(AutoHostDriver::WindowsVirtualTerminal(Box::new(
                AnsiTerminalDriver::with_capabilities_and_options(capabilities, options),
            )))
        }
        AutoHostKind::AnsiTerminal | AutoHostKind::Unsupported => {
            Err(unsupported_auto_host_detection_error(detection.kind))
        }
    }
}

#[cfg(not(any(unix, windows)))]
fn try_auto_host_driver_from_detection_and_options(
    detection: AutoHostDetection,
    _options: TerminalSessionOptions,
) -> io::Result<AutoHostDriver> {
    Err(unsupported_auto_host_detection_error(detection.kind))
}

fn unsupported_auto_host_detection_error(kind: AutoHostKind) -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        format!("auto host detection {kind:?} is not supported on this target"),
    )
}

impl TryFrom<AutoHostDetection> for AutoHostDriver {
    type Error = io::Error;

    fn try_from(detection: AutoHostDetection) -> Result<Self, Self::Error> {
        Self::try_from_detection(detection)
    }
}

impl Default for AutoHostDriver {
    fn default() -> Self {
        Self::autodetect()
    }
}

impl HostDriver for AutoHostDriver {
    fn split(&mut self) -> (&mut dyn InputDriver, &mut dyn OutputDriver) {
        match self {
            #[cfg(unix)]
            Self::AnsiTerminal(driver) => driver.split(),
            #[cfg(windows)]
            Self::WindowsNativeConsole(driver) => driver.split(),
            #[cfg(windows)]
            Self::WindowsVirtualTerminal(driver) => driver.split(),
            Self::Unsupported => panic!("no built-in host driver is available for this target"),
        }
    }

    fn try_split(&mut self) -> io::Result<(&mut dyn InputDriver, &mut dyn OutputDriver)> {
        match self {
            #[cfg(unix)]
            Self::AnsiTerminal(driver) => Ok(driver.split()),
            #[cfg(windows)]
            Self::WindowsNativeConsole(driver) => Ok(driver.split()),
            #[cfg(windows)]
            Self::WindowsVirtualTerminal(driver) => Ok(driver.split()),
            Self::Unsupported => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "no built-in host driver is available for this target",
            )),
        }
    }
}

/// In-memory input driver for tests, demos, and non-terminal hosts.
///
/// This driver simply replays a queue of already-normalized framework events.
/// It is useful both as a fake driver in tests and as a tiny reference
/// implementation for alternate host integrations.
#[derive(Debug, Default, Clone)]
pub struct MemoryInputDriver {
    events: VecDeque<Event>,
    enter_count: usize,
    exit_count: usize,
}

impl MemoryInputDriver {
    #[must_use]
    pub fn new(events: impl Into<VecDeque<Event>>) -> Self {
        Self {
            events: events.into(),
            enter_count: 0,
            exit_count: 0,
        }
    }

    pub fn push_event(&mut self, event: Event) {
        self.events.push_back(event);
    }

    pub fn push_events(&mut self, events: impl IntoIterator<Item = Event>) {
        self.events.extend(events);
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    #[must_use]
    pub const fn enter_count(&self) -> usize {
        self.enter_count
    }

    #[must_use]
    pub const fn exit_count(&self) -> usize {
        self.exit_count
    }
}

impl InputDriver for MemoryInputDriver {
    fn enter(&mut self) -> io::Result<()> {
        self.enter_count += 1;
        Ok(())
    }

    fn exit(&mut self) -> io::Result<()> {
        self.exit_count += 1;
        Ok(())
    }

    fn read_event(&mut self) -> io::Result<Event> {
        self.events.pop_front().ok_or_else(|| {
            io::Error::new(io::ErrorKind::UnexpectedEof, "memory input queue is empty")
        })
    }

    fn read_event_timeout(&mut self, _timeout: Duration) -> io::Result<Option<Event>> {
        Ok(self.events.pop_front())
    }
}

/// In-memory output driver for tests, demos, and non-terminal hosts.
///
/// The driver remembers the last rendered retained surface and cursor
/// position, which makes it a convenient fake renderer for application tests
/// and a minimal host implementation for experimentation.
#[derive(Debug, Default, Clone)]
pub struct MemoryOutputDriver {
    size: Size,
    last_surface: Option<Surface>,
    last_cursor: Option<Point>,
    software_mouse_cursor: bool,
    render_count: usize,
    finish_count: usize,
    enter_count: usize,
    exit_count: usize,
}

impl MemoryOutputDriver {
    #[must_use]
    pub const fn new(size: Size) -> Self {
        Self {
            size,
            last_surface: None,
            last_cursor: None,
            software_mouse_cursor: false,
            render_count: 0,
            finish_count: 0,
            enter_count: 0,
            exit_count: 0,
        }
    }

    pub fn set_size(&mut self, size: Size) {
        self.size = size;
    }

    pub fn set_software_mouse_cursor(&mut self, enabled: bool) {
        self.software_mouse_cursor = enabled;
    }

    #[must_use]
    pub const fn size_hint(&self) -> Size {
        self.size
    }

    #[must_use]
    pub const fn render_count(&self) -> usize {
        self.render_count
    }

    #[must_use]
    pub const fn finish_count(&self) -> usize {
        self.finish_count
    }

    #[must_use]
    pub const fn enter_count(&self) -> usize {
        self.enter_count
    }

    #[must_use]
    pub const fn exit_count(&self) -> usize {
        self.exit_count
    }

    #[must_use]
    pub const fn cursor_position(&self) -> Option<Point> {
        self.last_cursor
    }

    #[must_use]
    pub const fn surface(&self) -> Option<&Surface> {
        self.last_surface.as_ref()
    }
}

impl OutputDriver for MemoryOutputDriver {
    fn enter(&mut self) -> io::Result<()> {
        self.enter_count += 1;
        Ok(())
    }

    fn exit(&mut self) -> io::Result<()> {
        self.exit_count += 1;
        Ok(())
    }

    fn finish_session(&mut self) -> io::Result<()> {
        self.finish_count += 1;
        Ok(())
    }

    fn invalidate_render_cache(&mut self) {
        self.last_surface = None;
        self.last_cursor = None;
    }

    fn size(&mut self) -> io::Result<Size> {
        Ok(self.size)
    }

    fn uses_software_mouse_cursor(&self) -> bool {
        self.software_mouse_cursor
    }

    fn render(&mut self, surface: &Surface, cursor_position: Option<Point>) -> io::Result<()> {
        self.render_count += 1;
        self.last_surface = Some(surface.clone());
        self.last_cursor = cursor_position;
        Ok(())
    }
}

/// Built-in ANSI/VT input driver.
///
/// This driver decodes terminal escape sequences into the stable runtime event
/// model. It is the default interactive input path for standard terminals, but
/// it is only one possible implementation of [`InputDriver`].
#[derive(Debug)]
pub struct AnsiInputDriver {
    backend: AnsiBackend,
    platform: AnsiInputPlatformState,
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
}

impl AnsiInputDriver {
    #[must_use]
    pub fn new() -> Self {
        Self::from_detection(TerminalDetection::from_environment())
    }

    #[must_use]
    pub fn from_detection(detection: TerminalDetection) -> Self {
        Self::from_detection_and_options(detection, TerminalSessionOptions::default())
    }

    #[must_use]
    pub fn from_detection_and_options(
        detection: TerminalDetection,
        options: TerminalSessionOptions,
    ) -> Self {
        Self::with_capabilities_and_options(detection.capabilities, options)
    }

    #[must_use]
    pub fn with_capabilities(capabilities: TerminalCapabilities) -> Self {
        Self::with_capabilities_and_options(capabilities, TerminalSessionOptions::default())
    }

    #[must_use]
    pub fn with_options(options: TerminalSessionOptions) -> Self {
        Self::with_capabilities_and_options(TerminalCapabilities::from_environment(), options)
    }

    #[must_use]
    pub fn with_capabilities_and_options(
        capabilities: TerminalCapabilities,
        options: TerminalSessionOptions,
    ) -> Self {
        Self {
            backend: AnsiBackend::with_capabilities(capabilities),
            platform: Default::default(),
            capabilities,
            options,
        }
    }

    #[must_use]
    pub const fn capabilities(&self) -> TerminalCapabilities {
        self.capabilities
    }

    #[must_use]
    pub const fn options(&self) -> TerminalSessionOptions {
        self.options
    }

    pub fn set_capabilities(&mut self, capabilities: TerminalCapabilities) {
        self.capabilities = capabilities;
        self.backend.set_capabilities(capabilities);
    }

    pub fn set_options(&mut self, options: TerminalSessionOptions) {
        self.options = options;
    }
}

impl Default for AnsiInputDriver {
    fn default() -> Self {
        Self::new()
    }
}

/// Built-in ANSI/VT output driver.
///
/// This driver repaints the retained FV surface using ANSI escape sequences
/// and keeps enough frame state to avoid the flicker of full-screen redraws.
#[derive(Debug)]
pub struct AnsiOutputDriver {
    backend: AnsiBackend,
    platform: AnsiOutputPlatformState,
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
}

impl Default for AnsiOutputDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl AnsiOutputDriver {
    #[must_use]
    pub fn new() -> Self {
        Self::from_detection(TerminalDetection::from_environment())
    }

    #[must_use]
    pub fn from_detection(detection: TerminalDetection) -> Self {
        Self::from_detection_and_options(detection, TerminalSessionOptions::default())
    }

    #[must_use]
    pub fn from_detection_and_options(
        detection: TerminalDetection,
        options: TerminalSessionOptions,
    ) -> Self {
        Self::with_capabilities_and_options(detection.capabilities, options)
    }

    #[must_use]
    pub fn with_capabilities(capabilities: TerminalCapabilities) -> Self {
        Self::with_capabilities_and_options(capabilities, TerminalSessionOptions::default())
    }

    #[must_use]
    pub fn with_options(options: TerminalSessionOptions) -> Self {
        Self::with_capabilities_and_options(TerminalCapabilities::from_environment(), options)
    }

    #[must_use]
    pub fn with_capabilities_and_options(
        capabilities: TerminalCapabilities,
        options: TerminalSessionOptions,
    ) -> Self {
        Self {
            backend: AnsiBackend::with_capabilities(capabilities),
            platform: Default::default(),
            capabilities,
            options,
        }
    }

    #[must_use]
    pub const fn capabilities(&self) -> TerminalCapabilities {
        self.capabilities
    }

    #[must_use]
    pub const fn options(&self) -> TerminalSessionOptions {
        self.options
    }

    pub fn set_capabilities(&mut self, capabilities: TerminalCapabilities) {
        self.capabilities = capabilities;
        self.backend.set_capabilities(capabilities);
    }

    pub fn set_options(&mut self, options: TerminalSessionOptions) {
        self.options = options;
    }
}

/// Native Windows console input driver.
#[cfg(windows)]
#[derive(Debug, Default)]
pub struct WindowsInputDriver {
    session: WindowsInputSession,
}

#[cfg(windows)]
impl WindowsInputDriver {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_options(options: TerminalSessionOptions) -> Self {
        Self {
            session: WindowsInputSession::with_options(options),
        }
    }

    #[must_use]
    pub const fn options(&self) -> TerminalSessionOptions {
        self.session.options()
    }
}

#[cfg(windows)]
impl InputDriver for WindowsInputDriver {
    fn enter(&mut self) -> io::Result<()> {
        self.session.enter()
    }

    fn exit(&mut self) -> io::Result<()> {
        self.session.exit();
        Ok(())
    }

    fn read_event(&mut self) -> io::Result<Event> {
        self.session.read_event()
    }

    fn read_event_timeout(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        self.session.read_event_timeout(timeout)
    }
}

/// Native Windows console output driver.
#[cfg(windows)]
#[derive(Debug, Default)]
pub struct WindowsOutputDriver {
    session: WindowsOutputSession,
}

#[cfg(windows)]
impl WindowsOutputDriver {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_options(options: TerminalSessionOptions) -> Self {
        Self {
            session: WindowsOutputSession::with_options(options),
        }
    }

    #[must_use]
    pub const fn options(&self) -> TerminalSessionOptions {
        self.session.options()
    }
}

#[cfg(windows)]
impl OutputDriver for WindowsOutputDriver {
    fn enter(&mut self) -> io::Result<()> {
        self.session.enter()
    }

    fn exit(&mut self) -> io::Result<()> {
        self.session.exit();
        Ok(())
    }

    fn finish_session(&mut self) -> io::Result<()> {
        self.session.finish_session()
    }

    fn invalidate_render_cache(&mut self) {
        self.session.invalidate_render_cache();
    }

    fn size(&mut self) -> io::Result<Size> {
        self.session.size()
    }

    fn render(&mut self, surface: &Surface, cursor_position: Option<Point>) -> io::Result<()> {
        self.session.render(surface, cursor_position)
    }
}

/// Shared ANSI/VT implementation details used by the built-in drivers.
///
/// Input and output are exposed publicly as separate drivers, but they still
/// reuse the same low-level decoding and rendering helpers here.
#[derive(Debug, Default)]
#[cfg_attr(windows, allow(dead_code))]
pub(crate) struct AnsiBackend {
    last_style: Option<Style>,
    last_surface: Option<Surface>,
    last_cursor_position: Option<Point>,
    last_render_metrics: RenderMetrics,
    total_render_metrics: RenderMetrics,
    pending_input: VecDeque<u8>,
    pending_events: VecDeque<TerminalEvent>,
    freebsd_console_input: freebsd_console::FreeBsdConsoleInputState,
    #[cfg(target_os = "linux")]
    linux_console_input: linux_console::LinuxConsoleInputState,
    #[cfg(target_os = "linux")]
    linux_console_function_keymap: Option<Option<linux_console::LinuxConsoleFunctionKeyMap>>,
    last_known_size: Option<Size>,
    capabilities: TerminalCapabilities,
}

/// Lightweight renderer counters used to guide future optimization work.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RenderMetrics {
    pub bytes_written: usize,
    pub full_repaints: usize,
    pub row_repaints: usize,
    pub cell_updates: usize,
    pub cursor_moves: usize,
    pub style_writes: usize,
    pub glyph_writes: usize,
}

impl RenderMetrics {
    fn add_assign(&mut self, other: Self) {
        self.bytes_written += other.bytes_written;
        self.full_repaints += other.full_repaints;
        self.row_repaints += other.row_repaints;
        self.cell_updates += other.cell_updates;
        self.cursor_moves += other.cursor_moves;
        self.style_writes += other.style_writes;
        self.glyph_writes += other.glyph_writes;
    }
}

impl AnsiBackend {
    #[cfg(test)]
    #[must_use]
    pub fn new() -> Self {
        Self::with_capabilities(TerminalCapabilities::default())
    }

    #[must_use]
    pub fn with_capabilities(capabilities: TerminalCapabilities) -> Self {
        Self {
            last_style: None,
            last_surface: None,
            last_cursor_position: None,
            last_render_metrics: RenderMetrics::default(),
            total_render_metrics: RenderMetrics::default(),
            pending_input: VecDeque::new(),
            pending_events: VecDeque::new(),
            freebsd_console_input: freebsd_console::FreeBsdConsoleInputState::default(),
            #[cfg(target_os = "linux")]
            linux_console_input: linux_console::LinuxConsoleInputState::default(),
            #[cfg(target_os = "linux")]
            linux_console_function_keymap: None,
            last_known_size: None,
            capabilities,
        }
    }

    #[cfg(test)]
    #[must_use]
    pub(crate) const fn last_render_metrics(&self) -> RenderMetrics {
        self.last_render_metrics
    }

    #[cfg(test)]
    #[must_use]
    pub(crate) const fn total_render_metrics(&self) -> RenderMetrics {
        self.total_render_metrics
    }

    fn invalidate_render_cache(&mut self) {
        self.last_style = None;
        self.last_surface = None;
        self.last_cursor_position = None;
    }

    fn set_capabilities(&mut self, capabilities: TerminalCapabilities) {
        self.capabilities = capabilities;
        #[cfg(target_os = "linux")]
        {
            self.linux_console_function_keymap = None;
        }
    }

    fn reset_freebsd_console_input(&mut self) {
        self.freebsd_console_input.reset();
    }

    #[cfg(target_os = "linux")]
    fn reset_linux_console_input(&mut self) {
        self.linux_console_input.reset();
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn trace_enabled() -> bool {
    env::var_os("FVISION_TRACE_INPUT").is_some()
}

#[cfg_attr(windows, allow(dead_code))]
fn trace_path() -> String {
    env::var("FVISION_TRACE_INPUT_FILE")
        .unwrap_or_else(|_| "/tmp/fvision_input_trace.log".to_string())
}

#[cfg_attr(windows, allow(dead_code))]
fn write_trace_line(line: &str) {
    if !trace_enabled() {
        return;
    }

    let path = trace_path();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis())
            .unwrap_or(0);
        let _ = writeln!(file, "[{timestamp_ms}] {line}");
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn trace_terminal_event(event: &TerminalEvent, source: &str) {
    write_trace_line(&format!("[fvision:{source}] {event:?}"));
}

#[cfg_attr(windows, allow(dead_code))]
fn trace_bytes(source: &str, bytes: &[u8], event: &TerminalEvent) {
    write_trace_line(&format!(
        "[fvision:{source}] bytes={bytes:?} event={event:?}"
    ));
}

#[cfg_attr(windows, allow(dead_code))]
fn trace_raw_byte(source: &str, byte: u8) {
    write_trace_line(&format!("[fvision:{source}] raw-byte={byte}"));
}

#[cfg_attr(any(windows, not(target_os = "linux")), allow(dead_code))]
fn trace_message(source: &str, message: &str) {
    write_trace_line(&format!("[fvision:{source}] {message}"));
}

#[cfg(not(any(unix, windows)))]
impl InputDriver for AnsiInputDriver {
    fn enter(&mut self) -> io::Result<()> {
        let _ = &self.platform;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "interactive ANSI input is only implemented for unix-like terminals so far",
        ))
    }

    fn read_event(&mut self) -> io::Result<Event> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "interactive ANSI input is only implemented for unix-like terminals so far",
        ))
    }
}

#[cfg(not(any(unix, windows)))]
impl OutputDriver for AnsiOutputDriver {
    fn size(&mut self) -> io::Result<Size> {
        let _ = &self.platform;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "ANSI output driver sizing is only implemented for unix-like terminals so far",
        ))
    }

    fn invalidate_render_cache(&mut self) {
        self.backend.invalidate_render_cache();
    }

    fn render(&mut self, surface: &Surface, cursor_position: Option<Point>) -> io::Result<()> {
        let stdout = io::stdout();
        let handle = stdout.lock();
        let mut handle = io::BufWriter::new(handle);
        self.backend
            .render_to(&mut handle, surface, cursor_position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Cell, Size};
    use std::io::{self, Write};
    use std::time::Duration;

    struct FailAfter {
        remaining_bytes: usize,
    }

    impl Write for FailAfter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.remaining_bytes == 0 {
                return Err(io::Error::other("intentional test writer failure"));
            }

            let written = buf.len().min(self.remaining_bytes);
            self.remaining_bytes -= written;
            Ok(written)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn render_fixture(
        capabilities: TerminalCapabilities,
        symbol: &str,
        style: Style,
        cursor_position: Option<Point>,
    ) -> String {
        let mut surface = Surface::new(Size::new(1, 1));
        let _ = surface.set(0, 0, Cell::new(symbol, style));

        let mut backend = AnsiBackend::with_capabilities(capabilities);
        let mut output = Vec::new();
        backend
            .render_to(&mut output, &surface, cursor_position)
            .unwrap();
        String::from_utf8(output).unwrap()
    }

    #[cfg(unix)]
    fn read_backend_event(backend: &mut AnsiBackend) -> TerminalEvent {
        match backend
            .read_terminal_event_from_stdin(None, false, None)
            .unwrap()
        {
            unix::TerminalInputRead::Event(event) => event,
            unix::TerminalInputRead::Timeout => panic!("backend read should not time out"),
            unix::TerminalInputRead::ExternalInput => {
                panic!("backend read should not report external input without a file descriptor")
            }
        }
    }

    fn draw_ascii_dialog_block(surface: &mut Surface, origin: Point, size: Size, style: Style) {
        let left = origin.x;
        let top = origin.y;
        let right = left + size.width as i32 - 1;
        let bottom = top + size.height as i32 - 1;

        for y in top..=bottom {
            for x in left..=right {
                let symbol = if y == top || y == bottom {
                    if x == left || x == right { "+" } else { "-" }
                } else if x == left || x == right {
                    "|"
                } else {
                    "."
                };
                let _ = surface.set(x as u16, y as u16, Cell::new(symbol, style));
            }
        }
    }

    #[test]
    fn terminal_capabilities_classify_linux_console_conservatively() {
        for term in ["linux", "linux-16color", "linux2.6", "linux3.0"] {
            let capabilities = terminal_capabilities_from_values(term, "", "C");
            assert_eq!(
                capabilities,
                TerminalCapabilities::linux_console(),
                "{term}"
            );
            assert_eq!(capabilities.family, TerminalFamily::LinuxConsole, "{term}");
            assert_eq!(capabilities.color_mode, TerminalColorMode::Ansi16, "{term}");
            assert_eq!(
                capabilities.glyph_mode,
                TerminalGlyphMode::Unicode,
                "{term}"
            );
            assert!(!capabilities.cursor_shape, "{term}");
            assert!(!capabilities.focus_reporting, "{term}");
            assert!(!capabilities.mouse_reporting, "{term}");
            assert!(!capabilities.mouse_drag_reporting, "{term}");
            assert!(!capabilities.mouse_all_motion_reporting, "{term}");
            assert!(!capabilities.sgr_mouse, "{term}");
            assert!(!capabilities.bracketed_paste, "{term}");
            assert!(!capabilities.alternate_screen, "{term}");
            assert!(!capabilities.autowrap_control, "{term}");
            assert!(capabilities.cursor_visibility, "{term}");
        }
    }

    #[test]
    fn terminal_capabilities_do_not_treat_partial_linux_prefixes_as_console() {
        for term in ["linuxish", "linuxconsole", "linux_terminal"] {
            let detection = TerminalDetection::from_values(term, "", "C");

            assert_eq!(detection.kind, TerminalDetectionKind::BasicAnsi, "{term}");
            assert_eq!(
                detection.capabilities.family,
                TerminalFamily::Unknown,
                "{term}"
            );
            assert!(!detection.capabilities.mouse_reporting, "{term}");
            assert!(!detection.capabilities.focus_reporting, "{term}");
            assert!(!detection.capabilities.bracketed_paste, "{term}");
        }
    }

    #[test]
    fn terminal_detection_records_linux_console_reason() {
        let detection = TerminalDetection::from_values("linux", "", "C");

        assert_eq!(detection.term, "linux");
        assert_eq!(detection.kind, TerminalDetectionKind::LinuxConsole);
        assert_eq!(detection.capabilities.family, TerminalFamily::LinuxConsole);
        assert!(detection.is_platform_console());
        assert!(!detection.is_xterm_compatible());
        assert!(!detection.is_forced_profile());
        assert!(detection.uses_escape_sequences());
        assert_eq!(
            detection.capabilities.glyph_mode,
            TerminalGlyphMode::Unicode
        );
    }

    #[test]
    fn terminal_detection_classifies_trimmed_term_but_preserves_raw_value() {
        let detection = TerminalDetection::from_values(" linux2.6 ", "", "C");

        assert_eq!(detection.term, " linux2.6 ");
        assert_eq!(detection.kind, TerminalDetectionKind::LinuxConsole);
        assert_eq!(detection.capabilities.family, TerminalFamily::LinuxConsole);
    }

    #[test]
    fn terminal_capabilities_classify_freebsd_console_conservatively() {
        for term in [
            "cons",
            "cons25",
            "cons25w",
            "cons25-m",
            "freebsd",
            "freebsd-vt",
        ] {
            let capabilities = terminal_capabilities_from_values(term, "", "C");
            assert_eq!(
                capabilities,
                TerminalCapabilities::freebsd_console(),
                "{term}"
            );
            assert_eq!(
                capabilities.family,
                TerminalFamily::FreeBsdConsole,
                "{term}"
            );
            assert_eq!(capabilities.color_mode, TerminalColorMode::Ansi16, "{term}");
            assert_eq!(
                capabilities.glyph_mode,
                TerminalGlyphMode::AlternateCharacterSet,
                "{term}"
            );
            assert!(!capabilities.cursor_shape, "{term}");
            assert!(!capabilities.focus_reporting, "{term}");
            assert!(!capabilities.mouse_reporting, "{term}");
            assert!(!capabilities.sgr_mouse, "{term}");
            assert!(!capabilities.bracketed_paste, "{term}");
            assert!(!capabilities.alternate_screen, "{term}");
            assert!(!capabilities.autowrap_control, "{term}");
            assert!(!capabilities.cursor_visibility, "{term}");
        }
    }

    #[test]
    fn terminal_capabilities_do_not_treat_partial_freebsd_console_prefixes_as_console() {
        for term in ["console", "conservative-terminal", "freebsdish"] {
            let detection = TerminalDetection::from_values(term, "", "C");

            assert_eq!(detection.kind, TerminalDetectionKind::BasicAnsi, "{term}");
            assert_eq!(
                detection.capabilities.family,
                TerminalFamily::Unknown,
                "{term}"
            );
            assert!(!detection.capabilities.mouse_reporting, "{term}");
            assert!(!detection.capabilities.focus_reporting, "{term}");
            assert!(!detection.capabilities.bracketed_paste, "{term}");
        }
    }

    #[test]
    fn terminal_capabilities_classify_dumb_and_missing_terms_conservatively() {
        let missing = terminal_capabilities_from_values("", "", "en_US.UTF-8");
        assert_eq!(missing.family, TerminalFamily::Unknown);
        assert_eq!(missing.color_mode, TerminalColorMode::Ansi16);
        assert_eq!(missing.glyph_mode, TerminalGlyphMode::Unicode);
        assert!(!missing.cursor_shape);
        assert!(!missing.focus_reporting);
        assert!(!missing.mouse_reporting);
        assert!(!missing.bracketed_paste);
        assert!(!missing.autowrap_control);
        assert!(!missing.cursor_visibility);

        let dumb = terminal_capabilities_from_values("dumb", "truecolor", "en_US.UTF-8");
        assert_eq!(dumb.family, TerminalFamily::Unknown);
        assert_eq!(dumb.color_mode, TerminalColorMode::Monochrome);
        assert_eq!(dumb.glyph_mode, TerminalGlyphMode::Unicode);
        assert!(!dumb.cursor_shape);
        assert!(!dumb.focus_reporting);
        assert!(!dumb.mouse_reporting);
        assert!(!dumb.bracketed_paste);
        assert!(!dumb.autowrap_control);
        assert!(!dumb.cursor_visibility);
    }

    #[test]
    fn terminal_detection_records_dumb_reason_and_monochrome_capability() {
        let detection = TerminalDetection::from_values("dumb", "truecolor", "en_US.UTF-8");

        assert_eq!(detection.kind, TerminalDetectionKind::Dumb);
        assert!(!detection.is_platform_console());
        assert!(!detection.is_xterm_compatible());
        assert!(!detection.is_forced_profile());
        assert!(detection.uses_escape_sequences());
        assert_eq!(
            detection.capabilities.color_mode,
            TerminalColorMode::Monochrome
        );
        assert!(!detection.capabilities.mouse_reporting);
        assert!(!detection.capabilities.bracketed_paste);
    }

    #[test]
    fn terminal_profile_names_accept_common_override_spellings() {
        for (raw, profile) in [
            ("xterm-like", TerminalProfile::XtermLike),
            ("xterm-256color", TerminalProfile::XtermLike),
            ("xterm_256color", TerminalProfile::XtermLike),
            ("rxvt-unicode-256color", TerminalProfile::XtermLike),
            ("rxvt unicode 256color", TerminalProfile::XtermLike),
            ("screen-256color", TerminalProfile::XtermLike),
            ("tmux-256color", TerminalProfile::XtermLike),
            ("Eterm", TerminalProfile::XtermLike),
            ("gnome-256color", TerminalProfile::XtermLike),
            ("st-256color", TerminalProfile::XtermLike),
            ("vte-256color", TerminalProfile::XtermLike),
            ("alacritty", TerminalProfile::XtermLike),
            ("xterm-kitty", TerminalProfile::XtermLike),
            ("wezterm", TerminalProfile::XtermLike),
            ("basic_ansi", TerminalProfile::Vt100),
            ("ansi", TerminalProfile::Vt100),
            ("pcansi", TerminalProfile::Vt100),
            ("vt220", TerminalProfile::Vt100),
            ("wyse", TerminalProfile::Vt100),
            ("linux console", TerminalProfile::LinuxConsole),
            ("linux-16color", TerminalProfile::LinuxConsole),
            ("linux2.6", TerminalProfile::LinuxConsole),
            ("linux3.0", TerminalProfile::LinuxConsole),
            ("linux-vt", TerminalProfile::LinuxConsole),
            ("freebsd console", TerminalProfile::FreeBsdConsole),
            ("freebsd-vt", TerminalProfile::FreeBsdConsole),
            ("cons", TerminalProfile::FreeBsdConsole),
            ("cons25", TerminalProfile::FreeBsdConsole),
            ("cons25-m", TerminalProfile::FreeBsdConsole),
            ("cons25w", TerminalProfile::FreeBsdConsole),
            ("monochrome", TerminalProfile::Dumb),
        ] {
            assert_eq!(TerminalProfile::from_name(raw), Some(profile), "{raw}");
        }

        assert_eq!(TerminalProfile::from_name("linuxish"), None);
        assert_eq!(TerminalProfile::from_name("freebsdish"), None);
        assert_eq!(TerminalProfile::from_name("definitely-not-real"), None);
    }

    #[test]
    fn terminal_detection_covers_pascal_unix_terminal_table_aliases() {
        for term in [
            "eterm",
            "Eterm",
            "eterm-color",
            "gnome",
            "gnome-256color",
            "konsole",
            "rxvt",
            "screen",
            "xterm",
        ] {
            let detection = TerminalDetection::from_values(term, "", "en_US.UTF-8");

            assert_eq!(detection.kind, TerminalDetectionKind::XtermLike, "{term}");
            assert_eq!(
                detection.control_profile(),
                TerminalControlProfile::Xterm,
                "{term}"
            );
            assert_eq!(
                detection.capability_source,
                TerminalCapabilitySourceKind::Heuristic,
                "{term}"
            );
            assert_eq!(
                detection.capabilities.family,
                TerminalFamily::PosixTerminal,
                "{term}"
            );
            assert!(detection.capabilities.mouse_reporting, "{term}");
            assert!(detection.capabilities.bracketed_paste, "{term}");
        }
    }

    #[test]
    fn terminal_detection_keeps_pascal_beos_alias_conservative_for_now() {
        let detection = TerminalDetection::from_values("beterm", "", "en_US.UTF-8");

        assert_eq!(detection.kind, TerminalDetectionKind::BasicAnsi);
        assert_eq!(
            detection.control_profile(),
            TerminalControlProfile::BasicAnsi
        );
        assert_eq!(detection.capabilities.family, TerminalFamily::Unknown);
        assert!(!detection.capabilities.mouse_reporting);
        assert!(!detection.capabilities.bracketed_paste);
    }

    #[test]
    fn terminal_detection_can_force_exact_named_profile() {
        let detection = TerminalDetection::from_values_with_profile_override(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            Some(TerminalProfile::Vt100),
        );

        assert_eq!(
            detection.kind,
            TerminalDetectionKind::ForcedProfile(TerminalProfile::Vt100)
        );
        assert!(detection.is_forced_profile());
        assert_eq!(
            detection.kind.forced_profile(),
            Some(TerminalProfile::Vt100)
        );
        assert!(!detection.is_xterm_compatible());
        assert!(!detection.is_platform_console());
        assert_eq!(
            detection.capability_source,
            TerminalCapabilitySourceKind::ForcedProfile
        );
        assert_eq!(detection.profile_override_raw, None);
        assert_eq!(detection.profile_override, Some(TerminalProfile::Vt100));
        assert_eq!(detection.capabilities, TerminalCapabilities::vt100());
        assert_eq!(detection.capabilities.color_mode, TerminalColorMode::Ansi16);
        assert!(!detection.capabilities.mouse_reporting);
        assert!(!detection.capabilities.focus_reporting);
    }

    #[test]
    fn terminal_detection_records_unrecognized_raw_profile_override() {
        let detection = TerminalDetection::from_values_with_raw_profile_override(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            Some("not-real".to_string()),
        );

        assert_eq!(detection.kind, TerminalDetectionKind::XtermLike);
        assert_eq!(
            detection.capability_source,
            TerminalCapabilitySourceKind::Heuristic
        );
        assert_eq!(detection.profile_override_raw, Some("not-real".to_string()));
        assert_eq!(
            detection.profile_override_status,
            TerminalProfileOverride::Unrecognized {
                raw: "not-real".to_string()
            }
        );
        assert_eq!(detection.profile_override, None);
        assert_eq!(
            detection.capabilities.color_mode,
            TerminalColorMode::TrueColor
        );
        assert!(detection.capabilities.mouse_reporting);
    }

    #[test]
    fn terminal_detection_treats_empty_raw_profile_override_as_unset() {
        for raw in ["", "   "] {
            let detection = TerminalDetection::from_values_with_raw_profile_override(
                "xterm-256color",
                "truecolor",
                "en_US.UTF-8",
                Some(raw.to_string()),
            );

            assert_eq!(detection.kind, TerminalDetectionKind::XtermLike, "{raw:?}");
            assert_eq!(detection.profile_override_raw, None, "{raw:?}");
            assert_eq!(
                detection.profile_override_status,
                TerminalProfileOverride::Unset,
                "{raw:?}"
            );
            assert_eq!(detection.profile_override, None, "{raw:?}");
            assert_eq!(
                detection.capability_source,
                TerminalCapabilitySourceKind::Heuristic,
                "{raw:?}"
            );
        }
    }

    #[test]
    fn terminal_detection_records_recognized_raw_profile_override() {
        let detection = TerminalDetection::from_values_with_raw_profile_override(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            Some("basic_ansi".to_string()),
        );

        assert_eq!(
            detection.kind,
            TerminalDetectionKind::ForcedProfile(TerminalProfile::Vt100)
        );
        assert_eq!(
            detection.profile_override_status,
            TerminalProfileOverride::Recognized {
                raw: Some("basic_ansi".to_string()),
                profile: TerminalProfile::Vt100,
            }
        );
        assert_eq!(
            detection.profile_override_raw,
            Some("basic_ansi".to_string())
        );
        assert_eq!(detection.profile_override, Some(TerminalProfile::Vt100));
        assert_eq!(detection.capabilities, TerminalCapabilities::vt100());
    }

    #[test]
    fn terminal_detection_accepts_term_style_raw_profile_override_aliases() {
        for (raw, profile, capabilities) in [
            (
                "alacritty",
                TerminalProfile::XtermLike,
                TerminalCapabilities::xterm_like(),
            ),
            (
                "pcansi",
                TerminalProfile::Vt100,
                TerminalCapabilities::vt100(),
            ),
            (
                "linux-16color",
                TerminalProfile::LinuxConsole,
                TerminalCapabilities::linux_console(),
            ),
            (
                "linux2.6",
                TerminalProfile::LinuxConsole,
                TerminalCapabilities::linux_console(),
            ),
            (
                "cons25w",
                TerminalProfile::FreeBsdConsole,
                TerminalCapabilities::freebsd_console(),
            ),
            (
                "cons25-m",
                TerminalProfile::FreeBsdConsole,
                TerminalCapabilities::freebsd_console(),
            ),
        ] {
            let detection = TerminalDetection::from_values_with_raw_profile_override(
                "xterm-256color",
                "truecolor",
                "en_US.UTF-8",
                Some(raw.to_string()),
            );

            assert_eq!(
                detection.kind,
                TerminalDetectionKind::ForcedProfile(profile),
                "{raw}"
            );
            assert_eq!(
                detection.profile_override_status,
                TerminalProfileOverride::Recognized {
                    raw: Some(raw.to_string()),
                    profile,
                },
                "{raw}"
            );
            assert_eq!(detection.profile_override, Some(profile), "{raw}");
            assert_eq!(detection.capabilities, capabilities, "{raw}");
            assert_eq!(
                detection.capability_source,
                TerminalCapabilitySourceKind::ForcedProfile,
                "{raw}"
            );
        }
    }

    #[test]
    fn terminal_detection_parses_trimmed_raw_profile_override_but_preserves_raw_value() {
        let detection = TerminalDetection::from_values_with_raw_profile_override(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            Some(" basic ansi ".to_string()),
        );

        assert_eq!(
            detection.kind,
            TerminalDetectionKind::ForcedProfile(TerminalProfile::Vt100)
        );
        assert_eq!(
            detection.profile_override_status,
            TerminalProfileOverride::Recognized {
                raw: Some(" basic ansi ".to_string()),
                profile: TerminalProfile::Vt100,
            }
        );
        assert_eq!(
            detection.profile_override_raw,
            Some(" basic ansi ".to_string())
        );
        assert_eq!(detection.profile_override, Some(TerminalProfile::Vt100));
    }

    #[test]
    fn terminal_detector_preserves_public_constructor_behavior() {
        let detection = super::capabilities::TerminalDetector::new(
            "alacritty",
            "truecolor",
            "en_US.UTF-8",
            TerminalProfileOverride::Unset,
            TerminalFamily::PosixTerminal,
        )
        .detect();

        assert_eq!(
            detection,
            TerminalDetection::from_values("alacritty", "truecolor", "en_US.UTF-8")
        );
    }

    #[test]
    fn terminal_detector_keeps_windows_vt_family_distinct() {
        let detection = super::capabilities::TerminalDetector::new(
            "",
            "truecolor",
            "en_US.UTF-8",
            TerminalProfileOverride::Unset,
            TerminalFamily::WindowsVirtualTerminal,
        )
        .detect();

        assert_eq!(
            detection.kind,
            TerminalDetectionKind::WindowsVirtualTerminal
        );
        assert_eq!(detection.control_profile(), TerminalControlProfile::Xterm);
        assert_eq!(
            detection.capabilities.family,
            TerminalFamily::WindowsVirtualTerminal
        );
    }

    #[test]
    fn terminal_detector_uses_terminfo_evidence_conservatively() {
        let evidence = super::capabilities::TerminfoEvidence::new()
            .with_colors(256)
            .with_acs(true)
            .with_cursor_visibility(true)
            .with_alternate_screen(true)
            .with_autowrap_control(true);
        let detection = super::capabilities::TerminalDetector::new(
            "vt100",
            "truecolor",
            "en_US.UTF-8",
            TerminalProfileOverride::Unset,
            TerminalFamily::PosixTerminal,
        )
        .with_terminfo_evidence(evidence)
        .detect();

        assert_eq!(detection.kind, TerminalDetectionKind::BasicAnsi);
        assert_eq!(
            detection.capability_source,
            TerminalCapabilitySourceKind::Terminfo
        );
        assert!(detection.terminfo_available);
        assert_eq!(detection.capabilities.family, TerminalFamily::Unknown);
        assert_eq!(
            detection.capabilities.color_mode,
            TerminalColorMode::Ansi256
        );
        assert_eq!(
            detection.capabilities.glyph_mode,
            TerminalGlyphMode::Unicode
        );
        assert!(detection.capabilities.cursor_visibility);
        assert!(detection.capabilities.alternate_screen);
        assert!(detection.capabilities.autowrap_control);
        assert!(!detection.capabilities.mouse_reporting);
        assert!(!detection.capabilities.focus_reporting);
        assert!(!detection.capabilities.bracketed_paste);
    }

    #[test]
    fn terminal_detector_preserves_console_glyph_modes_with_terminfo_evidence() {
        let evidence = super::capabilities::TerminfoEvidence::new()
            .with_colors(16)
            .with_acs(true)
            .with_cursor_visibility(true);

        let linux = super::capabilities::TerminalDetector::new(
            "linux-16color",
            "",
            "en_US.UTF-8",
            TerminalProfileOverride::Unset,
            TerminalFamily::PosixTerminal,
        )
        .with_terminfo_evidence(evidence)
        .detect();

        assert_eq!(linux.kind, TerminalDetectionKind::LinuxConsole);
        assert_eq!(
            linux.capability_source,
            TerminalCapabilitySourceKind::Terminfo
        );
        assert!(linux.terminfo_available);
        assert_eq!(linux.capabilities.family, TerminalFamily::LinuxConsole);
        assert_eq!(linux.capabilities.glyph_mode, TerminalGlyphMode::Unicode);
        assert_eq!(linux.capabilities.color_mode, TerminalColorMode::Ansi16);
        assert!(linux.capabilities.cursor_visibility);
        assert!(!linux.capabilities.mouse_reporting);
        assert!(!linux.capabilities.focus_reporting);
        assert!(!linux.capabilities.bracketed_paste);

        let freebsd = super::capabilities::TerminalDetector::new(
            "cons25",
            "",
            "en_US.UTF-8",
            TerminalProfileOverride::Unset,
            TerminalFamily::PosixTerminal,
        )
        .with_terminfo_evidence(evidence)
        .detect();

        assert_eq!(freebsd.kind, TerminalDetectionKind::FreeBsdConsole);
        assert_eq!(
            freebsd.capability_source,
            TerminalCapabilitySourceKind::Terminfo
        );
        assert!(freebsd.terminfo_available);
        assert_eq!(freebsd.capabilities.family, TerminalFamily::FreeBsdConsole);
        assert_eq!(
            freebsd.capabilities.glyph_mode,
            TerminalGlyphMode::AlternateCharacterSet
        );
        assert_eq!(freebsd.capabilities.color_mode, TerminalColorMode::Ansi16);
        assert!(freebsd.capabilities.cursor_visibility);
        assert!(!freebsd.capabilities.mouse_reporting);
        assert!(!freebsd.capabilities.focus_reporting);
        assert!(!freebsd.capabilities.bracketed_paste);
    }

    #[test]
    fn terminal_detector_lets_forced_profile_override_terminfo_evidence() {
        let evidence = super::capabilities::TerminfoEvidence::new()
            .with_colors(256)
            .with_cursor_visibility(true)
            .with_alternate_screen(true)
            .with_autowrap_control(true);
        let detection = super::capabilities::TerminalDetector::new(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            TerminalProfileOverride::Recognized {
                raw: None,
                profile: TerminalProfile::Vt100,
            },
            TerminalFamily::PosixTerminal,
        )
        .with_terminfo_evidence(evidence)
        .detect();

        assert_eq!(
            detection.kind,
            TerminalDetectionKind::ForcedProfile(TerminalProfile::Vt100)
        );
        assert_eq!(
            detection.capability_source,
            TerminalCapabilitySourceKind::ForcedProfile
        );
        assert!(detection.terminfo_available);
        assert_eq!(detection.capabilities, TerminalCapabilities::vt100());
    }

    #[test]
    fn terminal_detector_reports_ignored_terminfo_for_xterm_like_terms() {
        let evidence = super::capabilities::TerminfoEvidence::new()
            .with_colors(8)
            .with_acs(true)
            .with_cursor_visibility(true);
        let detection = super::capabilities::TerminalDetector::new(
            "xterm-256color",
            "",
            "C",
            TerminalProfileOverride::Unset,
            TerminalFamily::PosixTerminal,
        )
        .with_terminfo_evidence(evidence)
        .detect();

        assert_eq!(detection.kind, TerminalDetectionKind::XtermLike);
        assert_eq!(
            detection.capability_source,
            TerminalCapabilitySourceKind::Heuristic
        );
        assert!(detection.terminfo_available);
        assert!(detection.capabilities.mouse_reporting);
        assert!(detection.capabilities.focus_reporting);
        assert!(detection.capabilities.bracketed_paste);
    }

    #[test]
    fn terminal_detector_uses_terminfo_for_unrecognized_basic_ansi_terms() {
        let evidence = super::capabilities::TerminfoEvidence::new()
            .with_colors(8)
            .with_acs(true)
            .with_cursor_visibility(true);
        let detection = super::capabilities::TerminalDetector::new(
            "mystery-terminal",
            "truecolor",
            "C",
            TerminalProfileOverride::Unset,
            TerminalFamily::PosixTerminal,
        )
        .with_terminfo_evidence(evidence)
        .detect();

        assert_eq!(detection.kind, TerminalDetectionKind::BasicAnsi);
        assert_eq!(
            detection.capability_source,
            TerminalCapabilitySourceKind::Terminfo
        );
        assert!(detection.terminfo_available);
        assert_eq!(detection.capabilities.family, TerminalFamily::Unknown);
        assert_eq!(detection.capabilities.color_mode, TerminalColorMode::Ansi16);
        assert_eq!(
            detection.capabilities.glyph_mode,
            TerminalGlyphMode::AlternateCharacterSet
        );
        assert!(detection.capabilities.cursor_visibility);
        assert!(!detection.capabilities.mouse_reporting);
        assert!(!detection.capabilities.focus_reporting);
        assert!(!detection.capabilities.bracketed_paste);
    }

    #[test]
    fn terminal_detector_uses_terminfo_acs_for_non_utf8_locales() {
        let evidence = super::capabilities::TerminfoEvidence::new()
            .with_colors(8)
            .with_acs(true);
        let detection = super::capabilities::TerminalDetector::new(
            "vt100",
            "",
            "C",
            TerminalProfileOverride::Unset,
            TerminalFamily::PosixTerminal,
        )
        .with_terminfo_evidence(evidence)
        .detect();

        assert_eq!(detection.kind, TerminalDetectionKind::BasicAnsi);
        assert_eq!(detection.capabilities.color_mode, TerminalColorMode::Ansi16);
        assert!(detection.terminfo_available);
        assert_eq!(
            detection.capabilities.glyph_mode,
            TerminalGlyphMode::AlternateCharacterSet
        );
    }

    #[test]
    fn terminal_session_plan_exposes_diagnostic_control_names() {
        let detection =
            TerminalDetection::from_values("xterm-256color", "truecolor", "en_US.UTF-8");
        let plan = detection.session_plan();

        assert_eq!(
            plan,
            TerminalSessionPlan::from_capabilities(detection.capabilities)
        );
        assert_eq!(detection.control_profile(), TerminalControlProfile::Xterm);
        assert_eq!(plan.control_profile, TerminalControlProfile::Xterm);

        assert_eq!(
            plan.input_enter,
            vec![
                TerminalSessionControl::EnableMouseAllMotionReporting,
                TerminalSessionControl::EnableSgrMouse,
                TerminalSessionControl::EnableFocusReporting,
                TerminalSessionControl::EnableBracketedPaste,
            ]
        );
        assert_eq!(
            plan.input_exit,
            vec![
                TerminalSessionControl::DisableBracketedPaste,
                TerminalSessionControl::DisableFocusReporting,
                TerminalSessionControl::DisableMouseReporting,
            ]
        );
        assert_eq!(
            plan.output_enter,
            vec![
                TerminalSessionControl::DisableAutowrap,
                TerminalSessionControl::SetCursorSteadyBlock,
                TerminalSessionControl::HideCursor,
            ]
        );
        assert_eq!(
            plan.output_exit,
            vec![
                TerminalSessionControl::ShowCursor,
                TerminalSessionControl::RestoreCursorShape,
                TerminalSessionControl::EnableAutowrap,
            ]
        );
    }

    #[test]
    fn auto_host_detection_session_plan_uses_selected_capabilities() {
        let terminal = TerminalDetection::from_values("xterm-256color", "truecolor", "en_US.UTF-8");
        let detection = AutoHostDetection::ansi_terminal(terminal.clone());
        assert_eq!(
            detection.control_profile(),
            Some(TerminalControlProfile::Xterm)
        );
        assert_eq!(
            detection.session_plan(),
            Some(TerminalSessionPlan::from_capabilities(
                terminal.capabilities
            ))
        );

        let detection = AutoHostDetection::windows_native_console();
        let plan = detection
            .session_plan()
            .expect("native Windows console has a capability profile");
        assert_eq!(
            plan,
            TerminalSessionPlan::from_capabilities(TerminalCapabilities::windows_native_console())
        );
        assert_eq!(
            detection.control_profile(),
            Some(TerminalControlProfile::BasicAnsi)
        );
        assert_eq!(plan.control_profile, TerminalControlProfile::BasicAnsi);
        assert!(plan.input_enter.is_empty());
        assert!(plan.input_exit.is_empty());
        assert!(plan.output_enter.is_empty());
        assert!(plan.output_exit.is_empty());

        assert_eq!(AutoHostDetection::unsupported().control_profile(), None);
        assert_eq!(AutoHostDetection::unsupported().session_plan(), None);
    }

    #[test]
    fn terminal_session_plan_reports_profile_emitted_controls() {
        let capabilities = TerminalCapabilities::vt100()
            .with_glyph_mode(TerminalGlyphMode::AlternateCharacterSet)
            .with_alternate_screen(true)
            .with_autowrap_control(true)
            .with_cursor_visibility(true);
        let options = TerminalSessionOptions {
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };
        let plan = TerminalSessionPlan::from_capabilities_and_options(capabilities, options);

        assert_eq!(
            TerminalControlProfile::from_capabilities(capabilities),
            TerminalControlProfile::BasicAnsiWithAcs
        );
        assert_eq!(
            plan.control_profile,
            TerminalControlProfile::BasicAnsiWithAcs
        );
        assert!(plan.input_enter.is_empty());
        assert!(plan.input_exit.is_empty());
        assert!(plan.output_enter.is_empty());
        assert!(plan.output_exit.is_empty());
    }

    #[test]
    fn terminal_capabilities_classify_vt_terms_as_basic_ansi() {
        let capabilities = terminal_capabilities_from_values("vt100", "", "en_US.UTF-8");
        assert_eq!(capabilities, TerminalCapabilities::vt100());
        assert_eq!(capabilities.family, TerminalFamily::Unknown);
        assert_eq!(capabilities.color_mode, TerminalColorMode::Ansi16);
        assert_eq!(capabilities.glyph_mode, TerminalGlyphMode::Unicode);
        assert!(!capabilities.cursor_shape);
        assert!(!capabilities.focus_reporting);
        assert!(!capabilities.mouse_reporting);
        assert!(!capabilities.bracketed_paste);
        assert!(!capabilities.alternate_screen);
        assert!(!capabilities.autowrap_control);
        assert!(!capabilities.cursor_visibility);
    }

    #[test]
    fn terminal_capabilities_classify_truecolor_xterm() {
        let capabilities =
            terminal_capabilities_from_values("xterm-256color", "truecolor", "en_US.UTF-8");
        assert_eq!(capabilities.family, TerminalFamily::PosixTerminal);
        assert_eq!(capabilities.color_mode, TerminalColorMode::TrueColor);
        assert_eq!(capabilities.glyph_mode, TerminalGlyphMode::Unicode);
        assert!(capabilities.cursor_shape);
        assert!(capabilities.focus_reporting);
        assert!(capabilities.sgr_mouse);
        assert!(capabilities.bracketed_paste);
        assert!(capabilities.autowrap_control);
        assert!(capabilities.cursor_visibility);
    }

    #[test]
    fn terminal_capabilities_classify_common_emulator_terms_as_xterm_like_for_now() {
        for term in [
            "alacritty",
            "contour",
            "foot",
            "konsole-256color",
            "mintty",
            "putty-256color",
            "rxvt-unicode-256color",
            "screen",
            "screen-256color",
            "st-256color",
            "tmux",
            "tmux-256color",
            "vte-256color",
            "wezterm",
            "wezterm-256color",
            "xterm-256color",
            "xterm-kitty",
        ] {
            let detection = TerminalDetection::from_values(term, "truecolor", "en_US.UTF-8");

            assert_eq!(detection.kind, TerminalDetectionKind::XtermLike, "{term}");
            assert_eq!(
                detection.control_profile(),
                TerminalControlProfile::Xterm,
                "{term}"
            );
            assert_eq!(
                detection.capabilities.family,
                TerminalFamily::PosixTerminal,
                "{term}"
            );
            assert!(detection.capabilities.mouse_reporting, "{term}");
            assert!(detection.capabilities.focus_reporting, "{term}");
            assert!(detection.capabilities.bracketed_paste, "{term}");
        }
    }

    #[test]
    fn terminal_capabilities_classify_unrecognized_terms_as_basic_ansi() {
        let detection =
            TerminalDetection::from_values("mystery-terminal", "truecolor", "en_US.UTF-8");

        assert_eq!(detection.kind, TerminalDetectionKind::BasicAnsi);
        assert_eq!(
            detection.control_profile(),
            TerminalControlProfile::BasicAnsi
        );
        assert_eq!(
            detection.capability_source,
            TerminalCapabilitySourceKind::Heuristic
        );
        assert_eq!(detection.capabilities.family, TerminalFamily::Unknown);
        assert_eq!(
            detection.capabilities.color_mode,
            TerminalColorMode::TrueColor
        );
        assert_eq!(
            detection.capabilities.glyph_mode,
            TerminalGlyphMode::Unicode
        );
        assert!(!detection.capabilities.mouse_reporting);
        assert!(!detection.capabilities.focus_reporting);
        assert!(!detection.capabilities.bracketed_paste);
    }

    #[test]
    fn terminal_capabilities_do_not_treat_partial_prefixes_as_known_emulators() {
        for term in ["staging-terminal", "status-line", "screenplay", "tmuxish"] {
            let detection = TerminalDetection::from_values(term, "truecolor", "en_US.UTF-8");

            assert_eq!(detection.kind, TerminalDetectionKind::BasicAnsi, "{term}");
            assert_eq!(
                detection.capabilities.family,
                TerminalFamily::Unknown,
                "{term}"
            );
            assert!(!detection.capabilities.mouse_reporting, "{term}");
            assert!(!detection.capabilities.focus_reporting, "{term}");
            assert!(!detection.capabilities.bracketed_paste, "{term}");
        }
    }

    #[test]
    fn terminal_detection_can_model_windows_virtual_terminal_family() {
        let detection = TerminalDetection::from_values_for_family(
            "",
            "truecolor",
            "en_US.UTF-8",
            TerminalFamily::WindowsVirtualTerminal,
        );

        assert_eq!(
            detection.kind,
            TerminalDetectionKind::WindowsVirtualTerminal
        );
        assert!(detection.is_platform_console());
        assert!(detection.is_xterm_compatible());
        assert!(!detection.is_forced_profile());
        assert!(detection.uses_escape_sequences());
        assert_eq!(detection.control_profile(), TerminalControlProfile::Xterm);
        assert_eq!(
            detection.capabilities.family,
            TerminalFamily::WindowsVirtualTerminal
        );
        assert_eq!(
            detection.capabilities.color_mode,
            TerminalColorMode::TrueColor
        );
        assert!(detection.capabilities.bracketed_paste);
        assert!(detection.capabilities.cursor_visibility);
    }

    #[test]
    fn terminal_detection_keeps_windows_vt_truecolor_without_colorterm() {
        let detection = TerminalDetection::from_values_for_family(
            "",
            "",
            "en_US.UTF-8",
            TerminalFamily::WindowsVirtualTerminal,
        );

        assert_eq!(
            detection.kind,
            TerminalDetectionKind::WindowsVirtualTerminal
        );
        assert_eq!(
            detection.capabilities.family,
            TerminalFamily::WindowsVirtualTerminal
        );
        assert_eq!(
            detection.capabilities.color_mode,
            TerminalColorMode::TrueColor
        );
    }

    #[test]
    fn terminal_detection_preserves_windows_vt_family_for_forced_xterm_profile() {
        let detection = TerminalDetection::from_values_with_profile_override_for_family(
            "vt100",
            "",
            "en_US.UTF-8",
            Some(TerminalProfile::XtermLike),
            TerminalFamily::WindowsVirtualTerminal,
        );

        assert_eq!(
            detection.kind,
            TerminalDetectionKind::ForcedProfile(TerminalProfile::XtermLike)
        );
        assert!(detection.is_forced_profile());
        assert!(detection.is_xterm_compatible());
        assert!(detection.is_platform_console());
        assert_eq!(
            detection.capability_source,
            TerminalCapabilitySourceKind::ForcedProfile
        );
        assert_eq!(
            detection.capabilities.family,
            TerminalFamily::WindowsVirtualTerminal
        );
        assert!(detection.capabilities.mouse_reporting);
        assert!(detection.capabilities.bracketed_paste);
    }

    #[test]
    fn terminal_detection_keeps_forced_conservative_profiles_platform_neutral() {
        for (profile, expected) in [
            (TerminalProfile::Vt100, TerminalCapabilities::vt100()),
            (
                TerminalProfile::Dumb,
                TerminalCapabilities::unknown().with_color_mode(TerminalColorMode::Monochrome),
            ),
        ] {
            let detection = TerminalDetection::from_values_with_profile_override_for_family(
                "xterm-256color",
                "truecolor",
                "en_US.UTF-8",
                Some(profile),
                TerminalFamily::WindowsVirtualTerminal,
            );

            assert_eq!(
                detection.kind,
                TerminalDetectionKind::ForcedProfile(profile),
                "{profile:?}"
            );
            assert!(detection.is_forced_profile(), "{profile:?}");
            assert!(!detection.is_xterm_compatible(), "{profile:?}");
            assert!(!detection.is_platform_console(), "{profile:?}");
            assert_eq!(detection.capabilities, expected, "{profile:?}");
            assert!(!detection.capabilities.mouse_reporting, "{profile:?}");
            assert!(!detection.capabilities.bracketed_paste, "{profile:?}");
        }
    }

    #[test]
    fn terminal_family_helpers_describe_builtin_host_paths() {
        assert!(!TerminalFamily::PosixTerminal.is_platform_console());
        assert!(TerminalFamily::PosixTerminal.uses_escape_sequences());
        assert!(!TerminalFamily::PosixTerminal.uses_native_console_api());

        for family in [
            TerminalFamily::LinuxConsole,
            TerminalFamily::FreeBsdConsole,
            TerminalFamily::WindowsVirtualTerminal,
        ] {
            assert!(family.is_platform_console(), "{family:?}");
            assert!(family.uses_escape_sequences(), "{family:?}");
            assert!(!family.uses_native_console_api(), "{family:?}");
        }

        assert!(TerminalFamily::WindowsNativeConsole.is_platform_console());
        assert!(!TerminalFamily::WindowsNativeConsole.uses_escape_sequences());
        assert!(TerminalFamily::WindowsNativeConsole.uses_native_console_api());

        assert!(!TerminalFamily::Unknown.is_platform_console());
        assert!(TerminalFamily::Unknown.uses_escape_sequences());
        assert!(!TerminalFamily::Unknown.uses_native_console_api());
    }

    #[test]
    fn terminal_detection_kind_helpers_describe_profiles() {
        assert!(TerminalDetectionKind::XtermLike.is_xterm_compatible());
        assert!(!TerminalDetectionKind::XtermLike.is_platform_console());
        assert_eq!(TerminalDetectionKind::XtermLike.forced_profile(), None);

        assert!(TerminalDetectionKind::WindowsVirtualTerminal.is_xterm_compatible());
        assert!(TerminalDetectionKind::WindowsVirtualTerminal.is_platform_console());
        assert_eq!(
            TerminalDetectionKind::ForcedProfile(TerminalProfile::XtermLike).forced_profile(),
            Some(TerminalProfile::XtermLike)
        );
        assert!(
            TerminalDetectionKind::ForcedProfile(TerminalProfile::XtermLike).is_xterm_compatible()
        );

        for kind in [
            TerminalDetectionKind::LinuxConsole,
            TerminalDetectionKind::FreeBsdConsole,
            TerminalDetectionKind::ForcedProfile(TerminalProfile::LinuxConsole),
            TerminalDetectionKind::ForcedProfile(TerminalProfile::FreeBsdConsole),
        ] {
            assert!(kind.is_platform_console(), "{kind:?}");
            assert!(!kind.is_xterm_compatible(), "{kind:?}");
        }

        for kind in [
            TerminalDetectionKind::MissingTerm,
            TerminalDetectionKind::Dumb,
            TerminalDetectionKind::BasicAnsi,
            TerminalDetectionKind::ForcedProfile(TerminalProfile::Vt100),
            TerminalDetectionKind::ForcedProfile(TerminalProfile::Dumb),
        ] {
            assert!(!kind.is_platform_console(), "{kind:?}");
            assert!(!kind.is_xterm_compatible(), "{kind:?}");
        }
    }

    #[test]
    fn terminal_capability_modifiers_keep_named_profiles_compact() {
        let capabilities = TerminalCapabilities::xterm_like()
            .with_family(TerminalFamily::LinuxConsole)
            .with_color_mode(TerminalColorMode::Ansi16)
            .with_glyph_mode(TerminalGlyphMode::Ascii)
            .with_cursor_shape(false)
            .with_focus_reporting(false)
            .with_mouse_reporting(false)
            .with_mouse_drag_reporting(false)
            .with_mouse_all_motion_reporting(false)
            .with_sgr_mouse(false)
            .with_bracketed_paste(false)
            .with_alternate_screen(true)
            .with_autowrap_control(false)
            .with_cursor_visibility(false);

        assert_eq!(capabilities.family, TerminalFamily::LinuxConsole);
        assert!(capabilities.is_platform_console());
        assert!(capabilities.uses_escape_sequences());
        assert!(!capabilities.uses_native_console_api());
        assert_eq!(capabilities.color_mode, TerminalColorMode::Ansi16);
        assert_eq!(capabilities.glyph_mode, TerminalGlyphMode::Ascii);
        assert!(!capabilities.cursor_shape);
        assert!(!capabilities.focus_reporting);
        assert!(!capabilities.mouse_reporting);
        assert!(!capabilities.mouse_drag_reporting);
        assert!(!capabilities.mouse_all_motion_reporting);
        assert!(!capabilities.sgr_mouse);
        assert!(!capabilities.bracketed_paste);
        assert!(capabilities.alternate_screen);
        assert!(!capabilities.autowrap_control);
        assert!(!capabilities.cursor_visibility);
    }

    #[test]
    fn named_windows_terminal_profiles_capture_backend_shape() {
        let vt = TerminalCapabilities::windows_virtual_terminal();
        assert_eq!(vt.family, TerminalFamily::WindowsVirtualTerminal);
        assert_eq!(vt.color_mode, TerminalColorMode::TrueColor);
        assert_eq!(vt.glyph_mode, TerminalGlyphMode::Unicode);
        assert!(vt.cursor_shape);
        assert!(vt.focus_reporting);
        assert!(vt.mouse_reporting);
        assert!(vt.sgr_mouse);
        assert!(vt.bracketed_paste);
        assert!(vt.autowrap_control);
        assert!(vt.cursor_visibility);

        let native = TerminalCapabilities::windows_native_console();
        assert_eq!(native.family, TerminalFamily::WindowsNativeConsole);
        assert_eq!(native.color_mode, TerminalColorMode::Ansi16);
        assert_eq!(native.glyph_mode, TerminalGlyphMode::Unicode);
        assert!(!native.cursor_shape);
        assert!(!native.focus_reporting);
        assert!(!native.mouse_reporting);
        assert!(!native.sgr_mouse);
        assert!(!native.bracketed_paste);
        assert!(!native.autowrap_control);
        assert!(!native.cursor_visibility);
    }

    #[test]
    fn auto_host_detection_constructors_capture_platform_choices() {
        let terminal = TerminalDetection::from_values("vt100", "", "en_US.UTF-8");
        let ansi = AutoHostDetection::ansi_terminal(terminal.clone());
        assert_eq!(ansi.kind, AutoHostKind::AnsiTerminal);
        assert!(ansi.uses_terminal_detection());
        assert_eq!(
            ansi.is_supported_on_current_target(),
            AutoHostKind::AnsiTerminal.is_supported_on_current_target()
        );
        assert_eq!(ansi.terminal_family(), Some(TerminalFamily::Unknown));
        assert_eq!(ansi.capabilities(), Some(terminal.capabilities));
        assert_eq!(ansi.terminal, Some(terminal.clone()));

        let windows_vt_terminal = TerminalDetection::from_values_for_family(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            TerminalFamily::WindowsVirtualTerminal,
        );
        let windows_vt = AutoHostDetection::windows_virtual_terminal(windows_vt_terminal.clone());
        assert_eq!(windows_vt.kind, AutoHostKind::WindowsVirtualTerminal);
        assert!(windows_vt.uses_terminal_detection());
        assert_eq!(
            windows_vt.is_supported_on_current_target(),
            AutoHostKind::WindowsVirtualTerminal.is_supported_on_current_target()
        );
        assert_eq!(
            windows_vt.terminal_family(),
            Some(TerminalFamily::WindowsVirtualTerminal)
        );
        assert_eq!(
            windows_vt.capabilities(),
            Some(windows_vt_terminal.capabilities)
        );
        assert_eq!(windows_vt.terminal, Some(windows_vt_terminal.clone()));

        let windows_native = AutoHostDetection::windows_native_console();
        assert_eq!(windows_native.kind, AutoHostKind::WindowsNativeConsole);
        assert!(!windows_native.uses_terminal_detection());
        assert_eq!(
            windows_native.is_supported_on_current_target(),
            AutoHostKind::WindowsNativeConsole.is_supported_on_current_target()
        );
        assert_eq!(
            windows_native.terminal_family(),
            Some(TerminalFamily::WindowsNativeConsole)
        );
        assert_eq!(
            windows_native.capabilities(),
            Some(TerminalCapabilities::windows_native_console())
        );
        assert_eq!(windows_native.terminal, None);

        let unsupported = AutoHostDetection::unsupported();
        assert_eq!(unsupported.kind, AutoHostKind::Unsupported);
        assert!(!unsupported.uses_terminal_detection());
        assert!(!unsupported.is_supported_on_current_target());
        assert_eq!(unsupported.terminal_family(), None);
        assert_eq!(unsupported.capabilities(), None);
        assert_eq!(unsupported.terminal, None);
    }

    #[test]
    fn auto_host_kind_helpers_describe_builtin_host_shape() {
        assert!(AutoHostKind::AnsiTerminal.uses_terminal_detection());
        assert!(AutoHostKind::WindowsVirtualTerminal.uses_terminal_detection());
        assert!(!AutoHostKind::WindowsNativeConsole.uses_terminal_detection());
        assert!(!AutoHostKind::Unsupported.uses_terminal_detection());

        #[cfg(unix)]
        {
            assert!(AutoHostKind::AnsiTerminal.is_supported_on_current_target());
            assert!(!AutoHostKind::WindowsVirtualTerminal.is_supported_on_current_target());
            assert!(!AutoHostKind::WindowsNativeConsole.is_supported_on_current_target());
            assert!(!AutoHostKind::Unsupported.is_supported_on_current_target());
        }

        #[cfg(windows)]
        {
            assert!(!AutoHostKind::AnsiTerminal.is_supported_on_current_target());
            assert!(AutoHostKind::WindowsVirtualTerminal.is_supported_on_current_target());
            assert!(AutoHostKind::WindowsNativeConsole.is_supported_on_current_target());
            assert!(!AutoHostKind::Unsupported.is_supported_on_current_target());
        }
    }

    #[test]
    fn auto_host_detection_capabilities_cover_windows_vt_without_terminal_details() {
        let detection = AutoHostDetection {
            kind: AutoHostKind::WindowsVirtualTerminal,
            terminal: None,
        };

        assert!(detection.uses_terminal_detection());
        assert_eq!(
            detection.terminal_family(),
            Some(TerminalFamily::WindowsVirtualTerminal)
        );
        assert_eq!(
            detection.capabilities(),
            Some(TerminalCapabilities::windows_virtual_terminal())
        );

        let detection = AutoHostDetection {
            kind: AutoHostKind::AnsiTerminal,
            terminal: None,
        };

        assert!(detection.uses_terminal_detection());
        assert_eq!(detection.terminal_family(), None);
        assert_eq!(detection.capabilities(), None);
    }

    #[test]
    fn auto_host_windows_vt_constructor_preserves_windows_family() {
        let terminal = TerminalDetection::from_values("xterm-256color", "truecolor", "en_US.UTF-8");
        assert_eq!(terminal.kind, TerminalDetectionKind::XtermLike);
        assert_eq!(terminal.capabilities.family, TerminalFamily::PosixTerminal);

        let detection = AutoHostDetection::windows_virtual_terminal(terminal);
        let terminal = detection
            .terminal
            .as_ref()
            .expect("Windows VT host should keep terminal details");

        assert_eq!(detection.kind, AutoHostKind::WindowsVirtualTerminal);
        assert_eq!(terminal.kind, TerminalDetectionKind::WindowsVirtualTerminal);
        assert_eq!(
            terminal.capabilities.family,
            TerminalFamily::WindowsVirtualTerminal
        );
        assert_eq!(
            detection
                .capabilities()
                .expect("Windows VT capabilities")
                .family,
            TerminalFamily::WindowsVirtualTerminal
        );
        assert_eq!(
            detection.control_profile(),
            Some(TerminalControlProfile::Xterm)
        );
    }

    #[test]
    fn auto_host_windows_vt_constructor_keeps_forced_conservative_profiles() {
        let terminal = TerminalDetection::from_values_with_profile_override(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            Some(TerminalProfile::Vt100),
        );

        let detection = AutoHostDetection::windows_virtual_terminal(terminal);
        let terminal = detection
            .terminal
            .as_ref()
            .expect("Windows VT host should keep terminal details");

        assert_eq!(
            terminal.kind,
            TerminalDetectionKind::ForcedProfile(TerminalProfile::Vt100)
        );
        assert_eq!(terminal.capabilities, TerminalCapabilities::vt100());
        assert_eq!(
            detection.control_profile(),
            Some(TerminalControlProfile::BasicAnsi)
        );
        assert!(
            detection
                .session_plan()
                .expect("forced conservative profile still has a plan")
                .input_enter
                .is_empty()
        );
    }

    #[cfg(unix)]
    #[test]
    fn auto_host_detection_selects_ansi_terminal_on_unix() {
        let detection = AutoHostDetection::autodetect();

        assert_eq!(detection.kind, AutoHostKind::AnsiTerminal);
        assert!(detection.terminal.is_some());
    }

    #[test]
    fn ansi_terminal_driver_can_be_built_from_detection() {
        let terminal = TerminalDetection::from_values_with_profile_override(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            Some(TerminalProfile::Dumb),
        );
        let options = TerminalSessionOptions {
            bracketed_paste: false,
            hide_cursor: false,
            ..TerminalSessionOptions::default()
        };
        let driver = AnsiTerminalDriver::from_detection_and_options(terminal.clone(), options);

        assert_eq!(driver.input().capabilities(), terminal.capabilities);
        assert_eq!(driver.output().capabilities(), terminal.capabilities);
        assert_eq!(driver.input().options(), options);
        assert_eq!(driver.output().options(), options);
        assert_eq!(
            driver.input().capabilities().color_mode,
            TerminalColorMode::Monochrome
        );
        assert!(!driver.input().capabilities().bracketed_paste);
    }

    #[test]
    fn ansi_split_drivers_can_be_built_from_detection() {
        let terminal = TerminalDetection::from_values_with_profile_override(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            Some(TerminalProfile::Vt100),
        );
        let options = TerminalSessionOptions {
            focus_reporting: false,
            mouse_reporting: false,
            ..TerminalSessionOptions::default()
        };

        let input = AnsiInputDriver::from_detection_and_options(terminal.clone(), options);
        let output = AnsiOutputDriver::from_detection_and_options(terminal.clone(), options);

        assert_eq!(input.capabilities(), terminal.capabilities);
        assert_eq!(output.capabilities(), terminal.capabilities);
        assert_eq!(input.options(), options);
        assert_eq!(output.options(), options);
        assert_eq!(input.capabilities(), TerminalCapabilities::vt100());
        assert_eq!(output.capabilities(), TerminalCapabilities::vt100());
    }

    #[cfg(unix)]
    #[test]
    fn auto_host_driver_can_be_built_from_explicit_terminal_detection() {
        let terminal = TerminalDetection::from_values("vt100", "", "en_US.UTF-8");
        let driver = AutoHostDriver::from_detection(AutoHostDetection::ansi_terminal(terminal));

        assert_eq!(driver.kind(), AutoHostKind::AnsiTerminal);
        assert!(driver.is_supported());
        assert_eq!(driver.terminal_family(), Some(TerminalFamily::Unknown));
        assert_eq!(driver.options(), Some(TerminalSessionOptions::default()));
        assert_eq!(
            driver.control_profile(),
            Some(TerminalControlProfile::BasicAnsi)
        );
        assert_eq!(
            driver.session_plan(),
            Some(TerminalSessionPlan::from_capabilities(
                TerminalCapabilities::vt100()
            ))
        );

        let AutoHostDriver::AnsiTerminal(driver) = driver else {
            panic!("unix ANSI detection should build an ANSI terminal host");
        };
        assert_eq!(
            driver.input().capabilities().family,
            TerminalFamily::Unknown
        );
        assert!(!driver.input().capabilities().mouse_reporting);
    }

    #[cfg(unix)]
    #[test]
    fn auto_host_driver_try_from_detection_builds_supported_host() {
        let terminal = TerminalDetection::from_values("vt100", "", "en_US.UTF-8");
        let driver = AutoHostDriver::try_from_detection(AutoHostDetection::ansi_terminal(terminal))
            .expect("unix ANSI detection should build an ANSI terminal host");

        let AutoHostDriver::AnsiTerminal(driver) = driver else {
            panic!("unix ANSI detection should build an ANSI terminal host");
        };
        assert_eq!(
            driver.input().capabilities().family,
            TerminalFamily::Unknown
        );
        assert!(!driver.input().capabilities().mouse_reporting);
    }

    #[cfg(unix)]
    #[test]
    fn auto_host_driver_from_detection_and_options_preserves_session_options() {
        let mut terminal =
            TerminalDetection::from_values("xterm-256color", "truecolor", "en_US.UTF-8");
        terminal.capabilities = terminal.capabilities.with_alternate_screen(true);
        let capabilities = terminal.capabilities;
        let options = TerminalSessionOptions {
            mouse_reporting: false,
            focus_reporting: false,
            hide_cursor: false,
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };

        let driver = AutoHostDriver::from_detection_and_options(
            AutoHostDetection::ansi_terminal(terminal),
            options,
        );

        assert_eq!(driver.kind(), AutoHostKind::AnsiTerminal);
        assert!(driver.is_supported());
        assert_eq!(driver.capabilities(), Some(capabilities));
        assert_eq!(driver.options(), Some(options));
        assert_eq!(
            driver.session_plan(),
            Some(TerminalSessionPlan::from_capabilities_and_options(
                capabilities,
                options
            ))
        );

        let AutoHostDriver::AnsiTerminal(driver) = driver else {
            panic!("unix ANSI detection should build an ANSI terminal host");
        };
        assert_eq!(driver.input().options(), options);
        assert_eq!(driver.output().options(), options);
    }

    #[cfg(windows)]
    #[test]
    fn auto_host_driver_windows_native_preserves_session_options() {
        let options = TerminalSessionOptions {
            mouse_reporting: false,
            resize_reporting: false,
            clear_on_finish: false,
            ..TerminalSessionOptions::default()
        };

        let driver = AutoHostDriver::from_detection_and_options(
            AutoHostDetection::windows_native_console(),
            options,
        );

        assert_eq!(driver.kind(), AutoHostKind::WindowsNativeConsole);
        assert!(driver.is_supported());
        assert_eq!(
            driver.capabilities(),
            Some(TerminalCapabilities::windows_native_console())
        );
        assert_eq!(driver.options(), Some(options));
        assert_eq!(
            driver.session_plan(),
            Some(TerminalSessionPlan::from_capabilities_and_options(
                TerminalCapabilities::windows_native_console(),
                options
            ))
        );

        let AutoHostDriver::WindowsNativeConsole(driver) = driver else {
            panic!("Windows native detection should build a native console host");
        };
        assert_eq!(driver.input().options(), options);
        assert_eq!(driver.output().options(), options);
    }

    #[cfg(unix)]
    #[test]
    fn auto_host_driver_uses_forced_terminal_profile_detection() {
        let terminal = TerminalDetection::from_values_with_profile_override(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            Some(TerminalProfile::Dumb),
        );
        let driver = AutoHostDriver::from_detection(AutoHostDetection::ansi_terminal(terminal));

        assert_eq!(driver.kind(), AutoHostKind::AnsiTerminal);
        assert!(driver.is_supported());
        assert_eq!(
            driver
                .capabilities()
                .expect("constructed auto host capabilities"),
            TerminalCapabilities::unknown().with_color_mode(TerminalColorMode::Monochrome)
        );

        let AutoHostDriver::AnsiTerminal(driver) = driver else {
            panic!("unix ANSI detection should build an ANSI terminal host");
        };
        assert_eq!(
            driver.input().capabilities().color_mode,
            TerminalColorMode::Monochrome
        );
        assert!(!driver.input().capabilities().mouse_reporting);
        assert!(!driver.input().capabilities().bracketed_paste);
        assert_eq!(
            driver.input().capabilities(),
            driver.output().capabilities()
        );
    }

    #[cfg(unix)]
    #[test]
    fn auto_host_driver_rejects_windows_detection_on_unix() {
        let driver = AutoHostDriver::from_detection(AutoHostDetection::windows_native_console());

        assert_eq!(driver.kind(), AutoHostKind::Unsupported);
        assert!(!driver.is_supported());
        assert_eq!(driver.capabilities(), None);
        assert_eq!(driver.terminal_family(), None);
        assert_eq!(driver.control_profile(), None);
        assert_eq!(driver.options(), None);
        assert_eq!(driver.session_plan(), None);
        assert!(matches!(driver, AutoHostDriver::Unsupported));

        let terminal = TerminalDetection::from_values_for_family(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            TerminalFamily::WindowsVirtualTerminal,
        );
        let driver =
            AutoHostDriver::from_detection(AutoHostDetection::windows_virtual_terminal(terminal));

        assert_eq!(driver.kind(), AutoHostKind::Unsupported);
        assert!(!driver.is_supported());
        assert_eq!(driver.capabilities(), None);
        assert_eq!(driver.options(), None);
        assert!(matches!(driver, AutoHostDriver::Unsupported));
    }

    #[cfg(unix)]
    #[test]
    fn auto_host_driver_try_from_detection_reports_unsupported_target() {
        let error = AutoHostDriver::try_from_detection(AutoHostDetection::windows_native_console())
            .expect_err("native Windows console should not build on Unix");

        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert!(
            error
                .to_string()
                .contains("WindowsNativeConsole is not supported")
        );

        let terminal = TerminalDetection::from_values_for_family(
            "xterm-256color",
            "truecolor",
            "en_US.UTF-8",
            TerminalFamily::WindowsVirtualTerminal,
        );
        let error = AutoHostDriver::try_from_detection(
            AutoHostDetection::windows_virtual_terminal(terminal),
        )
        .expect_err("Windows VT host should not build on Unix");

        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert!(
            error
                .to_string()
                .contains("WindowsVirtualTerminal is not supported")
        );
    }

    #[test]
    fn auto_host_driver_try_from_detection_reports_unsupported_detection() {
        let error = AutoHostDriver::try_from_detection(AutoHostDetection::unsupported())
            .expect_err("unsupported detection should not build a host");

        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert!(error.to_string().contains("Unsupported is not supported"));
    }

    #[test]
    fn auto_host_unsupported_try_split_returns_unsupported_error() {
        let mut driver = AutoHostDriver::Unsupported;

        assert_eq!(driver.kind(), AutoHostKind::Unsupported);
        assert!(!driver.is_supported());
        assert_eq!(driver.capabilities(), None);
        assert_eq!(driver.terminal_family(), None);
        assert_eq!(driver.control_profile(), None);
        assert_eq!(driver.options(), None);
        assert_eq!(driver.session_plan(), None);

        let error = match driver.try_split() {
            Ok(_) => panic!("unsupported auto host should not split successfully"),
            Err(error) => error,
        };

        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert!(
            error
                .to_string()
                .contains("no built-in host driver is available")
        );
    }

    #[test]
    fn terminal_session_options_use_fv_style_terminal_ownership_by_default() {
        let options = TerminalSessionOptions::default();
        assert!(options.raw_mode);
        assert!(options.mouse_reporting);
        assert_eq!(options.mouse_tracking, TerminalMouseTrackingMode::AllMotion);
        assert!(options.focus_reporting);
        assert!(options.bracketed_paste);
        assert!(options.resize_reporting);
        assert!(options.hide_cursor);
        assert!(options.set_cursor_shape);
        assert!(options.clear_on_finish);
        assert!(!options.alternate_screen);
        assert!(options.disable_autowrap);
    }

    #[test]
    fn terminal_session_options_effective_view_preserves_supported_xterm_requests() {
        let options = TerminalSessionOptions {
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };
        let capabilities = TerminalCapabilities::xterm_like().with_alternate_screen(true);

        assert_eq!(options.effective_for_capabilities(capabilities), options);
    }

    #[test]
    fn terminal_session_options_effective_view_disables_unsupported_terminal_controls() {
        let options = TerminalSessionOptions {
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };
        let effective = options.effective_for_capabilities(TerminalCapabilities::vt100());

        assert!(effective.raw_mode);
        assert!(!effective.mouse_reporting);
        assert_eq!(
            effective.mouse_tracking,
            TerminalMouseTrackingMode::ButtonOnly
        );
        assert!(!effective.focus_reporting);
        assert!(!effective.bracketed_paste);
        assert!(effective.resize_reporting);
        assert!(!effective.hide_cursor);
        assert!(!effective.set_cursor_shape);
        assert!(effective.clear_on_finish);
        assert!(!effective.alternate_screen);
        assert!(!effective.disable_autowrap);
    }

    #[test]
    fn terminal_session_options_effective_view_downgrades_mouse_tracking() {
        let options = TerminalSessionOptions {
            mouse_tracking: TerminalMouseTrackingMode::AllMotion,
            ..TerminalSessionOptions::default()
        };

        let drag_only = TerminalCapabilities::xterm_like().with_mouse_all_motion_reporting(false);
        let effective = options.effective_for_capabilities(drag_only);
        assert!(effective.mouse_reporting);
        assert_eq!(effective.mouse_tracking, TerminalMouseTrackingMode::Drag);

        let button_only = drag_only.with_mouse_drag_reporting(false);
        let effective = options.effective_for_capabilities(button_only);
        assert!(effective.mouse_reporting);
        assert_eq!(
            effective.mouse_tracking,
            TerminalMouseTrackingMode::ButtonOnly
        );
    }

    #[test]
    fn bracketed_paste_chars_map_to_existing_key_events() {
        assert_eq!(
            bracketed_paste_char_event('a'),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('a'),
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            bracketed_paste_char_event('\n'),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            bracketed_paste_char_event('\t'),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers: Modifiers::default(),
            })
        );
    }

    #[test]
    fn terminal_output_color_respects_capability_color_mode() {
        assert_eq!(
            terminal_output_color(TerminalColorMode::TrueColor, Color::Rgb(0x12, 0x34, 0x56)),
            TerminalOutputColor::Rgb(0x12, 0x34, 0x56)
        );
        assert_eq!(
            terminal_output_color(TerminalColorMode::Ansi256, Color::Rgb(0xFF, 0x00, 0x00)),
            TerminalOutputColor::Ansi256(196)
        );
        assert_eq!(
            terminal_output_color(TerminalColorMode::Ansi16, Color::Rgb(0x00, 0x00, 0xAA)),
            TerminalOutputColor::Ansi16(4)
        );
        assert_eq!(
            terminal_output_color(TerminalColorMode::Ansi16, Color::Indexed(196)),
            TerminalOutputColor::Ansi16(1)
        );
        assert_eq!(
            terminal_output_color(TerminalColorMode::Monochrome, Color::Indexed(2)),
            TerminalOutputColor::Default
        );
    }

    #[test]
    fn terminal_output_glyph_respects_capability_glyph_mode() {
        assert_eq!(
            terminal_output_glyph(TerminalGlyphMode::Unicode, "┌"),
            TerminalOutputGlyph::Text("┌")
        );
        assert_eq!(
            terminal_output_glyph(TerminalGlyphMode::AlternateCharacterSet, "┌"),
            TerminalOutputGlyph::Acs(b'l')
        );
        assert_eq!(
            terminal_output_glyph(TerminalGlyphMode::AlternateCharacterSet, "─"),
            TerminalOutputGlyph::Acs(b'q')
        );
        assert_eq!(
            terminal_output_glyph(TerminalGlyphMode::Ascii, "┌"),
            TerminalOutputGlyph::Ascii('+')
        );
        assert_eq!(
            terminal_output_glyph(TerminalGlyphMode::Ascii, "─"),
            TerminalOutputGlyph::Ascii('-')
        );
        assert_eq!(
            terminal_output_glyph(TerminalGlyphMode::Ascii, "😀"),
            TerminalOutputGlyph::Ascii('?')
        );
    }

    #[test]
    fn terminal_output_glyph_maps_acs_and_ascii_fallback_tables() {
        for (symbol, acs) in [
            ("┌", b'l'),
            ("╗", b'k'),
            ("╚", b'm'),
            ("┘", b'j'),
            ("═", b'q'),
            ("║", b'x'),
            ("╠", b't'),
            ("┤", b'u'),
            ("╦", b'w'),
            ("┴", b'v'),
            ("╬", b'n'),
            ("░", b'a'),
            ("▓", b'a'),
            ("■", b'a'),
        ] {
            assert_eq!(
                terminal_output_glyph(TerminalGlyphMode::AlternateCharacterSet, symbol),
                TerminalOutputGlyph::Acs(acs),
                "{symbol}"
            );
        }

        for (symbol, ascii) in [
            ("┐", '+'),
            ("╩", '+'),
            ("═", '-'),
            ("║", '|'),
            ("▶", '>'),
            ("►", '>'),
            ("◄", '<'),
            ("←", '<'),
            ("↑", '^'),
            ("▼", 'v'),
            ("□", '#'),
            ("·", '.'),
            ("…", '.'),
            ("✓", 'x'),
            ("✗", 'x'),
            ("A", 'A'),
        ] {
            assert_eq!(
                terminal_output_glyph(TerminalGlyphMode::Ascii, symbol),
                TerminalOutputGlyph::Ascii(ascii),
                "{symbol}"
            );
        }

        assert_eq!(
            terminal_output_glyph(TerminalGlyphMode::CodePage437, "plain"),
            TerminalOutputGlyph::Text("plain")
        );
        assert_eq!(
            terminal_output_glyph(TerminalGlyphMode::Ascii, "plain"),
            TerminalOutputGlyph::Text("plain")
        );
        assert_eq!(
            terminal_output_glyph(TerminalGlyphMode::AlternateCharacterSet, "😀"),
            TerminalOutputGlyph::Text("😀")
        );
    }

    #[test]
    fn linux_console_keeps_utf8_ui_glyphs() {
        let capabilities = TerminalCapabilities::linux_console();
        let mut checkerboard = Vec::new();

        assert_eq!(capabilities.glyph_mode, TerminalGlyphMode::Unicode);
        write_glyph_with_profile(
            &mut checkerboard,
            TerminalControlProfile::LinuxConsole,
            capabilities,
            "░",
        )
        .unwrap();

        assert_eq!(checkerboard, "░".as_bytes());
    }

    #[test]
    fn freebsd_console_replaces_font_fragile_ui_glyphs() {
        let capabilities = TerminalCapabilities::freebsd_console();

        for (symbol, expected) in [
            ("▪", "◆"),
            ("■", "◆"),
            ("◄", "<"),
            ("►", ">"),
            ("▲", "^"),
            ("▼", "v"),
            ("▌", "<"),
            ("▐", ">"),
        ] {
            let mut written = Vec::new();
            write_glyph_with_profile(
                &mut written,
                TerminalControlProfile::BasicAnsiWithAcs,
                capabilities,
                symbol,
            )
            .unwrap();
            assert_eq!(written, expected.as_bytes(), "{symbol}");
        }

        let mut checkerboard = Vec::new();
        write_glyph_with_profile(
            &mut checkerboard,
            TerminalControlProfile::BasicAnsiWithAcs,
            capabilities,
            "▒",
        )
        .unwrap();
        assert_eq!(checkerboard, b"\x1b(0a\x1b(B");
    }

    #[test]
    fn mouse_tracking_sequence_respects_requested_mode_and_capabilities() {
        let capabilities = TerminalCapabilities::xterm_like();
        let mut options = TerminalSessionOptions {
            mouse_tracking: TerminalMouseTrackingMode::AllMotion,
            ..TerminalSessionOptions::default()
        };

        assert_eq!(
            mouse_reporting_tracking_control(capabilities, options),
            Some(TerminalControl::EnableMouseAllMotionReporting)
        );
        assert_eq!(
            sgr_mouse_reporting_control(capabilities, options),
            Some(TerminalControl::EnableSgrMouse)
        );

        options.mouse_tracking = TerminalMouseTrackingMode::Drag;
        assert_eq!(
            mouse_reporting_tracking_control(capabilities, options),
            Some(TerminalControl::EnableMouseDragReporting)
        );

        options.mouse_tracking = TerminalMouseTrackingMode::ButtonOnly;
        assert_eq!(
            mouse_reporting_tracking_control(capabilities, options),
            Some(TerminalControl::EnableMouseButtonReporting)
        );
    }

    #[test]
    fn mouse_tracking_sequence_downgrades_to_supported_capabilities() {
        let mut capabilities = TerminalCapabilities::xterm_like();
        capabilities.mouse_all_motion_reporting = false;
        let options = TerminalSessionOptions::default();
        assert_eq!(
            mouse_reporting_tracking_control(capabilities, options),
            Some(TerminalControl::EnableMouseDragReporting)
        );

        capabilities.mouse_drag_reporting = false;
        assert_eq!(
            mouse_reporting_tracking_control(capabilities, options),
            Some(TerminalControl::EnableMouseButtonReporting)
        );

        capabilities.mouse_reporting = false;
        assert_eq!(
            mouse_reporting_tracking_control(capabilities, options),
            None
        );
        assert_eq!(sgr_mouse_reporting_control(capabilities, options), None);
    }

    #[test]
    fn terminal_input_session_plans_xterm_private_enter_and_exit_controls() {
        let capabilities = TerminalCapabilities::xterm_like();
        let options = TerminalSessionOptions::default();

        assert_eq!(
            input_session_enter_controls(capabilities, options),
            vec![
                TerminalControl::EnableMouseAllMotionReporting,
                TerminalControl::EnableSgrMouse,
                TerminalControl::EnableFocusReporting,
                TerminalControl::EnableBracketedPaste,
            ]
        );
        assert_eq!(
            input_session_exit_controls(capabilities, options),
            vec![
                TerminalControl::DisableBracketedPaste,
                TerminalControl::DisableFocusReporting,
                TerminalControl::DisableMouseReporting,
            ]
        );
    }

    #[test]
    fn terminal_output_session_plans_xterm_private_enter_and_exit_controls() {
        let capabilities = TerminalCapabilities::xterm_like().with_alternate_screen(true);
        let options = TerminalSessionOptions {
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };

        assert_eq!(
            output_session_enter_controls(capabilities, options),
            vec![
                TerminalControl::EnterAlternateScreen,
                TerminalControl::DisableAutowrap,
                TerminalControl::SetCursorSteadyBlock,
                TerminalControl::HideCursor,
            ]
        );
        assert_eq!(
            output_session_exit_controls(capabilities, options),
            vec![
                TerminalControl::ShowCursor,
                TerminalControl::RestoreCursorShape,
                TerminalControl::EnableAutowrap,
                TerminalControl::ExitAlternateScreen,
            ]
        );
    }

    #[test]
    fn terminal_session_plans_respect_disabled_capabilities() {
        let capabilities = terminal_capabilities_from_values("vt100", "", "C");
        let options = TerminalSessionOptions::default();

        assert!(input_session_enter_controls(capabilities, options).is_empty());
        assert!(input_session_exit_controls(capabilities, options).is_empty());
        assert!(output_session_enter_controls(capabilities, options).is_empty());
        assert!(output_session_exit_controls(capabilities, options).is_empty());
    }

    #[test]
    fn conservative_profiles_plan_only_supported_session_controls() {
        let options = TerminalSessionOptions {
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };

        let linux = TerminalCapabilities::linux_console();
        assert!(input_session_enter_controls(linux, options).is_empty());
        assert!(input_session_exit_controls(linux, options).is_empty());
        assert_eq!(
            output_session_enter_controls(linux, options),
            vec![TerminalControl::HideCursor]
        );
        assert_eq!(
            output_session_exit_controls(linux, options),
            vec![TerminalControl::ShowCursor]
        );

        for capabilities in [
            TerminalCapabilities::freebsd_console(),
            TerminalCapabilities::vt100(),
        ] {
            assert!(input_session_enter_controls(capabilities, options).is_empty());
            assert!(input_session_exit_controls(capabilities, options).is_empty());
            assert!(output_session_enter_controls(capabilities, options).is_empty());
            assert!(output_session_exit_controls(capabilities, options).is_empty());
        }
    }

    #[test]
    fn terminal_session_plans_filter_to_profile_supported_emissions() {
        let capabilities = TerminalCapabilities::xterm_like()
            .with_family(TerminalFamily::LinuxConsole)
            .with_alternate_screen(true);
        let options = TerminalSessionOptions {
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };
        let profile = TerminalControlProfile::from_capabilities(capabilities);

        assert_eq!(profile, TerminalControlProfile::LinuxConsole);
        assert_eq!(
            output_session_enter_controls(capabilities, options),
            vec![
                TerminalControl::EnterAlternateScreen,
                TerminalControl::DisableAutowrap,
                TerminalControl::SetCursorSteadyBlock,
                TerminalControl::HideCursor,
            ]
        );
        assert_eq!(
            emitted_controls_for_profile(
                profile,
                &output_session_enter_controls(capabilities, options),
            ),
            vec![TerminalControl::HideCursor]
        );
        assert!(
            emitted_controls_for_profile(
                profile,
                &input_session_enter_controls(capabilities, options),
            )
            .is_empty()
        );
    }

    #[test]
    fn terminal_control_transcript_writes_xterm_input_session_bytes() {
        let capabilities = TerminalCapabilities::xterm_like();
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        let options = TerminalSessionOptions::default();

        assert_eq!(
            control_transcript_for_profile(
                profile,
                &input_session_enter_controls(capabilities, options),
            ),
            b"\x1b[?1000h\x1b[?1003h\x1b[?1006h\x1b[?1004h\x1b[?2004h".to_vec()
        );
        assert_eq!(
            control_transcript_for_profile(
                profile,
                &input_session_exit_controls(capabilities, options),
            ),
            b"\x1b[?2004l\x1b[?1004l\x1b[?1006l\x1b[?1003l\x1b[?1002l\x1b[?1000l".to_vec()
        );
    }

    #[test]
    fn terminal_control_transcript_writes_xterm_output_session_bytes() {
        let capabilities = TerminalCapabilities::xterm_like().with_alternate_screen(true);
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        let options = TerminalSessionOptions {
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };

        assert_eq!(
            control_transcript_for_profile(
                profile,
                &output_session_enter_controls(capabilities, options),
            ),
            b"\x1b[?1049h\x1b[?7l\x1b[2 q\x1b[?25l".to_vec()
        );
        assert_eq!(
            control_transcript_for_profile(
                profile,
                &output_session_exit_controls(capabilities, options),
            ),
            b"\x1b[?25h\x1b[0 q\x1b[?7h\x1b[?1049l".to_vec()
        );
    }

    #[test]
    fn terminal_control_transcript_keeps_linux_console_cursor_visibility() {
        let capabilities = TerminalCapabilities::xterm_like()
            .with_family(TerminalFamily::LinuxConsole)
            .with_alternate_screen(true);
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        let options = TerminalSessionOptions {
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };

        assert_eq!(
            control_transcript_for_profile(
                profile,
                &input_session_enter_controls(capabilities, options),
            ),
            Vec::<u8>::new()
        );
        assert_eq!(
            control_transcript_for_profile(
                profile,
                &output_session_enter_controls(capabilities, options),
            ),
            b"\x1b[?25l".to_vec()
        );
    }

    #[test]
    fn terminal_control_transcript_filters_basic_ansi_private_controls() {
        let capabilities = TerminalCapabilities::xterm_like()
            .with_family(TerminalFamily::Unknown)
            .with_alternate_screen(true);
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        let options = TerminalSessionOptions {
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };

        assert_eq!(profile, TerminalControlProfile::BasicAnsi);
        assert_eq!(
            control_transcript_for_profile(
                profile,
                &input_session_enter_controls(capabilities, options),
            ),
            Vec::<u8>::new()
        );
        assert_eq!(
            control_transcript_for_profile(
                profile,
                &output_session_enter_controls(capabilities, options),
            ),
            Vec::<u8>::new()
        );
    }

    #[test]
    fn terminal_control_transcript_keeps_basic_ansi_core_screen_controls() {
        let profile = TerminalControlProfile::BasicAnsi;

        assert_eq!(
            control_transcript_for_profile(
                profile,
                &[
                    TerminalControl::ResetStyle,
                    TerminalControl::ClearScreen,
                    TerminalControl::CursorHome,
                    TerminalControl::HideCursor,
                ],
            ),
            b"\x1b[0m\x1b[2J\x1b[H".to_vec()
        );
    }

    #[test]
    fn terminal_control_profile_keeps_current_xterm_sequences() {
        let profile = TerminalControlProfile::from_capabilities(TerminalCapabilities::xterm_like());
        assert_eq!(
            profile.sequence(TerminalControl::EnableMouseAllMotionReporting),
            Some(b"\x1b[?1000h\x1b[?1003h".as_slice())
        );
        assert_eq!(
            profile.sequence(TerminalControl::HideCursor),
            Some(b"\x1b[?25l".as_slice())
        );
        assert_eq!(
            profile.sequence(TerminalControl::CursorHome),
            Some(b"\x1b[H".as_slice())
        );
    }

    #[test]
    fn terminal_control_profile_uses_linux_console_cursor_controls() {
        let linux = TerminalControlProfile::from_capabilities(
            TerminalCapabilities::xterm_like().with_family(TerminalFamily::LinuxConsole),
        );
        assert_eq!(linux, TerminalControlProfile::LinuxConsole);
        assert_eq!(
            linux.sequence(TerminalControl::ResetStyle),
            Some(b"\x1b[0m".as_slice())
        );
        assert_eq!(
            linux.sequence(TerminalControl::ClearScreen),
            Some(b"\x1b[2J".as_slice())
        );
        assert_eq!(
            linux.sequence(TerminalControl::CursorHome),
            Some(b"\x1b[H".as_slice())
        );
        assert_eq!(
            linux.sequence(TerminalControl::EnableMouseAllMotionReporting),
            None
        );
        assert_eq!(
            linux.sequence(TerminalControl::HideCursor),
            Some(b"\x1b[?25l".as_slice())
        );
        assert_eq!(
            linux.sequence(TerminalControl::ShowCursor),
            Some(b"\x1b[?25h".as_slice())
        );
        assert_eq!(linux.sequence(TerminalControl::EnableFocusReporting), None);
        assert_eq!(linux.sequence(TerminalControl::EnableBracketedPaste), None);
        assert_eq!(linux.sequence(TerminalControl::SetCursorSteadyBlock), None);
    }

    #[test]
    fn terminal_control_profile_distinguishes_windows_terminal_paths() {
        let vt = TerminalControlProfile::from_capabilities(
            TerminalCapabilities::windows_virtual_terminal(),
        );
        assert_eq!(
            vt.sequence(TerminalControl::EnableMouseAllMotionReporting),
            Some(b"\x1b[?1000h\x1b[?1003h".as_slice())
        );
        assert_eq!(
            vt.sequence(TerminalControl::EnableBracketedPaste),
            Some(b"\x1b[?2004h".as_slice())
        );

        let native = TerminalControlProfile::from_capabilities(
            TerminalCapabilities::windows_native_console(),
        );
        assert_eq!(
            native.sequence(TerminalControl::ResetStyle),
            Some(b"\x1b[0m".as_slice())
        );
        assert_eq!(
            native.sequence(TerminalControl::EnableMouseAllMotionReporting),
            None
        );
        assert_eq!(native.sequence(TerminalControl::EnableBracketedPaste), None);
        assert_eq!(native.sequence(TerminalControl::SetCursorSteadyBlock), None);
    }

    #[test]
    fn terminal_control_profile_allows_acs_without_private_controls() {
        let profile = TerminalControlProfile::from_capabilities(
            TerminalCapabilities::vt100().with_glyph_mode(TerminalGlyphMode::AlternateCharacterSet),
        );
        let freebsd =
            TerminalControlProfile::from_capabilities(TerminalCapabilities::freebsd_console());

        assert_eq!(profile, TerminalControlProfile::BasicAnsiWithAcs);
        assert_eq!(freebsd, TerminalControlProfile::BasicAnsiWithAcs);
        assert!(profile.supports_alternate_character_set());
        assert!(freebsd.supports_alternate_character_set());
        assert_eq!(
            profile.sequence(TerminalControl::CursorHome),
            Some(b"\x1b[H".as_slice())
        );
        assert_eq!(
            profile.sequence(TerminalControl::EnableMouseAllMotionReporting),
            None
        );
        assert_eq!(
            profile.sequence(TerminalControl::EnableFocusReporting),
            None
        );
        assert_eq!(
            profile.sequence(TerminalControl::EnableBracketedPaste),
            None
        );
        assert_eq!(
            profile.sequence(TerminalControl::SetCursorSteadyBlock),
            None
        );
    }

    #[test]
    fn terminal_control_profile_writes_cursor_positions() {
        let mut xterm = Vec::new();
        write_cursor_position_with_profile(&mut xterm, TerminalControlProfile::Xterm, 2, 4)
            .unwrap();
        assert_eq!(xterm, b"\x1b[3;5H");

        let mut basic = Vec::new();
        write_cursor_position_with_profile(&mut basic, TerminalControlProfile::BasicAnsi, 2, 4)
            .unwrap();
        assert_eq!(basic, b"\x1b[3;5H");
    }

    #[test]
    fn terminal_control_profile_writes_sgr_styles() {
        let capabilities = TerminalCapabilities::xterm_like();
        let style = Style {
            foreground: Color::Rgb(0x12, 0x34, 0x56),
            background: Color::Indexed(4),
            bold: true,
            underline: true,
            reverse: true,
        };

        let mut xterm = Vec::new();
        write_style_with_profile(
            &mut xterm,
            TerminalControlProfile::Xterm,
            capabilities,
            style,
        )
        .unwrap();
        assert_eq!(xterm, b"\x1b[0;1;4;7;38;2;18;52;86;48;5;4m");

        let mut basic = Vec::new();
        write_style_with_profile(
            &mut basic,
            TerminalControlProfile::BasicAnsi,
            capabilities.with_color_mode(TerminalColorMode::Ansi16),
            style,
        )
        .unwrap();
        assert_eq!(basic, b"\x1b[0;1;4;7;90;44m");
    }

    #[test]
    fn linux_console_writes_bright_backgrounds_through_blink_attribute_bit() {
        let style = Style::new(Color::Rgb(0x00, 0x00, 0x00), Color::Rgb(0x55, 0x55, 0x55));

        let mut linux = Vec::new();
        write_style_with_profile(
            &mut linux,
            TerminalControlProfile::BasicAnsi,
            TerminalCapabilities::linux_console(),
            style,
        )
        .unwrap();
        assert_eq!(linux, b"\x1b[0;30;5;40m");

        let mut generic = Vec::new();
        write_style_with_profile(
            &mut generic,
            TerminalControlProfile::BasicAnsi,
            TerminalCapabilities::vt100(),
            style,
        )
        .unwrap();
        assert_eq!(generic, b"\x1b[0;30;100m");
    }

    #[test]
    fn terminal_control_profile_writes_glyphs() {
        let capabilities = TerminalCapabilities::xterm_like()
            .with_glyph_mode(TerminalGlyphMode::AlternateCharacterSet);

        let mut xterm = Vec::new();
        write_glyph_with_profile(&mut xterm, TerminalControlProfile::Xterm, capabilities, "┌")
            .unwrap();
        assert_eq!(xterm, b"\x1b(0l\x1b(B");

        let mut basic = Vec::new();
        write_glyph_with_profile(
            &mut basic,
            TerminalControlProfile::BasicAnsi,
            capabilities,
            "┌",
        )
        .unwrap();
        assert_eq!(basic, b"+");

        let mut unicode = Vec::new();
        write_glyph_with_profile(
            &mut unicode,
            TerminalControlProfile::BasicAnsi,
            capabilities.with_glyph_mode(TerminalGlyphMode::Unicode),
            "┌",
        )
        .unwrap();
        assert_eq!(unicode, "┌".as_bytes());

        let mut acs_basic = Vec::new();
        write_glyph_with_profile(
            &mut acs_basic,
            TerminalControlProfile::BasicAnsiWithAcs,
            capabilities,
            "┌",
        )
        .unwrap();
        assert_eq!(acs_basic, b"\x1b(0l\x1b(B");
    }

    #[test]
    fn terminal_backend_conformance_xterm_profile_emits_private_cursor_controls() {
        let rendered = render_fixture(
            TerminalCapabilities::xterm_like(),
            "X",
            Style::default(),
            Some(Point::new(0, 0)),
        );

        assert!(rendered.contains("\x1b[?25l"));
        assert!(rendered.contains("\x1b[?25h"));
        assert!(rendered.contains("\x1b[H\x1b[2J"));
        assert!(rendered.contains('X'));
    }

    #[test]
    fn terminal_backend_conformance_linux_console_emits_cursor_visibility() {
        let rendered = render_fixture(
            TerminalCapabilities::xterm_like().with_family(TerminalFamily::LinuxConsole),
            "X",
            Style::default(),
            Some(Point::new(0, 0)),
        );

        assert!(rendered.contains("\x1b[?25l"));
        assert!(rendered.contains("\x1b[?25h"));
        assert!(rendered.contains("\x1b[H\x1b[2J"));
        assert!(rendered.contains('X'));
    }

    #[test]
    fn terminal_backend_conformance_basic_ansi_omits_private_cursor_controls() {
        let rendered = render_fixture(
            TerminalCapabilities::xterm_like().with_family(TerminalFamily::Unknown),
            "X",
            Style::default(),
            Some(Point::new(0, 0)),
        );

        assert!(!rendered.contains("\x1b[?25l"));
        assert!(!rendered.contains("\x1b[?25h"));
        assert!(rendered.contains("\x1b[H\x1b[2J"));
        assert!(rendered.contains('X'));
    }

    #[test]
    fn terminal_backend_conformance_xterm_profile_can_emit_acs_glyphs() {
        let rendered = render_fixture(
            TerminalCapabilities::xterm_like()
                .with_glyph_mode(TerminalGlyphMode::AlternateCharacterSet),
            "┌",
            Style::default(),
            None,
        );

        assert!(rendered.contains("\x1b(0l\x1b(B"));
        assert!(!rendered.contains('┌'));
    }

    #[test]
    fn terminal_backend_conformance_basic_ansi_falls_back_from_acs_glyphs() {
        let rendered = render_fixture(
            TerminalCapabilities::xterm_like()
                .with_family(TerminalFamily::LinuxConsole)
                .with_glyph_mode(TerminalGlyphMode::AlternateCharacterSet),
            "┌",
            Style::default(),
            None,
        );

        assert!(!rendered.contains("\x1b(0"));
        assert!(rendered.contains('+'));
        assert!(!rendered.contains('┌'));
    }

    #[test]
    fn terminal_backend_conformance_basic_ansi_can_emit_terminfo_acs_glyphs() {
        let rendered = render_fixture(
            TerminalCapabilities::vt100().with_glyph_mode(TerminalGlyphMode::AlternateCharacterSet),
            "┌",
            Style::default(),
            None,
        );

        assert!(rendered.contains("\x1b(0l\x1b(B"));
        assert!(!rendered.contains('┌'));
    }

    #[test]
    fn terminal_backend_conformance_profiles_share_capability_color_downgrade() {
        let style = Style::new(Color::Rgb(0x00, 0x00, 0xAA), Color::Default);
        let xterm = render_fixture(
            TerminalCapabilities::xterm_like().with_color_mode(TerminalColorMode::Ansi16),
            "B",
            style,
            None,
        );
        let basic = render_fixture(
            TerminalCapabilities::xterm_like()
                .with_family(TerminalFamily::LinuxConsole)
                .with_color_mode(TerminalColorMode::Ansi16),
            "B",
            style,
            None,
        );

        assert!(xterm.contains("\x1b[0;34;49m"));
        assert!(basic.contains("\x1b[0;34;49m"));
        assert!(!xterm.contains("38;2"));
        assert!(!basic.contains("38;2"));
    }

    #[test]
    fn terminal_escape_table_entries_decode_and_match_prefixes() {
        for sequence in TERMINAL_ESCAPE_SEQUENCES {
            assert_eq!(
                terminal_escape_sequence_action(TerminalCapabilities::default(), sequence.bytes),
                Some(sequence.action),
                "missing exact decoder entry for {:?}",
                sequence.bytes
            );
            for prefix_len in 1..=sequence.bytes.len() {
                assert!(
                    is_known_escape_prefix(&sequence.bytes[..prefix_len]),
                    "missing prefix for {:?}",
                    &sequence.bytes[..prefix_len]
                );
            }
        }
    }

    #[test]
    fn terminal_family_specific_escape_table_overrides_global_meanings() {
        let xterm = TerminalCapabilities::xterm_like();
        let freebsd = TerminalCapabilities::freebsd_console();

        assert_eq!(
            decode_known_escape_sequence_with_capabilities(xterm, b"[I"),
            Some(TerminalEvent::FocusGained)
        );
        assert_eq!(
            decode_known_escape_sequence_with_capabilities(freebsd, b"[I"),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers: Modifiers::default(),
            }))
        );
        assert_eq!(
            decode_known_escape_sequence_with_capabilities(xterm, b"[O"),
            Some(TerminalEvent::FocusLost)
        );
        assert_eq!(
            decode_known_escape_sequence_with_capabilities(freebsd, b"[O"),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(3),
                modifiers: Modifiers::default(),
            }))
        );
        assert!(is_known_escape_prefix_with_capabilities(freebsd, b"[G"));
        assert_eq!(
            decode_known_escape_sequence_with_capabilities(freebsd, b"[G"),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers: Modifiers::default(),
            }))
        );
    }

    #[test]
    fn named_console_profiles_select_expected_escape_tables() {
        let linux = TerminalCapabilities::linux_console();
        let freebsd = TerminalCapabilities::freebsd_console();

        assert_eq!(
            decode_known_escape_sequence_with_capabilities(linux, b"[[A"),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(1),
                modifiers: Modifiers::default(),
            }))
        );
        assert_eq!(
            decode_known_escape_sequence_with_capabilities(freebsd, b"[O"),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(3),
                modifiers: Modifiers::default(),
            }))
        );
        assert_eq!(
            decode_known_escape_sequence_with_capabilities(freebsd, b"[I"),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers: Modifiers::default(),
            }))
        );
    }

    #[test]
    fn vt100_profile_rejects_private_focus_and_mouse_sequences() {
        let vt100 = TerminalCapabilities::vt100();

        assert_eq!(
            decode_known_escape_sequence_with_capabilities(vt100, b"[A"),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers: Modifiers::default(),
            }))
        );
        assert_eq!(
            decode_known_escape_sequence_with_capabilities(vt100, b"[I"),
            None
        );
        assert_eq!(
            decode_known_escape_sequence_with_capabilities(vt100, b"[<0;4;5M"),
            None
        );
        assert!(!is_known_escape_prefix_with_capabilities(vt100, b"[<0;4;5"));
    }

    #[test]
    fn ansi_renderer_emits_initial_clear_and_cell_content() {
        let mut surface = Surface::new(Size::new(2, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(
            1,
            0,
            Cell::new("B", Style::new(Color::Indexed(2), Color::Default)),
        );

        let mut backend = AnsiBackend::new();
        let mut output = Vec::new();
        backend.render_to(&mut output, &surface, None).unwrap();

        let rendered = String::from_utf8(output).unwrap();
        assert!(rendered.contains("\x1b[H\x1b[2J"));
        assert!(rendered.contains('A'));
        assert!(rendered.contains('B'));
        assert!(rendered.contains("\x1b[0m"));
    }

    #[test]
    fn ansi_renderer_records_initial_repaint_metrics() {
        let mut surface = Surface::new(Size::new(2, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut output = Vec::new();
        backend.render_to(&mut output, &surface, None).unwrap();

        let metrics = backend.last_render_metrics();
        assert_eq!(metrics.bytes_written, output.len());
        assert_eq!(metrics.full_repaints, 1);
        assert_eq!(metrics.row_repaints, 1);
        assert_eq!(metrics.cell_updates, 0);
        assert_eq!(metrics.cursor_moves, 0);
        assert_eq!(metrics.style_writes, 1);
        assert_eq!(metrics.glyph_writes, 2);
        assert_eq!(backend.total_render_metrics(), metrics);
    }

    #[test]
    fn ansi_renderer_only_emits_changed_cells_after_first_frame() {
        let mut surface = Surface::new(Size::new(2, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        let _ = surface.set(1, 0, Cell::new("C", Style::default()));
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let rendered = String::from_utf8(second).unwrap();
        assert!(!rendered.contains("\x1b[H\x1b[2J"));
        assert!(!rendered.contains('A'));
        assert!(rendered.contains('C'));
        assert!(rendered.contains("\x1b[1;2H"));
    }

    #[test]
    fn ansi_renderer_records_sparse_update_metrics() {
        let mut surface = Surface::new(Size::new(2, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();
        let first_metrics = backend.last_render_metrics();

        let _ = surface.set(
            1,
            0,
            Cell::new("C", Style::new(Color::Indexed(2), Color::Default)),
        );
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let metrics = backend.last_render_metrics();
        assert_eq!(metrics.bytes_written, second.len());
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.row_repaints, 0);
        assert_eq!(metrics.cell_updates, 1);
        assert_eq!(metrics.cursor_moves, 1);
        assert_eq!(metrics.style_writes, 1);
        assert_eq!(metrics.glyph_writes, 1);

        let total = backend.total_render_metrics();
        assert_eq!(
            total.bytes_written,
            first_metrics.bytes_written + metrics.bytes_written
        );
        assert_eq!(total.full_repaints, 1);
        assert_eq!(total.cell_updates, 1);
    }

    #[test]
    fn ansi_renderer_preserves_previous_cache_after_write_error() {
        let mut surface = Surface::new(Size::new(1, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        let _ = surface.set(0, 0, Cell::new("B", Style::default()));
        let mut failing = FailAfter { remaining_bytes: 1 };
        assert!(backend.render_to(&mut failing, &surface, None).is_err());

        let mut retry = Vec::new();
        backend.render_to(&mut retry, &surface, None).unwrap();
        let rendered = String::from_utf8(retry).unwrap();
        assert!(!rendered.contains("\x1b[H\x1b[2J"));
        assert!(rendered.contains("\x1b[1;1H"));
        assert!(rendered.contains('B'));

        let metrics = backend.last_render_metrics();
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.cell_updates, 1);
        assert_eq!(metrics.glyph_writes, 1);
    }

    #[test]
    fn ansi_renderer_records_multiple_sparse_update_metrics() {
        let mut surface = Surface::new(Size::new(8, 3));
        for y in 0..surface.size().height {
            for x in 0..surface.size().width {
                let _ = surface.set(x, y, Cell::new(".", Style::default()));
            }
        }

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        for (x, y, symbol) in [
            (0, 0, "A"),
            (7, 0, "B"),
            (3, 1, "C"),
            (1, 2, "D"),
            (6, 2, "E"),
        ] {
            let _ = surface.set(x, y, Cell::new(symbol, Style::default()));
        }
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let metrics = backend.last_render_metrics();
        assert_eq!(metrics.bytes_written, second.len());
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.row_repaints, 0);
        assert_eq!(metrics.cell_updates, 5);
        assert_eq!(metrics.cursor_moves, 5);
        assert_eq!(metrics.style_writes, 1);
        assert_eq!(metrics.glyph_writes, 5);
    }

    #[test]
    fn ansi_renderer_batches_contiguous_sparse_updates_into_one_cursor_move() {
        let mut surface = Surface::new(Size::new(6, 1));
        for x in 0..surface.size().width {
            let _ = surface.set(x, 0, Cell::new(".", Style::default()));
        }

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        for (x, symbol) in [(1, "A"), (2, "B"), (3, "C")] {
            let _ = surface.set(x, 0, Cell::new(symbol, Style::default()));
        }
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let rendered = String::from_utf8(second).unwrap();
        assert!(rendered.contains("\x1b[1;2H"));
        assert!(rendered.contains("ABC"));

        let metrics = backend.last_render_metrics();
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.row_repaints, 0);
        assert_eq!(metrics.cell_updates, 3);
        assert_eq!(metrics.cursor_moves, 1);
        assert_eq!(metrics.style_writes, 1);
        assert_eq!(metrics.glyph_writes, 3);
    }

    #[test]
    fn ansi_renderer_omits_redundant_hide_cursor_when_cursor_already_hidden() {
        let mut surface = Surface::new(Size::new(2, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();
        assert!(String::from_utf8(first).unwrap().contains("\x1b[?25l"));

        let _ = surface.set(1, 0, Cell::new("C", Style::default()));
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();
        let rendered = String::from_utf8(second).unwrap();

        assert!(!rendered.contains("\x1b[?25l"));
        assert!(rendered.contains('C'));
        assert_eq!(backend.last_render_metrics().cell_updates, 1);
    }

    #[test]
    fn ansi_renderer_records_synthetic_dialog_move_metrics() {
        let dialog_style = Style::new(Color::Indexed(15), Color::Indexed(1));
        let size = Size::new(80, 25);
        let dialog_size = Size::new(20, 6);
        let mut first_surface = Surface::new(size);
        draw_ascii_dialog_block(
            &mut first_surface,
            Point::new(10, 5),
            dialog_size,
            dialog_style,
        );

        let mut second_surface = Surface::new(size);
        draw_ascii_dialog_block(
            &mut second_surface,
            Point::new(11, 5),
            dialog_size,
            dialog_style,
        );

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &first_surface, None).unwrap();

        let mut second = Vec::new();
        backend
            .render_to(&mut second, &second_surface, None)
            .unwrap();

        let metrics = backend.last_render_metrics();
        assert_eq!(metrics.bytes_written, second.len());
        assert_eq!(metrics.bytes_written, 172);
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.row_repaints, 0);
        assert_eq!(metrics.cell_updates, 24);
        assert_eq!(metrics.cursor_moves, 18);
        assert_eq!(metrics.style_writes, 2);
        assert_eq!(metrics.glyph_writes, 24);
    }

    #[test]
    fn ansi_renderer_repaints_changed_wide_glyph_rows_without_full_clear() {
        let mut surface = Surface::new(Size::new(4, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("😀", Style::default()));
        let _ = surface.set(2, 0, Cell::new(" ", Style::default()));
        let _ = surface.set(3, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        let _ = surface.set(0, 0, Cell::new("C", Style::default()));
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let rendered = String::from_utf8(second).unwrap();
        assert!(!rendered.contains("\x1b[H\x1b[2J"));
        assert!(rendered.contains("\x1b[1;1H"));
        assert!(rendered.contains('😀'));
        assert!(rendered.contains('C'));
        assert!(rendered.contains('B'));
    }

    #[test]
    fn ansi_renderer_records_wide_glyph_row_repaint_metrics() {
        let mut surface = Surface::new(Size::new(4, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("😀", Style::default()));
        let _ = surface.set(2, 0, Cell::new(" ", Style::default()));
        let _ = surface.set(3, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        let _ = surface.set(0, 0, Cell::new("C", Style::default()));
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let metrics = backend.last_render_metrics();
        assert_eq!(metrics.bytes_written, second.len());
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.row_repaints, 1);
        assert_eq!(metrics.cell_updates, 0);
        assert_eq!(metrics.cursor_moves, 3);
        assert_eq!(metrics.style_writes, 1);
        assert_eq!(metrics.glyph_writes, 3);
    }

    #[test]
    fn ansi_renderer_treats_emoji_sequences_as_wide_rows() {
        let mut surface = Surface::new(Size::new(4, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("🇦🇩", Style::default()));
        let _ = surface.set(2, 0, Cell::new(" ", Style::default()));
        let _ = surface.set(3, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        let _ = surface.set(0, 0, Cell::new("C", Style::default()));
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let metrics = backend.last_render_metrics();
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.row_repaints, 1);
        assert_eq!(metrics.cell_updates, 0);
        assert_eq!(metrics.cursor_moves, 3);
        assert_eq!(metrics.glyph_writes, 3);
    }

    #[test]
    fn ansi_renderer_positions_each_cell_in_emoji_sequence_rows() {
        let mut surface = Surface::new(Size::new(4, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("☺️", Style::default()));
        let _ = surface.set(2, 0, Cell::new(" ", Style::default()));
        let _ = surface.set(3, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        let _ = surface.set(0, 0, Cell::new("C", Style::default()));
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let rendered = String::from_utf8(second).unwrap();
        assert!(rendered.contains("\x1b[1;1H"));
        assert!(rendered.contains("\x1b[1;2H"));
        assert!(rendered.contains("\x1b[1;4H"));
    }

    #[test]
    fn ansi_renderer_records_full_repaint_after_surface_size_change() {
        let mut first_surface = Surface::new(Size::new(2, 1));
        let _ = first_surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = first_surface.set(1, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &first_surface, None).unwrap();

        let mut second_surface = Surface::new(Size::new(3, 1));
        let _ = second_surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = second_surface.set(1, 0, Cell::new("B", Style::default()));
        let _ = second_surface.set(2, 0, Cell::new("C", Style::default()));
        let mut second = Vec::new();
        backend
            .render_to(&mut second, &second_surface, None)
            .unwrap();

        let metrics = backend.last_render_metrics();
        assert_eq!(metrics.bytes_written, second.len());
        assert_eq!(metrics.full_repaints, 1);
        assert_eq!(metrics.row_repaints, 1);
        assert_eq!(metrics.cell_updates, 0);
        assert_eq!(metrics.cursor_moves, 0);
        assert_eq!(metrics.style_writes, 1);
        assert_eq!(metrics.glyph_writes, 3);
    }

    #[test]
    fn ansi_renderer_only_shows_terminal_cursor_when_requested() {
        let surface = Surface::new(Size::new(2, 1));
        let mut backend = AnsiBackend::new();

        let mut hidden = Vec::new();
        backend.render_to(&mut hidden, &surface, None).unwrap();
        let hidden_rendered = String::from_utf8(hidden).unwrap();
        assert!(!hidden_rendered.contains("\x1b[?25h"));

        let mut shown = Vec::new();
        backend
            .render_to(&mut shown, &surface, Some(Point::new(1, 0)))
            .unwrap();
        let shown_rendered = String::from_utf8(shown).unwrap();
        assert!(shown_rendered.contains("\x1b[1;2H"));
        assert!(shown_rendered.contains("\x1b[?25h"));
    }

    #[test]
    fn ansi_renderer_records_cursor_only_render_metrics() {
        let surface = Surface::new(Size::new(2, 1));
        let mut backend = AnsiBackend::new();

        let mut hidden = Vec::new();
        backend.render_to(&mut hidden, &surface, None).unwrap();

        let mut shown = Vec::new();
        backend
            .render_to(&mut shown, &surface, Some(Point::new(1, 0)))
            .unwrap();

        let metrics = backend.last_render_metrics();
        assert_eq!(metrics.bytes_written, shown.len());
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.row_repaints, 0);
        assert_eq!(metrics.cell_updates, 0);
        assert_eq!(metrics.cursor_moves, 1);
        assert_eq!(metrics.style_writes, 0);
        assert_eq!(metrics.glyph_writes, 0);
        assert!(!String::from_utf8(shown).unwrap().contains("\x1b[0m"));
    }

    #[test]
    fn ansi_renderer_emits_nothing_for_unchanged_hidden_cursor_frame() {
        let mut surface = Surface::new(Size::new(2, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let metrics = backend.last_render_metrics();
        assert!(second.is_empty());
        assert_eq!(metrics.bytes_written, 0);
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.row_repaints, 0);
        assert_eq!(metrics.cell_updates, 0);
        assert_eq!(metrics.cursor_moves, 0);
        assert_eq!(metrics.style_writes, 0);
        assert_eq!(metrics.glyph_writes, 0);
    }

    #[test]
    fn ansi_renderer_emits_nothing_for_unchanged_visible_cursor_frame() {
        let surface = Surface::new(Size::new(2, 1));
        let mut backend = AnsiBackend::new();

        let mut first = Vec::new();
        backend
            .render_to(&mut first, &surface, Some(Point::new(1, 0)))
            .unwrap();

        let mut second = Vec::new();
        backend
            .render_to(&mut second, &surface, Some(Point::new(1, 0)))
            .unwrap();

        let metrics = backend.last_render_metrics();
        assert!(second.is_empty());
        assert_eq!(metrics.bytes_written, 0);
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.row_repaints, 0);
        assert_eq!(metrics.cell_updates, 0);
        assert_eq!(metrics.cursor_moves, 0);
        assert_eq!(metrics.style_writes, 0);
        assert_eq!(metrics.glyph_writes, 0);
    }

    #[test]
    fn ansi_renderer_cursor_only_hide_omits_style_reset() {
        let surface = Surface::new(Size::new(2, 1));
        let mut backend = AnsiBackend::new();

        let mut shown = Vec::new();
        backend
            .render_to(&mut shown, &surface, Some(Point::new(1, 0)))
            .unwrap();

        let mut hidden = Vec::new();
        backend.render_to(&mut hidden, &surface, None).unwrap();
        let rendered = String::from_utf8(hidden).unwrap();

        let metrics = backend.last_render_metrics();
        assert!(rendered.contains("\x1b[?25l"));
        assert!(!rendered.contains("\x1b[0m"));
        assert_eq!(metrics.bytes_written, rendered.len());
        assert_eq!(metrics.full_repaints, 0);
        assert_eq!(metrics.row_repaints, 0);
        assert_eq!(metrics.cell_updates, 0);
        assert_eq!(metrics.cursor_moves, 0);
        assert_eq!(metrics.style_writes, 0);
        assert_eq!(metrics.glyph_writes, 0);
    }

    #[test]
    fn ansi_renderer_downgrades_rgb_for_ansi16_terminals() {
        let mut surface = Surface::new(Size::new(1, 1));
        let _ = surface.set(
            0,
            0,
            Cell::new(
                "R",
                Style::new(Color::Rgb(0xFF, 0x55, 0x55), Color::Default),
            ),
        );
        let mut backend = AnsiBackend::with_capabilities(
            TerminalCapabilities::xterm_like().with_color_mode(TerminalColorMode::Ansi16),
        );

        let mut output = Vec::new();
        backend.render_to(&mut output, &surface, None).unwrap();
        let rendered = String::from_utf8(output).unwrap();
        assert!(rendered.contains("\x1b[0;91;49m"));
        assert!(!rendered.contains("38;2"));
        assert!(!rendered.contains("38;5"));
    }

    #[test]
    fn ansi_renderer_emits_truecolor_for_windows_virtual_terminal() {
        let mut surface = Surface::new(Size::new(1, 1));
        let _ = surface.set(
            0,
            0,
            Cell::new(
                "C",
                Style::new(Color::Rgb(0xAA, 0xAA, 0xAA), Color::Rgb(0x00, 0xAA, 0xAA)),
            ),
        );
        let mut backend =
            AnsiBackend::with_capabilities(TerminalCapabilities::windows_virtual_terminal());

        let mut output = Vec::new();
        backend.render_to(&mut output, &surface, None).unwrap();
        let rendered = String::from_utf8(output).unwrap();
        assert!(rendered.contains("\x1b[0;38;2;170;170;170;48;2;0;170;170m"));
        assert!(!rendered.contains("\x1b[0;37;46m"));
    }

    #[test]
    fn ansi_renderer_suppresses_colors_for_monochrome_terminals() {
        let mut surface = Surface::new(Size::new(1, 1));
        let _ = surface.set(
            0,
            0,
            Cell::new("M", Style::new(Color::Indexed(2), Color::Indexed(4))),
        );
        let mut backend = AnsiBackend::with_capabilities(
            TerminalCapabilities::xterm_like().with_color_mode(TerminalColorMode::Monochrome),
        );

        let mut output = Vec::new();
        backend.render_to(&mut output, &surface, None).unwrap();
        let rendered = String::from_utf8(output).unwrap();
        assert!(rendered.contains("\x1b[0;39;49m"));
        assert!(!rendered.contains("38;"));
        assert!(!rendered.contains("48;"));
    }

    #[test]
    fn ansi_renderer_uses_acs_for_alternate_character_set_glyphs() {
        let mut surface = Surface::new(Size::new(1, 1));
        let _ = surface.set(0, 0, Cell::new("┌", Style::default()));
        let mut backend = AnsiBackend::with_capabilities(
            TerminalCapabilities::xterm_like()
                .with_glyph_mode(TerminalGlyphMode::AlternateCharacterSet),
        );

        let mut output = Vec::new();
        backend.render_to(&mut output, &surface, None).unwrap();
        let rendered = String::from_utf8(output).unwrap();
        assert!(rendered.contains("\x1b(0l\x1b(B"));
        assert!(!rendered.contains('┌'));
    }

    #[test]
    fn ansi_renderer_uses_ascii_fallback_glyphs() {
        let mut surface = Surface::new(Size::new(1, 1));
        let _ = surface.set(0, 0, Cell::new("┌", Style::default()));
        let mut backend = AnsiBackend::with_capabilities(
            TerminalCapabilities::xterm_like().with_glyph_mode(TerminalGlyphMode::Ascii),
        );

        let mut output = Vec::new();
        backend.render_to(&mut output, &surface, None).unwrap();
        let rendered = String::from_utf8(output).unwrap();
        assert!(rendered.contains('+'));
        assert!(!rendered.contains('┌'));
        assert!(!rendered.contains("\x1b(0"));
    }

    #[test]
    fn decodes_basic_keyboard_bytes() {
        assert_eq!(
            decode_byte(b'\t'),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(b'\r'),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(0x1b),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(b'q'),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(0x18),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('x'),
                modifiers: Modifiers {
                    shift: false,
                    control: true,
                    alt: false,
                },
            })
        );
    }

    #[cfg(unix)]
    #[test]
    fn configure_raw_mode_disables_canonical_echo_and_sets_byte_reads() {
        let mut termios = unsafe { std::mem::zeroed::<libc::termios>() };
        termios.c_iflag = libc::BRKINT | libc::ICRNL | libc::INPCK | libc::ISTRIP | libc::IXON;
        termios.c_oflag = libc::OPOST;
        termios.c_cflag = 0;
        termios.c_lflag = libc::ECHO | libc::ECHONL | libc::ICANON | libc::IEXTEN | libc::ISIG;
        termios.c_cc[libc::VMIN] = 9;
        termios.c_cc[libc::VTIME] = 9;

        configure_raw_mode(&mut termios);

        assert_eq!(
            termios.c_iflag
                & (libc::BRKINT | libc::ICRNL | libc::INPCK | libc::ISTRIP | libc::IXON),
            0
        );
        assert_eq!(termios.c_oflag & libc::OPOST, 0);
        assert_ne!(termios.c_cflag & libc::CS8, 0);
        assert_eq!(
            termios.c_lflag
                & (libc::ECHO | libc::ECHONL | libc::ICANON | libc::IEXTEN | libc::ISIG),
            0
        );
        assert_eq!(termios.c_cc[libc::VMIN], 1);
        assert_eq!(termios.c_cc[libc::VTIME], 0);
    }

    #[cfg(unix)]
    #[test]
    fn poll_error_maps_hup_to_unexpected_eof() {
        let error =
            poll_error_from_revents(libc::POLLHUP, "stdin").expect("hangup should map to an error");
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        assert!(error.to_string().contains("stdin"));
    }

    #[cfg(unix)]
    #[test]
    fn poll_error_maps_nval_to_other_error() {
        let error = poll_error_from_revents(libc::POLLNVAL, "stdin")
            .expect("invalid fd should map to an error");
        assert_eq!(error.kind(), io::ErrorKind::Other);
        assert!(error.to_string().contains("valid polled file descriptor"));
    }

    #[cfg(unix)]
    #[test]
    fn poll_error_ignores_ready_flags_and_reports_generic_poll_errors() {
        assert!(poll_error_from_revents(libc::POLLIN | libc::POLLOUT, "stdin").is_none());

        let error =
            poll_error_from_revents(libc::POLLERR, "stdin").expect("poll error should be reported");
        assert_eq!(error.kind(), io::ErrorKind::Other);
        assert!(error.to_string().contains("poll error"));
    }

    #[test]
    fn decodes_common_escape_sequences() {
        assert_eq!(
            decode_escape_sequence(b"[A"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[D"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[Z"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::BackTab,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[3~"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Delete,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[21~"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(10),
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(decode_escape_sequence(b"[I"), TerminalEvent::FocusGained);
        assert_eq!(decode_escape_sequence(b"[O"), TerminalEvent::FocusLost);
    }

    #[test]
    fn decodes_fv_terminal_escape_table_variants() {
        assert_eq!(
            decode_escape_sequence(b"[[A"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(1),
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[M"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(1),
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"Ot"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[25~"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(3),
                modifiers: SHIFT_MODIFIERS,
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[Oa"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers: CONTROL_MODIFIERS,
            })
        );
    }

    #[test]
    fn decodes_rxvt_modifier_escape_table_variants() {
        for (bytes, code, modifiers) in [
            (b"[23$".as_slice(), KeyCode::Function(11), SHIFT_MODIFIERS),
            (b"[24$", KeyCode::Function(12), SHIFT_MODIFIERS),
            (b"[7$", KeyCode::Home, SHIFT_MODIFIERS),
            (b"[8$", KeyCode::End, SHIFT_MODIFIERS),
            (b"[3$", KeyCode::Delete, SHIFT_MODIFIERS),
            (b"[11^", KeyCode::Function(1), CONTROL_MODIFIERS),
            (b"[12^", KeyCode::Function(2), CONTROL_MODIFIERS),
            (b"[13^", KeyCode::Function(3), CONTROL_MODIFIERS),
            (b"[14^", KeyCode::Function(4), CONTROL_MODIFIERS),
            (b"[17^", KeyCode::Function(6), CONTROL_MODIFIERS),
            (b"[18^", KeyCode::Function(7), CONTROL_MODIFIERS),
            (b"[19^", KeyCode::Function(8), CONTROL_MODIFIERS),
            (b"[20^", KeyCode::Function(9), CONTROL_MODIFIERS),
            (b"[21^", KeyCode::Function(10), CONTROL_MODIFIERS),
            (b"[23^", KeyCode::Function(11), CONTROL_MODIFIERS),
            (b"[24^", KeyCode::Function(12), CONTROL_MODIFIERS),
            (b"[7^", KeyCode::Home, CONTROL_MODIFIERS),
            (b"[8^", KeyCode::End, CONTROL_MODIFIERS),
            (b"[2^", KeyCode::Insert, CONTROL_MODIFIERS),
            (b"[3^", KeyCode::Delete, CONTROL_MODIFIERS),
        ] {
            assert_eq!(
                decode_escape_sequence(bytes),
                TerminalEvent::Key(KeyEvent { code, modifiers }),
                "{bytes:?}"
            );
        }
    }

    #[test]
    fn decodes_alt_modified_function_key_variants() {
        for (bytes, code) in [
            (b"O3P".as_slice(), KeyCode::Function(1)),
            (b"O3Q", KeyCode::Function(2)),
            (b"O3R", KeyCode::Function(3)),
            (b"O3S", KeyCode::Function(4)),
            (b"[1;3P", KeyCode::Function(1)),
            (b"[1;3S", KeyCode::Function(4)),
            (b"[15;3~", KeyCode::Function(5)),
            (b"[24;3~", KeyCode::Function(12)),
        ] {
            assert_eq!(
                decode_escape_sequence(bytes),
                TerminalEvent::Key(KeyEvent {
                    code,
                    modifiers: ALT_MODIFIERS,
                }),
                "{bytes:?}"
            );
        }
    }

    #[test]
    fn decodes_alt_prefixed_escape_sequences() {
        for (bytes, code, modifiers) in [
            (b"[A".as_slice(), KeyCode::Up, ALT_MODIFIERS),
            (b"[D", KeyCode::Left, ALT_MODIFIERS),
            (b"[[A", KeyCode::Function(1), ALT_MODIFIERS),
            (b"OP", KeyCode::Function(1), ALT_MODIFIERS),
            (b"[15~", KeyCode::Function(5), ALT_MODIFIERS),
            (b"[3~", KeyCode::Delete, ALT_MODIFIERS),
            (b"[7~", KeyCode::Home, ALT_MODIFIERS),
            (
                b"[1;5A",
                KeyCode::Up,
                Modifiers {
                    shift: false,
                    control: true,
                    alt: true,
                },
            ),
            (
                b"[24^",
                KeyCode::Function(12),
                Modifiers {
                    shift: false,
                    control: true,
                    alt: true,
                },
            ),
        ] {
            assert_eq!(
                decode_alt_escape_sequence_with_capabilities(
                    TerminalCapabilities::default(),
                    bytes
                ),
                Some(TerminalEvent::Key(KeyEvent { code, modifiers })),
                "{bytes:?}"
            );
        }
    }

    #[test]
    fn decodes_alt_prefixed_family_specific_escape_sequences() {
        let freebsd = TerminalCapabilities::freebsd_console();
        for (bytes, code) in [
            (b"[I".as_slice(), KeyCode::PageUp),
            (b"[O", KeyCode::Function(3)),
            (b"[G", KeyCode::PageDown),
        ] {
            assert_eq!(
                decode_alt_escape_sequence_with_capabilities(freebsd, bytes),
                Some(TerminalEvent::Key(KeyEvent {
                    code,
                    modifiers: ALT_MODIFIERS,
                })),
                "{bytes:?}"
            );
        }

        assert_eq!(
            decode_alt_escape_sequence_with_capabilities(TerminalCapabilities::default(), b"[O"),
            None
        );
        assert_eq!(
            decode_alt_escape_sequence_with_capabilities(
                TerminalCapabilities::windows_virtual_terminal(),
                b"[A",
            ),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers: ALT_MODIFIERS,
            }))
        );
    }

    #[test]
    fn alt_prefixed_escape_sequences_ignore_non_key_terminal_events() {
        assert_eq!(
            decode_alt_escape_sequence_with_capabilities(TerminalCapabilities::default(), b"[I"),
            None
        );
        assert_eq!(
            decode_alt_escape_sequence_with_capabilities(
                TerminalCapabilities::default(),
                b"[<0;4;5M"
            ),
            None
        );
    }

    #[cfg(unix)]
    #[test]
    fn ansi_backend_decodes_double_escape_alt_sequences_from_global_table() {
        let mut backend = AnsiBackend::new();

        for (bytes, code) in [
            ([0x1b, 0x1b, b'[', b'A'].as_slice(), KeyCode::Up),
            (
                [0x1b, 0x1b, b'[', b'[', b'A'].as_slice(),
                KeyCode::Function(1),
            ),
            ([0x1b, 0x1b, b'[', b'3', b'~'].as_slice(), KeyCode::Delete),
            ([0x1b, 0x1b, b'O', b'P'].as_slice(), KeyCode::Function(1)),
        ] {
            backend.pending_input.extend(bytes);
            assert_eq!(
                read_backend_event(&mut backend),
                TerminalEvent::Key(KeyEvent {
                    code,
                    modifiers: ALT_MODIFIERS,
                }),
                "{bytes:?}"
            );
            assert!(backend.pending_input.is_empty(), "{bytes:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn ansi_backend_decodes_double_escape_alt_sequences_from_family_table() {
        let mut backend = AnsiBackend::with_capabilities(TerminalCapabilities::freebsd_console());
        let bytes = [0x1b, 0x1b, b'[', b'G'];

        backend.pending_input.extend(bytes);
        assert_eq!(
            read_backend_event(&mut backend),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers: ALT_MODIFIERS,
            }),
            "{bytes:?}"
        );
        assert!(backend.pending_input.is_empty(), "{bytes:?}");
    }

    #[cfg(unix)]
    #[test]
    fn ansi_backend_keeps_double_escape_non_key_sequences_unmodified() {
        let mut backend = AnsiBackend::new();
        backend.pending_input.extend([0x1b, 0x1b, b'[', b'O']);

        assert_eq!(
            read_backend_event(&mut backend),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            backend.pending_input.iter().copied().collect::<Vec<_>>(),
            [0x1b, b'[', b'O']
        );
    }

    #[cfg(unix)]
    #[test]
    fn ansi_backend_preserves_invalid_double_escape_prefixes() {
        let mut backend = AnsiBackend::new();
        backend.pending_input.extend([0x1b, 0x1b, b'x']);

        assert_eq!(
            read_backend_event(&mut backend),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            read_backend_event(&mut backend),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('x'),
                modifiers: ALT_MODIFIERS,
            })
        );
        assert!(backend.pending_input.is_empty());
    }

    #[test]
    fn exact_escape_sequences_can_also_be_longer_prefixes() {
        assert!(is_known_escape_prefix_of_longer(b"[M"));
        assert!(is_known_escape_prefix_of_longer(b"[O"));
        assert!(!is_known_escape_prefix_of_longer(b"[A"));
    }

    #[test]
    fn decodes_alt_modified_bytes() {
        assert_eq!(
            decode_alt_byte(b'f'),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('f'),
                modifiers: Modifiers {
                    shift: false,
                    control: false,
                    alt: true,
                },
            }))
        );
    }

    #[test]
    fn decodes_high_bit_meta_bytes() {
        assert_eq!(
            decode_meta_byte(0x80 | b'q'),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers {
                    shift: false,
                    control: false,
                    alt: true,
                },
            }))
        );
    }

    #[cfg(unix)]
    #[test]
    fn console_backends_decode_high_bit_meta_bytes_before_utf8() {
        let mut backend = AnsiBackend::with_capabilities(TerminalCapabilities::freebsd_console());
        backend.pending_input.extend([0x80 | b'm']);

        assert_eq!(
            read_backend_event(&mut backend),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('m'),
                modifiers: Modifiers {
                    shift: false,
                    control: false,
                    alt: true,
                },
            })
        );
    }

    #[test]
    fn decodes_utf8_characters() {
        assert_eq!(
            decode_text_bytes("ƒ".as_bytes()),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('ƒ'),
                modifiers: Modifiers::default(),
            }))
        );
    }

    #[test]
    fn decodes_alt_modified_utf8_characters() {
        assert_eq!(
            decode_alt_bytes("ƒ".as_bytes()),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('ƒ'),
                modifiers: Modifiers {
                    shift: false,
                    control: false,
                    alt: true,
                },
            }))
        );
    }

    #[test]
    fn decodes_sgr_mouse_press_release_and_move() {
        assert_eq!(
            decode_escape_sequence(b"[<0;4;5M"),
            TerminalEvent::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(3, 4),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<0;4;5m"),
            TerminalEvent::Mouse(MouseEvent::Up {
                button: MouseButton::Left,
                position: Point::new(3, 4),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<2;4;5m"),
            TerminalEvent::Mouse(MouseEvent::Up {
                button: MouseButton::Right,
                position: Point::new(3, 4),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<32;12;9M"),
            TerminalEvent::Mouse(MouseEvent::Drag {
                button: MouseButton::Left,
                position: Point::new(11, 8),
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<35;12;9M"),
            TerminalEvent::Mouse(MouseEvent::Move {
                position: Point::new(11, 8),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<60;12;9M"),
            TerminalEvent::Mouse(MouseEvent::Drag {
                button: MouseButton::Left,
                position: Point::new(11, 8),
                modifiers: Modifiers {
                    shift: true,
                    control: true,
                    alt: true,
                },
            })
        );
    }

    #[test]
    fn decodes_x10_mouse_press() {
        assert_eq!(
            decode_escape_sequence(&[b'[', b'M', 32, 37, 38]),
            TerminalEvent::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(4, 5),
            })
        );
        assert_eq!(
            decode_escape_sequence(&[b'[', b'M', 64, 37, 38]),
            TerminalEvent::Mouse(MouseEvent::Drag {
                button: MouseButton::Left,
                position: Point::new(4, 5),
                modifiers: Modifiers::default(),
            })
        );
    }

    #[test]
    fn decodes_sgr_mouse_wheel_events() {
        assert_eq!(
            decode_escape_sequence(b"[<64;7;3M"),
            TerminalEvent::Mouse(MouseEvent::ScrollUp {
                position: Point::new(6, 2),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<65;7;3M"),
            TerminalEvent::Mouse(MouseEvent::ScrollDown {
                position: Point::new(6, 2),
            })
        );
    }

    #[test]
    fn decodes_shifted_cursor_keys() {
        assert_eq!(
            decode_escape_sequence(b"[1;2D"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers: Modifiers {
                    shift: true,
                    control: false,
                    alt: false,
                },
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[1;2C"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers: Modifiers {
                    shift: true,
                    control: false,
                    alt: false,
                },
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[1;2H"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers: Modifiers {
                    shift: true,
                    control: false,
                    alt: false,
                },
            })
        );
    }

    #[test]
    fn decodes_control_modified_function_key() {
        assert_eq!(
            decode_escape_sequence(b"[15;5~"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers {
                    shift: false,
                    control: true,
                    alt: false,
                },
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[15^"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers {
                    shift: false,
                    control: true,
                    alt: false,
                },
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[1;5Q"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(2),
                modifiers: Modifiers {
                    shift: false,
                    control: true,
                    alt: false,
                },
            })
        );
    }

    #[test]
    fn escape_completion_waits_for_arrow_and_mouse_terminators() {
        assert!(is_known_escape_prefix(b"["));
        assert!(is_known_escape_prefix(b"O"));
        assert!(is_known_escape_prefix(b"[<0;4;5"));
        assert!(is_known_escape_prefix(b"[1;2"));
        assert!(is_known_escape_prefix(b"[21"));
        assert!(is_known_escape_prefix(b"[1;5Q"));
        assert!(is_known_escape_prefix(b"[I"));
        assert!(is_known_escape_prefix(b"[O"));
        assert_eq!(
            decode_known_escape_sequence(b"[A"),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers: Modifiers::default(),
            }))
        );
        assert!(decode_known_escape_sequence(b"[3~").is_some());
        assert!(decode_known_escape_sequence(b"[<0;4;5M").is_some());
    }

    #[test]
    fn memory_input_driver_timeout_returns_none_when_queue_is_empty() {
        let mut input = MemoryInputDriver::default();

        let event = input
            .read_event_timeout(Duration::from_millis(250))
            .expect("timed memory waits should not fail");

        assert_eq!(event, None);
    }
}
