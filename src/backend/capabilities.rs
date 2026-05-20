use std::env;

/// Broad terminal family selected by detection or by an embedding host.
///
/// The value is intentionally coarse. Detailed behavior still belongs in
/// [`TerminalCapabilities`], but this gives future Linux console, FreeBSD
/// console, and Windows drivers a stable place in the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TerminalFamily {
    /// A POSIX pseudo-terminal or serial-style terminal using escape sequences.
    #[default]
    PosixTerminal,
    /// The Linux virtual console.
    LinuxConsole,
    /// The FreeBSD system console.
    FreeBsdConsole,
    /// Windows console with virtual-terminal escape processing enabled.
    WindowsVirtualTerminal,
    /// Windows console driven through native Console API events/output.
    WindowsNativeConsole,
    /// A terminal family that has not been classified yet.
    Unknown,
}

/// Maximum color detail the terminal output path should assume.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TerminalColorMode {
    Monochrome,
    Ansi16,
    Ansi256,
    #[default]
    TrueColor,
}

/// Preferred way to render non-ASCII frame and text glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TerminalGlyphMode {
    /// Render UTF-8 directly.
    #[default]
    Unicode,
    /// Use the terminal alternate character set for line drawing where needed.
    AlternateCharacterSet,
    /// Use a CP437-style console/codepage mapping where available.
    CodePage437,
    /// Fall back to plain ASCII approximations.
    Ascii,
}

/// Mouse tracking level requested for terminal input sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TerminalMouseTrackingMode {
    /// Report button presses and releases only.
    ButtonOnly,
    /// Report button presses/releases plus movement while a button is held.
    Drag,
    /// Report all pointer movement, including hover movement with no button.
    #[default]
    AllMotion,
}

/// Why terminal capability autodetection selected a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalDetectionKind {
    /// No `TERM` value was available.
    MissingTerm,
    /// `TERM=dumb`, treated as a true low-feature terminal.
    Dumb,
    /// Linux virtual console.
    LinuxConsole,
    /// FreeBSD console family such as `cons25`.
    FreeBsdConsole,
    /// Basic ANSI/VT-style terminal without xterm-private feature assumptions.
    BasicAnsi,
    /// Modern xterm-compatible terminal profile.
    XtermLike,
}

/// Inspectable result of terminal environment detection.
///
/// Application startup should normally use the built-in autodetecting host
/// driver rather than inspecting this directly. The value exists so tests,
/// diagnostics, and future terminfo/probe work can explain what was detected
/// and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalDetection {
    pub term: String,
    pub color_term: String,
    pub locale: String,
    pub kind: TerminalDetectionKind,
    pub capabilities: TerminalCapabilities,
}

impl TerminalDetection {
    #[must_use]
    pub fn from_environment() -> Self {
        let term = env::var("TERM").unwrap_or_default();
        let color_term = env::var("COLORTERM").unwrap_or_default();
        let locale = env::var("LC_ALL")
            .or_else(|_| env::var("LC_CTYPE"))
            .or_else(|_| env::var("LANG"))
            .unwrap_or_default();

        Self::from_values(term, color_term, locale)
    }

    #[must_use]
    pub fn from_values(
        term: impl Into<String>,
        color_term: impl Into<String>,
        locale: impl Into<String>,
    ) -> Self {
        let term = term.into();
        let color_term = color_term.into();
        let locale = locale.into();
        let term_lower = term.to_ascii_lowercase();
        let kind = if term_lower.is_empty() {
            TerminalDetectionKind::MissingTerm
        } else if term_lower == "dumb" {
            TerminalDetectionKind::Dumb
        } else if term_lower == "linux" {
            TerminalDetectionKind::LinuxConsole
        } else if term_lower.starts_with("cons") || term_lower.starts_with("freebsd") {
            TerminalDetectionKind::FreeBsdConsole
        } else if term_lower.starts_with("vt")
            || term_lower == "ansi"
            || term_lower == "pcansi"
            || term_lower == "wyse"
        {
            TerminalDetectionKind::BasicAnsi
        } else {
            TerminalDetectionKind::XtermLike
        };
        let capabilities = capabilities_for_detection(kind, &term_lower, &color_term, &locale);

        Self {
            term,
            color_term,
            locale,
            kind,
            capabilities,
        }
    }
}

/// Capabilities discovered from the environment, terminfo, probes, or a host.
///
/// This is the long-term seam between the retained UI and concrete terminal
/// drivers. The current ANSI backend still uses optimistic xterm-like defaults;
/// future milestones can replace individual assumptions without changing the
/// public driver traits. Non-terminal hosts do not need to use this type at
/// all: embedded systems, GUI frontends, or tests can implement driver traits
/// directly and map their own devices into events and retained surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TerminalCapabilities {
    pub family: TerminalFamily,
    pub color_mode: TerminalColorMode,
    pub glyph_mode: TerminalGlyphMode,
    pub cursor_shape: bool,
    pub focus_reporting: bool,
    pub mouse_reporting: bool,
    pub mouse_drag_reporting: bool,
    pub mouse_all_motion_reporting: bool,
    pub sgr_mouse: bool,
    pub bracketed_paste: bool,
    pub alternate_screen: bool,
    pub autowrap_control: bool,
    pub cursor_visibility: bool,
}

impl TerminalCapabilities {
    #[must_use]
    pub const fn xterm_like() -> Self {
        Self {
            family: TerminalFamily::PosixTerminal,
            color_mode: TerminalColorMode::TrueColor,
            glyph_mode: TerminalGlyphMode::Unicode,
            cursor_shape: true,
            focus_reporting: true,
            mouse_reporting: true,
            mouse_drag_reporting: true,
            mouse_all_motion_reporting: true,
            sgr_mouse: true,
            bracketed_paste: true,
            alternate_screen: false,
            autowrap_control: true,
            cursor_visibility: true,
        }
    }

    #[must_use]
    pub const fn basic_ansi(family: TerminalFamily) -> Self {
        Self {
            family,
            color_mode: TerminalColorMode::Ansi16,
            glyph_mode: TerminalGlyphMode::Unicode,
            cursor_shape: false,
            focus_reporting: false,
            mouse_reporting: false,
            mouse_drag_reporting: false,
            mouse_all_motion_reporting: false,
            sgr_mouse: false,
            bracketed_paste: false,
            alternate_screen: false,
            autowrap_control: false,
            cursor_visibility: false,
        }
    }

    #[must_use]
    pub const fn linux_console() -> Self {
        Self {
            family: TerminalFamily::LinuxConsole,
            glyph_mode: TerminalGlyphMode::CodePage437,
            ..Self::basic_ansi(TerminalFamily::LinuxConsole)
        }
    }

    #[must_use]
    pub const fn freebsd_console() -> Self {
        Self {
            family: TerminalFamily::FreeBsdConsole,
            glyph_mode: TerminalGlyphMode::AlternateCharacterSet,
            ..Self::basic_ansi(TerminalFamily::FreeBsdConsole)
        }
    }

    #[must_use]
    pub const fn vt100() -> Self {
        Self::basic_ansi(TerminalFamily::Unknown)
    }

    #[must_use]
    pub const fn unknown() -> Self {
        Self::basic_ansi(TerminalFamily::Unknown)
    }

    #[must_use]
    pub fn from_environment() -> Self {
        TerminalDetection::from_environment().capabilities
    }

    #[must_use]
    pub const fn with_family(mut self, family: TerminalFamily) -> Self {
        self.family = family;
        self
    }

    #[must_use]
    pub const fn with_color_mode(mut self, color_mode: TerminalColorMode) -> Self {
        self.color_mode = color_mode;
        self
    }

    #[must_use]
    pub const fn with_glyph_mode(mut self, glyph_mode: TerminalGlyphMode) -> Self {
        self.glyph_mode = glyph_mode;
        self
    }

    #[must_use]
    pub const fn with_cursor_shape(mut self, cursor_shape: bool) -> Self {
        self.cursor_shape = cursor_shape;
        self
    }

    #[must_use]
    pub const fn with_focus_reporting(mut self, focus_reporting: bool) -> Self {
        self.focus_reporting = focus_reporting;
        self
    }

    #[must_use]
    pub const fn with_mouse_reporting(mut self, mouse_reporting: bool) -> Self {
        self.mouse_reporting = mouse_reporting;
        self
    }

    #[must_use]
    pub const fn with_mouse_drag_reporting(mut self, mouse_drag_reporting: bool) -> Self {
        self.mouse_drag_reporting = mouse_drag_reporting;
        self
    }

    #[must_use]
    pub const fn with_mouse_all_motion_reporting(
        mut self,
        mouse_all_motion_reporting: bool,
    ) -> Self {
        self.mouse_all_motion_reporting = mouse_all_motion_reporting;
        self
    }

    #[must_use]
    pub const fn with_sgr_mouse(mut self, sgr_mouse: bool) -> Self {
        self.sgr_mouse = sgr_mouse;
        self
    }

    #[must_use]
    pub const fn with_bracketed_paste(mut self, bracketed_paste: bool) -> Self {
        self.bracketed_paste = bracketed_paste;
        self
    }

    #[must_use]
    pub const fn with_alternate_screen(mut self, alternate_screen: bool) -> Self {
        self.alternate_screen = alternate_screen;
        self
    }

    #[must_use]
    pub const fn with_autowrap_control(mut self, autowrap_control: bool) -> Self {
        self.autowrap_control = autowrap_control;
        self
    }

    #[must_use]
    pub const fn with_cursor_visibility(mut self, cursor_visibility: bool) -> Self {
        self.cursor_visibility = cursor_visibility;
        self
    }
}

#[cfg(test)]
pub(super) fn terminal_capabilities_from_values(
    term: &str,
    color_term: &str,
    lang: &str,
) -> TerminalCapabilities {
    TerminalDetection::from_values(term, color_term, lang).capabilities
}

fn capabilities_for_detection(
    kind: TerminalDetectionKind,
    term_lower: &str,
    color_term: &str,
    locale: &str,
) -> TerminalCapabilities {
    let mut capabilities = match kind {
        TerminalDetectionKind::MissingTerm | TerminalDetectionKind::Dumb => {
            TerminalCapabilities::unknown()
        }
        TerminalDetectionKind::LinuxConsole => TerminalCapabilities::linux_console(),
        TerminalDetectionKind::FreeBsdConsole => TerminalCapabilities::freebsd_console(),
        TerminalDetectionKind::BasicAnsi => TerminalCapabilities::vt100(),
        TerminalDetectionKind::XtermLike => TerminalCapabilities::xterm_like(),
    };

    let color_term_lower = color_term.to_ascii_lowercase();
    capabilities.color_mode = if kind == TerminalDetectionKind::Dumb {
        TerminalColorMode::Monochrome
    } else if color_term_lower.contains("truecolor") || color_term_lower.contains("24bit") {
        TerminalColorMode::TrueColor
    } else if term_lower.contains("256color") {
        TerminalColorMode::Ansi256
    } else {
        TerminalColorMode::Ansi16
    };

    let lang_upper = locale.to_ascii_uppercase();
    if !lang_upper.contains("UTF-8") && !lang_upper.contains("UTF8") {
        capabilities.glyph_mode = match capabilities.family {
            TerminalFamily::LinuxConsole => TerminalGlyphMode::CodePage437,
            _ => TerminalGlyphMode::AlternateCharacterSet,
        };
    }

    capabilities
}

impl Default for TerminalCapabilities {
    fn default() -> Self {
        Self::xterm_like()
    }
}

/// Session features the built-in terminal drivers should enable while active.
///
/// Capabilities describe what the terminal can do; options describe what this
/// application run wants to turn on. Keeping them separate matters for future
/// conservative modes and for native console drivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TerminalSessionOptions {
    pub raw_mode: bool,
    pub mouse_reporting: bool,
    pub mouse_tracking: TerminalMouseTrackingMode,
    pub focus_reporting: bool,
    pub bracketed_paste: bool,
    pub resize_reporting: bool,
    pub hide_cursor: bool,
    pub set_cursor_shape: bool,
    pub clear_on_finish: bool,
    pub alternate_screen: bool,
    pub disable_autowrap: bool,
}

impl TerminalSessionOptions {
    #[must_use]
    pub const fn interactive() -> Self {
        Self {
            raw_mode: true,
            mouse_reporting: true,
            mouse_tracking: TerminalMouseTrackingMode::AllMotion,
            focus_reporting: true,
            bracketed_paste: true,
            resize_reporting: true,
            hide_cursor: true,
            set_cursor_shape: true,
            clear_on_finish: true,
            alternate_screen: false,
            disable_autowrap: true,
        }
    }
}

impl Default for TerminalSessionOptions {
    fn default() -> Self {
        Self::interactive()
    }
}
