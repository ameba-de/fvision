//! Driver abstractions and built-in ANSI terminal drivers.
//!
//! The widget/runtime layer works only with normalized [`Event`] values and a
//! retained [`Surface`]. Input and output are therefore replaceable: a client
//! can keep the default ANSI terminal drivers, swap in a graphical host that
//! emulates an FVision screen, or map the same UI onto an embedded display and a
//! handful of hardware buttons.
#![cfg_attr(not(any(unix, windows)), allow(dead_code))]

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
#[cfg(any(unix, test))]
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
    write_style_with_profile_and_table, write_style_with_profile_table_and_policy,
};
pub use control::{TerminalControlProfile, TerminalSessionControl, TerminalSessionPlan};
#[cfg(test)]
use glyph::{
    TerminalOutputGlyph, one_code_unit_cell_glyph, terminal_output_glyph, write_glyph_with_profile,
};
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

    /// Whether [`Self::read_event_timeout`] returns without blocking beyond
    /// the requested duration.
    ///
    /// The default is deliberately `false`: existing custom and embedded
    /// drivers often implement only the blocking read, and the default
    /// timeout implementation below delegates to it. The application uses
    /// timed reads for resize coalescing only when a driver opts in here.
    fn supports_event_timeout(&self) -> bool {
        false
    }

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

/// A replaceable renderer for the retained FVision surface.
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

    /// Replaces the visible output with the host's natural blank resize-safe frame.
    ///
    /// Drivers return `true` only when the visible target was actually
    /// blanked without leaving stale application geometry. The application may
    /// then defer retained relayout until resize input becomes quiet. Custom
    /// displays keep the default `false` result and continue to repaint each
    /// resize immediately.
    fn blank_for_resize(&mut self, size: Size) -> io::Result<bool> {
        let _ = size;
        Ok(false)
    }

    /// Returns the current drawable size of the output target.
    ///
    /// A host may transiently report an empty axis while it is minimized or
    /// not yet ready. The application retains its last usable non-empty size
    /// until a later probe or resize event reports drawable geometry.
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

    fn supports_event_timeout(&self) -> bool {
        true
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
    resize_blank_count: usize,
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
            resize_blank_count: 0,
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
    pub const fn resize_blank_count(&self) -> usize {
        self.resize_blank_count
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

    fn blank_for_resize(&mut self, size: Size) -> io::Result<bool> {
        self.last_surface = Some(Surface::new(size));
        self.last_cursor = None;
        self.resize_blank_count += 1;
        Ok(true)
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
/// This driver repaints the retained FVision surface using ANSI escape sequences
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

    fn supports_event_timeout(&self) -> bool {
        true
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

    fn blank_for_resize(&mut self, size: Size) -> io::Result<bool> {
        let _ = size;
        self.session.blank_for_resize()?;
        Ok(true)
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
#[derive(Debug)]
#[cfg_attr(windows, allow(dead_code))]
pub(crate) struct AnsiBackend {
    last_style: Option<Style>,
    last_surface: Option<Surface>,
    last_cursor_position: Option<Point>,
    last_render_metrics: RenderMetrics,
    total_render_metrics: RenderMetrics,
    pending_input: VecDeque<u8>,
    pending_events: VecDeque<TerminalEvent>,
    #[cfg(unix)]
    freebsd_console_input: freebsd_console::FreeBsdConsoleInputState,
    #[cfg(target_os = "linux")]
    linux_console_input: linux_console::LinuxConsoleInputState,
    #[cfg(target_os = "linux")]
    linux_console_function_keymap: Option<Option<linux_console::LinuxConsoleFunctionKeyMap>>,
    last_known_size: Option<Size>,
    capabilities: TerminalCapabilities,
    color_table_16: crate::core::ColorTable16,
    preserve_ansi16_slots: bool,
    ansi16_color_policy: color::Ansi16ColorPolicy,
}

impl Default for AnsiBackend {
    fn default() -> Self {
        Self::with_capabilities(TerminalCapabilities::default())
    }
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
            #[cfg(unix)]
            freebsd_console_input: freebsd_console::FreeBsdConsoleInputState::default(),
            #[cfg(target_os = "linux")]
            linux_console_input: linux_console::LinuxConsoleInputState::default(),
            #[cfg(target_os = "linux")]
            linux_console_function_keymap: None,
            last_known_size: None,
            capabilities,
            color_table_16: color::ANSI16_COLOR_TABLE,
            preserve_ansi16_slots: false,
            ansi16_color_policy: color::Ansi16ColorPolicy::Direct,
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
        if self.capabilities == capabilities {
            return;
        }
        self.capabilities = capabilities;
        self.color_table_16 = color::ANSI16_COLOR_TABLE;
        self.preserve_ansi16_slots = false;
        self.ansi16_color_policy = color::Ansi16ColorPolicy::Direct;
        self.invalidate_render_cache();
        #[cfg(target_os = "linux")]
        {
            self.linux_console_function_keymap = None;
        }
    }

    #[cfg(any(target_os = "linux", test))]
    fn set_color_table_16(
        &mut self,
        color_table: crate::core::ColorTable16,
        preserve_ansi16_slots: bool,
    ) {
        self.set_ansi16_output(
            color_table,
            preserve_ansi16_slots,
            color::Ansi16ColorPolicy::Direct,
        );
    }

    fn set_ansi16_output(
        &mut self,
        color_table: crate::core::ColorTable16,
        preserve_ansi16_slots: bool,
        ansi16_color_policy: color::Ansi16ColorPolicy,
    ) {
        if self.color_table_16 != color_table
            || self.preserve_ansi16_slots != preserve_ansi16_slots
            || self.ansi16_color_policy != ansi16_color_policy
        {
            self.color_table_16 = color_table;
            self.preserve_ansi16_slots = preserve_ansi16_slots;
            self.ansi16_color_policy = ansi16_color_policy;
            self.invalidate_render_cache();
        }
    }

    fn configure_fixed_ansi16_output(&mut self, requested: Option<crate::core::ColorTable16>) {
        if self.capabilities.family != TerminalFamily::FreeBsdConsole
            || self.capabilities.color_mode != TerminalColorMode::Ansi16
        {
            return;
        }

        if requested == Some(crate::core::DARK_COLOR_TABLE_16) {
            self.set_ansi16_output(
                crate::core::DARK_COLOR_TABLE_16,
                true,
                color::Ansi16ColorPolicy::FreeBsdDark,
            );
        } else {
            self.set_ansi16_output(
                color::ANSI16_COLOR_TABLE,
                false,
                color::Ansi16ColorPolicy::Direct,
            );
        }
    }

    #[cfg(unix)]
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
mod tests;
