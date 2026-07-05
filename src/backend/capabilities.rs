use std::env;
#[cfg(unix)]
use std::{ffi::CStr, os::fd::RawFd};
#[cfg(target_os = "linux")]
use std::{fs, os::unix::fs::FileTypeExt, path::Path};

use super::terminfo;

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

impl TerminalFamily {
    /// Whether this family names a platform console rather than a terminal emulator family.
    #[must_use]
    pub const fn is_platform_console(self) -> bool {
        matches!(
            self,
            Self::LinuxConsole
                | Self::FreeBsdConsole
                | Self::WindowsVirtualTerminal
                | Self::WindowsNativeConsole
        )
    }

    /// Whether this family is driven through native console APIs instead of escape sequences.
    #[must_use]
    pub const fn uses_native_console_api(self) -> bool {
        matches!(self, Self::WindowsNativeConsole)
    }

    /// Whether the built-in terminal model expects ANSI/VT-style escape sequences.
    ///
    /// Non-terminal hosts such as embedded displays do not need this model at
    /// all; they should implement the driver traits directly.
    #[must_use]
    pub const fn uses_escape_sequences(self) -> bool {
        !self.uses_native_console_api()
    }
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
    /// Windows console host with virtual-terminal escape processing enabled.
    WindowsVirtualTerminal,
    /// A named profile was forced through `FVISION_TERMINAL_PROFILE`.
    ForcedProfile(TerminalProfile),
}

impl TerminalDetectionKind {
    /// Returns the forced diagnostic profile, if this detection came from one.
    #[must_use]
    pub const fn forced_profile(self) -> Option<TerminalProfile> {
        match self {
            Self::ForcedProfile(profile) => Some(profile),
            Self::MissingTerm
            | Self::Dumb
            | Self::LinuxConsole
            | Self::FreeBsdConsole
            | Self::BasicAnsi
            | Self::XtermLike
            | Self::WindowsVirtualTerminal => None,
        }
    }

    /// Whether this detection came from a forced diagnostic profile.
    #[must_use]
    pub const fn is_forced_profile(self) -> bool {
        self.forced_profile().is_some()
    }

    /// Whether this detection names a platform-console-oriented profile.
    #[must_use]
    pub const fn is_platform_console(self) -> bool {
        matches!(
            self,
            Self::LinuxConsole
                | Self::FreeBsdConsole
                | Self::WindowsVirtualTerminal
                | Self::ForcedProfile(TerminalProfile::LinuxConsole)
                | Self::ForcedProfile(TerminalProfile::FreeBsdConsole)
        )
    }

    /// Whether the detection is expected to understand xterm-private controls.
    #[must_use]
    pub const fn is_xterm_compatible(self) -> bool {
        matches!(
            self,
            Self::XtermLike
                | Self::WindowsVirtualTerminal
                | Self::ForcedProfile(TerminalProfile::XtermLike)
        )
    }
}

/// Which capability source populated the final terminal capabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalCapabilitySourceKind {
    /// A recognized diagnostic profile override supplied exact capabilities.
    ForcedProfile,
    /// A runtime device probe identified the active platform console.
    RuntimeProbe,
    /// A compiled terminfo entry supplied conservative capability facts.
    Terminfo,
    /// The built-in heuristic fallback supplied capabilities.
    Heuristic,
}

/// Low-level runtime facts inspected alongside environment-based detection.
///
/// These are intentionally diagnostic and conservative. They can identify
/// concrete platform consoles such as Linux virtual consoles or FreeBSD
/// `ttyv*` devices, but custom hosts should still bypass terminal detection
/// entirely with their own drivers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct TerminalRuntimeProbe {
    pub stdin_tty: Option<String>,
    pub stdout_tty: Option<String>,
    pub stderr_tty: Option<String>,
    pub platform_console: Option<TerminalFamily>,
    pub gpm_control_socket_available: bool,
}

impl TerminalRuntimeProbe {
    #[must_use]
    pub fn from_environment() -> Self {
        runtime_probe_from_environment()
    }

    #[must_use]
    pub const fn is_platform_console(&self) -> bool {
        self.platform_console.is_some()
    }

    #[must_use]
    pub const fn supports_gpm_mouse(&self) -> bool {
        self.gpm_control_socket_available
    }
}

/// Named terminal profiles that can be selected explicitly for diagnostics.
///
/// Normal applications should rely on autodetection. These names exist so tests
/// and developers can force conservative paths such as VT100 or console-style
/// behavior on a modern terminal without changing application startup code.
/// Profile names also accept common `TERM`-style spellings for the same broad
/// families, for example `pcansi`, `cons25w`, or `alacritty`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalProfile {
    XtermLike,
    Vt100,
    LinuxConsole,
    FreeBsdConsole,
    Dumb,
}

/// Parsed state of `FVISION_TERMINAL_PROFILE`.
///
/// Empty or whitespace-only raw values are treated as [`Self::Unset`]. Other
/// unrecognized values are preserved so diagnostics can report likely typos.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TerminalProfileOverride {
    Unset,
    Recognized {
        raw: Option<String>,
        profile: TerminalProfile,
    },
    Unrecognized {
        raw: String,
    },
}

impl TerminalProfileOverride {
    #[must_use]
    pub fn from_raw(raw: Option<String>) -> Self {
        match raw {
            Some(raw) if raw.trim().is_empty() => Self::Unset,
            Some(raw) => TerminalProfile::from_name(&raw).map_or(
                Self::Unrecognized { raw: raw.clone() },
                |profile| Self::Recognized {
                    raw: Some(raw),
                    profile,
                },
            ),
            None => Self::Unset,
        }
    }

    #[must_use]
    pub const fn profile(&self) -> Option<TerminalProfile> {
        match self {
            Self::Recognized { profile, .. } => Some(*profile),
            Self::Unset | Self::Unrecognized { .. } => None,
        }
    }
}

impl TerminalProfile {
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let normalized = name
            .trim()
            .to_ascii_lowercase()
            .replace(['-', '_', ' '], "");
        profile_from_normalized_profile_name(&normalized)
            .or_else(|| profile_from_normalized_common_term_alias(&normalized))
            .or_else(|| profile_from_known_term_alias(&name.trim().to_ascii_lowercase()))
    }
}

fn profile_from_normalized_profile_name(normalized: &str) -> Option<TerminalProfile> {
    match normalized {
        "xtermlike" | "xtermcolor" | "xterm256" | "xtermtruecolor" => {
            Some(TerminalProfile::XtermLike)
        }
        "basic" | "basicansi" => Some(TerminalProfile::Vt100),
        "linuxconsole" | "linuxbasic" | "linuxvt" => Some(TerminalProfile::LinuxConsole),
        "freebsdconsole" | "freebsdvt" => Some(TerminalProfile::FreeBsdConsole),
        "unknown" | "monochrome" => Some(TerminalProfile::Dumb),
        _ => None,
    }
}

fn profile_from_normalized_common_term_alias(normalized: &str) -> Option<TerminalProfile> {
    match normalized {
        "xterm"
        | "xterm256color"
        | "rxvt"
        | "rxvtunicode"
        | "rxvtunicode256color"
        | "screen"
        | "screen256color"
        | "tmux"
        | "tmux256color"
        | "eterm"
        | "gnome"
        | "gnome256color"
        | "st"
        | "st256color"
        | "vte"
        | "vte256color"
        | "konsole"
        | "putty"
        | "mintty"
        | "alacritty"
        | "contour"
        | "foot"
        | "kitty"
        | "xtermkitty"
        | "wezterm" => Some(TerminalProfile::XtermLike),
        "vt" | "vt100" | "vt102" | "vt220" | "vt320" | "ansi" | "pcansi" | "wyse" => {
            Some(TerminalProfile::Vt100)
        }
        "linux" | "linux16color" => Some(TerminalProfile::LinuxConsole),
        "freebsd" | "cons" | "cons25" | "cons25w" | "cons25m" => {
            Some(TerminalProfile::FreeBsdConsole)
        }
        "dumb" => Some(TerminalProfile::Dumb),
        _ => None,
    }
}

fn profile_from_known_term_alias(term_lower: &str) -> Option<TerminalProfile> {
    if term_lower == "dumb" {
        Some(TerminalProfile::Dumb)
    } else if is_linux_console_term(term_lower) {
        Some(TerminalProfile::LinuxConsole)
    } else if is_freebsd_console_term(term_lower) {
        Some(TerminalProfile::FreeBsdConsole)
    } else if is_vt_style_term(term_lower)
        || term_lower == "ansi"
        || term_lower == "pcansi"
        || term_lower == "wyse"
    {
        Some(TerminalProfile::Vt100)
    } else if is_known_xterm_like_term(term_lower) {
        Some(TerminalProfile::XtermLike)
    } else {
        None
    }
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
    pub profile_override_raw: Option<String>,
    pub profile_override_status: TerminalProfileOverride,
    pub profile_override: Option<TerminalProfile>,
    pub capability_source: TerminalCapabilitySourceKind,
    pub runtime_probe: TerminalRuntimeProbe,
    /// Whether a compiled terminfo entry was available before source selection.
    ///
    /// This can be true even when [`Self::capability_source`] is not
    /// [`TerminalCapabilitySourceKind::Terminfo`], for example when a forced
    /// diagnostic profile wins or when xterm-like paths intentionally keep
    /// their current heuristic profile until active probes/config exist.
    pub terminfo_available: bool,
    pub capabilities: TerminalCapabilities,
}

impl TerminalDetection {
    /// Whether this detection came from a forced diagnostic profile.
    #[must_use]
    pub const fn is_forced_profile(&self) -> bool {
        self.kind.is_forced_profile()
    }

    /// Whether this detection names a platform-console-oriented profile.
    #[must_use]
    pub const fn is_platform_console(&self) -> bool {
        self.kind.is_platform_console() || self.capabilities.family.is_platform_console()
    }

    /// Whether the selected profile is expected to understand xterm-private controls.
    #[must_use]
    pub const fn is_xterm_compatible(&self) -> bool {
        self.kind.is_xterm_compatible()
    }

    /// Whether the built-in terminal model expects ANSI/VT-style escape sequences.
    ///
    /// Custom hosts with their own I/O path should not force themselves
    /// through terminal detection just to answer this question.
    #[must_use]
    pub const fn uses_escape_sequences(&self) -> bool {
        self.capabilities.family.uses_escape_sequences()
    }

    #[must_use]
    pub fn from_environment() -> Self {
        Self::from_environment_for_family(TerminalFamily::PosixTerminal)
    }

    /// Builds detection from process environment values for a known terminal family.
    ///
    /// This is mainly for built-in terminal hosts. Custom non-terminal hosts
    /// should generally implement [`crate::driver::InputDriver`] and
    /// [`crate::driver::OutputDriver`] directly instead of pretending to be a
    /// terminal.
    #[must_use]
    pub fn from_environment_for_family(default_family: TerminalFamily) -> Self {
        let term = env::var("TERM").unwrap_or_default();
        let color_term = env::var("COLORTERM").unwrap_or_default();
        let locale = env::var("LC_ALL")
            .or_else(|_| env::var("LC_CTYPE"))
            .or_else(|_| env::var("LANG"))
            .unwrap_or_default();
        let profile_override = env::var("FVISION_TERMINAL_PROFILE").ok();
        let runtime_probe = TerminalRuntimeProbe::from_environment();

        let mut detector = TerminalDetector::new(
            term,
            color_term,
            locale,
            TerminalProfileOverride::from_raw(profile_override),
            default_family,
        )
        .with_runtime_probe(runtime_probe);
        if let Some(evidence) = terminfo::evidence_for_term(&detector.term) {
            detector = detector.with_terminfo_evidence(evidence);
        }
        detector.detect()
    }

    /// Builds detection from explicit environment-like values for a POSIX terminal.
    #[must_use]
    pub fn from_values(
        term: impl Into<String>,
        color_term: impl Into<String>,
        locale: impl Into<String>,
    ) -> Self {
        Self::from_values_for_family(term, color_term, locale, TerminalFamily::PosixTerminal)
    }

    /// Builds detection from explicit environment-like values for a known terminal family.
    #[must_use]
    pub fn from_values_for_family(
        term: impl Into<String>,
        color_term: impl Into<String>,
        locale: impl Into<String>,
        default_family: TerminalFamily,
    ) -> Self {
        Self::from_values_with_profile_override_status_for_family(
            term,
            color_term,
            locale,
            TerminalProfileOverride::Unset,
            default_family,
        )
    }

    /// Builds a detection result with a parsed diagnostic profile override.
    ///
    /// Use this when tests or callers already have a [`TerminalProfile`]. To
    /// preserve and report the original environment string, use
    /// [`Self::from_values_with_raw_profile_override`] instead.
    #[must_use]
    pub fn from_values_with_profile_override(
        term: impl Into<String>,
        color_term: impl Into<String>,
        locale: impl Into<String>,
        profile_override: Option<TerminalProfile>,
    ) -> Self {
        Self::from_values_with_profile_override_for_family(
            term,
            color_term,
            locale,
            profile_override,
            TerminalFamily::PosixTerminal,
        )
    }

    /// Builds a detection result with a parsed diagnostic profile override for a known family.
    #[must_use]
    pub fn from_values_with_profile_override_for_family(
        term: impl Into<String>,
        color_term: impl Into<String>,
        locale: impl Into<String>,
        profile_override: Option<TerminalProfile>,
        default_family: TerminalFamily,
    ) -> Self {
        Self::from_values_with_profile_override_status_for_family(
            term,
            color_term,
            locale,
            profile_override
                .map(|profile| TerminalProfileOverride::Recognized { raw: None, profile })
                .unwrap_or(TerminalProfileOverride::Unset),
            default_family,
        )
    }

    /// Builds a detection result with the raw diagnostic profile override.
    ///
    /// This mirrors `FVISION_TERMINAL_PROFILE` handling and records
    /// unrecognized values as [`TerminalProfileOverride::Unrecognized`].
    #[must_use]
    pub fn from_values_with_raw_profile_override(
        term: impl Into<String>,
        color_term: impl Into<String>,
        locale: impl Into<String>,
        profile_override: Option<String>,
    ) -> Self {
        Self::from_values_with_raw_profile_override_for_family(
            term,
            color_term,
            locale,
            profile_override,
            TerminalFamily::PosixTerminal,
        )
    }

    /// Builds a detection result with a raw diagnostic profile override for a known family.
    #[must_use]
    pub fn from_values_with_raw_profile_override_for_family(
        term: impl Into<String>,
        color_term: impl Into<String>,
        locale: impl Into<String>,
        profile_override: Option<String>,
        default_family: TerminalFamily,
    ) -> Self {
        Self::from_values_with_profile_override_status_for_family(
            term,
            color_term,
            locale,
            TerminalProfileOverride::from_raw(profile_override),
            default_family,
        )
    }

    fn from_values_with_profile_override_status_for_family(
        term: impl Into<String>,
        color_term: impl Into<String>,
        locale: impl Into<String>,
        profile_override_status: TerminalProfileOverride,
        default_family: TerminalFamily,
    ) -> Self {
        TerminalDetector::new(
            term,
            color_term,
            locale,
            profile_override_status,
            default_family,
        )
        .detect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TerminalDetector {
    term: String,
    color_term: String,
    locale: String,
    profile_override_status: TerminalProfileOverride,
    default_family: TerminalFamily,
    terminfo_evidence: Option<TerminfoEvidence>,
    runtime_probe: TerminalRuntimeProbe,
}

impl TerminalDetector {
    pub(super) fn new(
        term: impl Into<String>,
        color_term: impl Into<String>,
        locale: impl Into<String>,
        profile_override_status: TerminalProfileOverride,
        default_family: TerminalFamily,
    ) -> Self {
        Self {
            term: term.into(),
            color_term: color_term.into(),
            locale: locale.into(),
            profile_override_status,
            default_family,
            terminfo_evidence: None,
            runtime_probe: TerminalRuntimeProbe::default(),
        }
    }

    pub(super) const fn with_terminfo_evidence(mut self, evidence: TerminfoEvidence) -> Self {
        self.terminfo_evidence = Some(evidence);
        self
    }

    pub(super) fn with_runtime_probe(mut self, runtime_probe: TerminalRuntimeProbe) -> Self {
        self.runtime_probe = runtime_probe;
        self
    }

    pub(super) fn detect(self) -> TerminalDetection {
        let profile_override_raw = self.profile_override_raw();
        let profile_override = self.profile_override_status.profile();
        let term_lower = self.term.trim().to_ascii_lowercase();
        let terminfo_available = self.terminfo_evidence.is_some();
        let source = self.capability_source(&term_lower, profile_override);
        let kind = source.kind();
        let capability_source = source.source_kind();
        let mut capabilities = source.capabilities(
            &term_lower,
            &self.color_term,
            &self.locale,
            self.default_family,
        );
        if self.runtime_probe.gpm_control_socket_available
            && matches!(capabilities.family, TerminalFamily::LinuxConsole)
        {
            capabilities.mouse_reporting = true;
            capabilities.mouse_drag_reporting = true;
            capabilities.mouse_all_motion_reporting = true;
        }

        TerminalDetection {
            term: self.term,
            color_term: self.color_term,
            locale: self.locale,
            kind,
            profile_override_raw,
            profile_override_status: self.profile_override_status,
            profile_override,
            capability_source,
            runtime_probe: self.runtime_probe,
            terminfo_available,
            capabilities,
        }
    }

    fn profile_override_raw(&self) -> Option<String> {
        match &self.profile_override_status {
            TerminalProfileOverride::Recognized { raw, .. } => raw.clone(),
            TerminalProfileOverride::Unrecognized { raw } => Some(raw.clone()),
            TerminalProfileOverride::Unset => None,
        }
    }

    fn capability_source(
        &self,
        term_lower: &str,
        profile_override: Option<TerminalProfile>,
    ) -> TerminalCapabilitySource {
        if let Some(profile) = profile_override {
            TerminalCapabilitySource::ForcedProfile(profile)
        } else if let Some(kind) = self.runtime_detection_kind() {
            TerminalCapabilitySource::RuntimeProbe(kind)
        } else if let Some(evidence) = self.terminfo_evidence {
            let kind = self.heuristic_detection_kind(term_lower);
            if kind_uses_terminfo_evidence(kind) {
                TerminalCapabilitySource::Terminfo { kind, evidence }
            } else {
                TerminalCapabilitySource::Heuristic(kind)
            }
        } else {
            TerminalCapabilitySource::Heuristic(self.heuristic_detection_kind(term_lower))
        }
    }

    fn runtime_detection_kind(&self) -> Option<TerminalDetectionKind> {
        match self.runtime_probe.platform_console {
            Some(TerminalFamily::LinuxConsole) => Some(TerminalDetectionKind::LinuxConsole),
            Some(TerminalFamily::FreeBsdConsole) => Some(TerminalDetectionKind::FreeBsdConsole),
            Some(
                TerminalFamily::PosixTerminal
                | TerminalFamily::WindowsVirtualTerminal
                | TerminalFamily::WindowsNativeConsole
                | TerminalFamily::Unknown,
            )
            | None => None,
        }
    }

    fn heuristic_detection_kind(&self, term_lower: &str) -> TerminalDetectionKind {
        if matches!(self.default_family, TerminalFamily::WindowsVirtualTerminal) {
            TerminalDetectionKind::WindowsVirtualTerminal
        } else if term_lower.is_empty() {
            TerminalDetectionKind::MissingTerm
        } else if term_lower == "dumb" {
            TerminalDetectionKind::Dumb
        } else if is_linux_console_term(term_lower) {
            TerminalDetectionKind::LinuxConsole
        } else if is_freebsd_console_term(term_lower) {
            TerminalDetectionKind::FreeBsdConsole
        } else if is_vt_style_term(term_lower)
            || term_lower == "ansi"
            || term_lower == "pcansi"
            || term_lower == "wyse"
        {
            TerminalDetectionKind::BasicAnsi
        } else if is_known_xterm_like_term(term_lower) {
            TerminalDetectionKind::XtermLike
        } else {
            TerminalDetectionKind::BasicAnsi
        }
    }
}

fn is_vt_style_term(term_lower: &str) -> bool {
    term_lower == "vt"
        || term_lower
            .strip_prefix("vt")
            .is_some_and(|suffix| suffix.starts_with(|ch: char| ch.is_ascii_digit()))
}

fn is_linux_console_term(term_lower: &str) -> bool {
    term_matches_family(term_lower, "linux")
        || term_lower
            .strip_prefix("linux")
            .is_some_and(|suffix| suffix.starts_with(|ch: char| ch.is_ascii_digit()))
}

fn is_freebsd_console_term(term_lower: &str) -> bool {
    term_matches_family(term_lower, "freebsd")
        || term_lower == "cons"
        || term_lower
            .strip_prefix("cons")
            .is_some_and(|suffix| suffix.starts_with(|ch: char| ch.is_ascii_digit()))
}

fn is_known_xterm_like_term(term_lower: &str) -> bool {
    // Keep the core Unix aliases aligned with the Pascal rtl-console
    // terminal_names table where they share the xterm control table.
    [
        "xterm",
        "rxvt",
        "screen",
        "tmux",
        "eterm",
        "gnome",
        "st",
        "vte",
        "konsole",
        "putty",
        "mintty",
        "alacritty",
        "contour",
        "foot",
        "kitty",
        "wezterm",
    ]
    .into_iter()
    .any(|family| term_matches_family(term_lower, family))
}

fn term_matches_family(term_lower: &str, family: &str) -> bool {
    term_lower == family
        || term_lower
            .strip_prefix(family)
            .is_some_and(|suffix| suffix.starts_with(['-', '.']))
}

#[cfg(unix)]
fn runtime_probe_from_environment() -> TerminalRuntimeProbe {
    let stdin_tty = tty_name(libc::STDIN_FILENO);
    let stdout_tty = tty_name(libc::STDOUT_FILENO);
    let stderr_tty = tty_name(libc::STDERR_FILENO);
    let platform_console = platform_console_from_tty_paths(
        stdin_tty.as_deref(),
        stdout_tty.as_deref(),
        stderr_tty.as_deref(),
    );

    TerminalRuntimeProbe {
        stdin_tty,
        stdout_tty,
        stderr_tty,
        platform_console,
        gpm_control_socket_available: gpm_control_socket_available(),
    }
}

#[cfg(not(unix))]
fn runtime_probe_from_environment() -> TerminalRuntimeProbe {
    TerminalRuntimeProbe::default()
}

#[cfg(unix)]
fn tty_name(fd: RawFd) -> Option<String> {
    let mut buffer = vec![0 as libc::c_char; 256];
    // SAFETY: `buffer` is writable C-char storage and `ttyname_r` writes a
    // null-terminated path on success or returns an error we map to `None`.
    if unsafe { libc::ttyname_r(fd, buffer.as_mut_ptr(), buffer.len()) } != 0 {
        return None;
    }
    // SAFETY: successful `ttyname_r` guarantees `buffer` contains a
    // null-terminated C string for the lifetime of this conversion.
    let cstr = unsafe { CStr::from_ptr(buffer.as_ptr()) };
    cstr.to_str().ok().map(str::to_owned)
}

#[cfg(unix)]
fn platform_console_from_tty_path(path: &str) -> Option<TerminalFamily> {
    if is_linux_virtual_console_path(path) {
        Some(TerminalFamily::LinuxConsole)
    } else if is_freebsd_virtual_console_path(path) {
        Some(TerminalFamily::FreeBsdConsole)
    } else {
        None
    }
}

#[cfg(unix)]
fn platform_console_from_tty_paths(
    stdin_tty: Option<&str>,
    stdout_tty: Option<&str>,
    stderr_tty: Option<&str>,
) -> Option<TerminalFamily> {
    [stdin_tty, stdout_tty, stderr_tty]
        .into_iter()
        .flatten()
        .find_map(platform_console_from_tty_path)
}

#[cfg(unix)]
fn is_linux_virtual_console_path(path: &str) -> bool {
    path.strip_prefix("/dev/tty")
        .or_else(|| path.strip_prefix("/dev/vc/"))
        .is_some_and(|suffix| !suffix.is_empty() && suffix.chars().all(|ch| ch.is_ascii_digit()))
}

#[cfg(unix)]
fn is_freebsd_virtual_console_path(path: &str) -> bool {
    path.strip_prefix("/dev/ttyv")
        .is_some_and(|suffix| !suffix.is_empty() && suffix.chars().all(|ch| ch.is_ascii_hexdigit()))
}

#[cfg(target_os = "linux")]
fn gpm_control_socket_available() -> bool {
    fs::metadata(Path::new("/dev/gpmctl"))
        .map(|metadata| metadata.file_type().is_socket())
        .unwrap_or(false)
}

#[cfg(all(unix, not(target_os = "linux")))]
const fn gpm_control_socket_available() -> bool {
    false
}

const fn kind_uses_terminfo_evidence(kind: TerminalDetectionKind) -> bool {
    matches!(
        kind,
        TerminalDetectionKind::LinuxConsole
            | TerminalDetectionKind::FreeBsdConsole
            | TerminalDetectionKind::BasicAnsi
    )
}

/// Capability facts read from a terminfo entry.
///
/// This deliberately models only facts the current backend can consume without
/// claiming xterm-private protocols. Mouse, focus, and bracketed paste should
/// come from explicit profiles or probes, not from generic terminfo presence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(super) struct TerminfoEvidence {
    colors: Option<u16>,
    acs: bool,
    cursor_visibility: bool,
    alternate_screen: bool,
    autowrap_control: bool,
}

#[cfg_attr(windows, allow(dead_code))]
impl TerminfoEvidence {
    pub(super) const fn new() -> Self {
        Self {
            colors: None,
            acs: false,
            cursor_visibility: false,
            alternate_screen: false,
            autowrap_control: false,
        }
    }

    pub(super) const fn with_colors(mut self, colors: u16) -> Self {
        self.colors = Some(colors);
        self
    }

    pub(super) const fn with_acs(mut self, acs: bool) -> Self {
        self.acs = acs;
        self
    }

    pub(super) const fn with_cursor_visibility(mut self, cursor_visibility: bool) -> Self {
        self.cursor_visibility = cursor_visibility;
        self
    }

    pub(super) const fn with_alternate_screen(mut self, alternate_screen: bool) -> Self {
        self.alternate_screen = alternate_screen;
        self
    }

    pub(super) const fn with_autowrap_control(mut self, autowrap_control: bool) -> Self {
        self.autowrap_control = autowrap_control;
        self
    }

    fn capabilities(
        self,
        kind: TerminalDetectionKind,
        locale: &str,
        default_family: TerminalFamily,
    ) -> TerminalCapabilities {
        let family = family_for_detection_kind(kind, default_family);
        let mut capabilities = TerminalCapabilities::basic_ansi(family);

        capabilities.color_mode = self.color_mode();
        capabilities.glyph_mode = self.glyph_mode(locale, family);
        capabilities.cursor_visibility = self.cursor_visibility;
        capabilities.alternate_screen = self.alternate_screen;
        capabilities.autowrap_control = self.autowrap_control;

        capabilities
    }

    const fn color_mode(self) -> TerminalColorMode {
        match self.colors {
            Some(0) | Some(1) => TerminalColorMode::Monochrome,
            Some(2..=16) => TerminalColorMode::Ansi16,
            Some(17..=255) => TerminalColorMode::Ansi256,
            Some(_) => TerminalColorMode::Ansi256,
            None => TerminalColorMode::Ansi16,
        }
    }

    fn glyph_mode(self, locale: &str, family: TerminalFamily) -> TerminalGlyphMode {
        match family {
            TerminalFamily::LinuxConsole => TerminalGlyphMode::Unicode,
            TerminalFamily::FreeBsdConsole if self.acs => TerminalGlyphMode::AlternateCharacterSet,
            TerminalFamily::FreeBsdConsole => TerminalGlyphMode::Ascii,
            _ if locale_uses_utf8(locale) => TerminalGlyphMode::Unicode,
            _ if self.acs => TerminalGlyphMode::AlternateCharacterSet,
            _ => TerminalGlyphMode::Ascii,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum TerminalCapabilitySource {
    /// Explicit diagnostic profile selected before any automatic discovery.
    ForcedProfile(TerminalProfile),
    /// Concrete platform console discovered from the attached tty/device.
    RuntimeProbe(TerminalDetectionKind),
    /// Conservative facts from terminfo, before any active probes.
    Terminfo {
        kind: TerminalDetectionKind,
        evidence: TerminfoEvidence,
    },
    /// Current fallback while richer terminfo/probe sources are added.
    Heuristic(TerminalDetectionKind),
}

impl TerminalCapabilitySource {
    const fn kind(self) -> TerminalDetectionKind {
        match self {
            Self::ForcedProfile(profile) => TerminalDetectionKind::ForcedProfile(profile),
            Self::RuntimeProbe(kind) => kind,
            Self::Terminfo { kind, .. } => kind,
            Self::Heuristic(kind) => kind,
        }
    }

    const fn source_kind(self) -> TerminalCapabilitySourceKind {
        match self {
            Self::ForcedProfile(_) => TerminalCapabilitySourceKind::ForcedProfile,
            Self::RuntimeProbe(_) => TerminalCapabilitySourceKind::RuntimeProbe,
            Self::Terminfo { .. } => TerminalCapabilitySourceKind::Terminfo,
            Self::Heuristic(_) => TerminalCapabilitySourceKind::Heuristic,
        }
    }

    fn capabilities(
        self,
        term_lower: &str,
        color_term: &str,
        locale: &str,
        default_family: TerminalFamily,
    ) -> TerminalCapabilities {
        match self {
            Self::ForcedProfile(profile) => profile.capabilities_for_family(default_family),
            Self::RuntimeProbe(kind) => {
                capabilities_for_detection(kind, term_lower, color_term, locale, default_family)
            }
            Self::Terminfo { kind, evidence } => {
                evidence.capabilities(kind, locale, default_family)
            }
            Self::Heuristic(kind) => {
                capabilities_for_detection(kind, term_lower, color_term, locale, default_family)
            }
        }
    }
}

/// Capabilities discovered from the environment, terminfo, probes, or a host.
///
/// This is the long-term seam between the retained UI and concrete terminal
/// drivers. Known xterm-like paths still keep the richer historical default,
/// while console, dumb, basic ANSI, and terminfo-backed paths are deliberately
/// conservative. Future milestones can replace individual assumptions without
/// changing the public driver traits. Non-terminal hosts do not need to use
/// this type at all: embedded systems, GUI frontends, or tests can implement
/// driver traits directly and map their own devices into events and retained
/// surfaces.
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
    /// Whether these capabilities are associated with a platform console family.
    #[must_use]
    pub const fn is_platform_console(self) -> bool {
        self.family.is_platform_console()
    }

    /// Whether these capabilities describe a native-console API path.
    #[must_use]
    pub const fn uses_native_console_api(self) -> bool {
        self.family.uses_native_console_api()
    }

    /// Whether the built-in terminal model expects ANSI/VT-style escape sequences.
    #[must_use]
    pub const fn uses_escape_sequences(self) -> bool {
        self.family.uses_escape_sequences()
    }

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
            glyph_mode: TerminalGlyphMode::Unicode,
            cursor_visibility: true,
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
    pub const fn windows_virtual_terminal() -> Self {
        Self {
            family: TerminalFamily::WindowsVirtualTerminal,
            ..Self::xterm_like()
        }
    }

    #[must_use]
    pub const fn windows_native_console() -> Self {
        Self::basic_ansi(TerminalFamily::WindowsNativeConsole)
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

impl TerminalProfile {
    #[must_use]
    pub const fn capabilities(self) -> TerminalCapabilities {
        self.capabilities_for_family(TerminalFamily::PosixTerminal)
    }

    const fn capabilities_for_family(self, default_family: TerminalFamily) -> TerminalCapabilities {
        match self {
            Self::XtermLike if matches!(default_family, TerminalFamily::WindowsVirtualTerminal) => {
                TerminalCapabilities::windows_virtual_terminal()
            }
            Self::XtermLike => TerminalCapabilities::xterm_like(),
            Self::Vt100 => TerminalCapabilities::vt100(),
            Self::LinuxConsole => TerminalCapabilities::linux_console(),
            Self::FreeBsdConsole => TerminalCapabilities::freebsd_console(),
            Self::Dumb => {
                TerminalCapabilities::unknown().with_color_mode(TerminalColorMode::Monochrome)
            }
        }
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
    default_family: TerminalFamily,
) -> TerminalCapabilities {
    let mut capabilities = match kind {
        TerminalDetectionKind::ForcedProfile(profile) => {
            return profile.capabilities_for_family(default_family);
        }
        TerminalDetectionKind::MissingTerm | TerminalDetectionKind::Dumb => {
            TerminalCapabilities::unknown()
        }
        TerminalDetectionKind::LinuxConsole => TerminalCapabilities::linux_console(),
        TerminalDetectionKind::FreeBsdConsole => TerminalCapabilities::freebsd_console(),
        TerminalDetectionKind::BasicAnsi => TerminalCapabilities::vt100(),
        TerminalDetectionKind::WindowsVirtualTerminal => {
            TerminalCapabilities::windows_virtual_terminal()
        }
        TerminalDetectionKind::XtermLike => TerminalCapabilities::xterm_like()
            .with_family(family_for_detection_kind(kind, default_family)),
    };

    let color_term_lower = color_term.to_ascii_lowercase();
    if kind != TerminalDetectionKind::WindowsVirtualTerminal {
        capabilities.color_mode = if kind == TerminalDetectionKind::Dumb {
            TerminalColorMode::Monochrome
        } else if color_term_lower.contains("truecolor") || color_term_lower.contains("24bit") {
            TerminalColorMode::TrueColor
        } else if term_lower.contains("256color") {
            TerminalColorMode::Ansi256
        } else {
            TerminalColorMode::Ansi16
        };
    }

    if !locale_uses_utf8(locale) {
        capabilities.glyph_mode = match capabilities.family {
            TerminalFamily::LinuxConsole => TerminalGlyphMode::Unicode,
            _ => TerminalGlyphMode::AlternateCharacterSet,
        };
    }

    capabilities
}

const fn family_for_detection_kind(
    kind: TerminalDetectionKind,
    default_family: TerminalFamily,
) -> TerminalFamily {
    match kind {
        TerminalDetectionKind::LinuxConsole => TerminalFamily::LinuxConsole,
        TerminalDetectionKind::FreeBsdConsole => TerminalFamily::FreeBsdConsole,
        TerminalDetectionKind::WindowsVirtualTerminal => TerminalFamily::WindowsVirtualTerminal,
        TerminalDetectionKind::XtermLike => TerminalFamily::PosixTerminal,
        TerminalDetectionKind::ForcedProfile(_) => default_family,
        TerminalDetectionKind::MissingTerm
        | TerminalDetectionKind::Dumb
        | TerminalDetectionKind::BasicAnsi => TerminalFamily::Unknown,
    }
}

fn locale_uses_utf8(locale: &str) -> bool {
    let locale_upper = locale.to_ascii_uppercase();
    locale_upper.contains("UTF-8") || locale_upper.contains("UTF8")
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

    /// Returns the portion of these requested options supported by capabilities.
    ///
    /// The result keeps host-level requests such as raw mode, resize reporting,
    /// and clear-on-finish intact because they are not modeled as terminal
    /// escape capabilities. Terminal-control features are downgraded or
    /// disabled so diagnostics and drivers can share the same effective view.
    #[must_use]
    pub const fn effective_for_capabilities(mut self, capabilities: TerminalCapabilities) -> Self {
        if !capabilities.mouse_reporting {
            self.mouse_reporting = false;
            self.mouse_tracking = TerminalMouseTrackingMode::ButtonOnly;
        } else if !capabilities.mouse_all_motion_reporting
            && matches!(self.mouse_tracking, TerminalMouseTrackingMode::AllMotion)
        {
            self.mouse_tracking = if capabilities.mouse_drag_reporting {
                TerminalMouseTrackingMode::Drag
            } else {
                TerminalMouseTrackingMode::ButtonOnly
            };
        } else if !capabilities.mouse_drag_reporting
            && matches!(self.mouse_tracking, TerminalMouseTrackingMode::Drag)
        {
            self.mouse_tracking = TerminalMouseTrackingMode::ButtonOnly;
        }

        self.focus_reporting = self.focus_reporting && capabilities.focus_reporting;
        self.bracketed_paste = self.bracketed_paste && capabilities.bracketed_paste;
        self.hide_cursor = self.hide_cursor && capabilities.cursor_visibility;
        self.set_cursor_shape = self.set_cursor_shape && capabilities.cursor_shape;
        self.alternate_screen = self.alternate_screen && capabilities.alternate_screen;
        self.disable_autowrap = self.disable_autowrap && capabilities.autowrap_control;
        self
    }
}

impl Default for TerminalSessionOptions {
    fn default() -> Self {
        Self::interactive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn runtime_probe_detects_platform_console_paths() {
        assert_eq!(
            platform_console_from_tty_path("/dev/tty1"),
            Some(TerminalFamily::LinuxConsole)
        );
        assert_eq!(
            platform_console_from_tty_path("/dev/vc/12"),
            Some(TerminalFamily::LinuxConsole)
        );
        assert_eq!(
            platform_console_from_tty_path("/dev/ttyv0"),
            Some(TerminalFamily::FreeBsdConsole)
        );
        assert_eq!(
            platform_console_from_tty_path("/dev/ttyvf"),
            Some(TerminalFamily::FreeBsdConsole)
        );
        assert_eq!(platform_console_from_tty_path("/dev/pts/4"), None);
        assert_eq!(platform_console_from_tty_path("/dev/ttyx"), None);
        assert_eq!(
            platform_console_from_tty_paths(Some("/dev/pts/4"), Some("/dev/ttyv1"), None),
            Some(TerminalFamily::FreeBsdConsole)
        );
    }

    #[test]
    fn runtime_probe_source_wins_over_generic_term_without_override() {
        let detection = TerminalDetector::new(
            "ansi",
            "",
            "en_US.UTF-8",
            TerminalProfileOverride::Unset,
            TerminalFamily::PosixTerminal,
        )
        .with_runtime_probe(TerminalRuntimeProbe {
            platform_console: Some(TerminalFamily::FreeBsdConsole),
            ..TerminalRuntimeProbe::default()
        })
        .detect();

        assert_eq!(detection.kind, TerminalDetectionKind::FreeBsdConsole);
        assert_eq!(
            detection.capability_source,
            TerminalCapabilitySourceKind::RuntimeProbe
        );
        assert_eq!(
            detection.capabilities.family,
            TerminalFamily::FreeBsdConsole
        );
    }

    #[test]
    fn forced_profile_wins_over_runtime_probe() {
        let detection = TerminalDetector::new(
            "ansi",
            "",
            "en_US.UTF-8",
            TerminalProfileOverride::Recognized {
                raw: Some("xterm".to_string()),
                profile: TerminalProfile::XtermLike,
            },
            TerminalFamily::PosixTerminal,
        )
        .with_runtime_probe(TerminalRuntimeProbe {
            platform_console: Some(TerminalFamily::FreeBsdConsole),
            ..TerminalRuntimeProbe::default()
        })
        .detect();

        assert_eq!(
            detection.kind,
            TerminalDetectionKind::ForcedProfile(TerminalProfile::XtermLike)
        );
        assert_eq!(
            detection.capability_source,
            TerminalCapabilitySourceKind::ForcedProfile
        );
        assert_eq!(detection.capabilities.family, TerminalFamily::PosixTerminal);
    }

    #[test]
    fn linux_gpm_probe_enables_host_mouse_capability() {
        let detection = TerminalDetector::new(
            "linux",
            "",
            "en_US.UTF-8",
            TerminalProfileOverride::Unset,
            TerminalFamily::PosixTerminal,
        )
        .with_runtime_probe(TerminalRuntimeProbe {
            platform_console: Some(TerminalFamily::LinuxConsole),
            gpm_control_socket_available: true,
            ..TerminalRuntimeProbe::default()
        })
        .detect();

        assert_eq!(detection.kind, TerminalDetectionKind::LinuxConsole);
        assert!(detection.capabilities.mouse_reporting);
        assert!(detection.capabilities.mouse_drag_reporting);
        assert!(detection.capabilities.mouse_all_motion_reporting);
        assert!(!detection.capabilities.sgr_mouse);
    }
}
