use std::io::{self, Write};

use crate::core::{Color, ColorTable16, DARK_DISABLED, Style};

#[cfg(test)]
use super::color::ANSI16_COLOR_TABLE;
use super::color::{
    Ansi16ColorPolicy, Ansi16ColorTarget, TerminalOutputColor,
    terminal_output_color_with_policy_and_target,
};
use super::{
    TerminalCapabilities, TerminalColorMode, TerminalFamily, TerminalGlyphMode,
    TerminalMouseTrackingMode, TerminalSessionOptions,
};

pub(super) const BRACKETED_PASTE_START: &[u8] = b"[200~";
pub(super) const BRACKETED_PASTE_END: &[u8] = b"\x1b[201~";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TerminalControl {
    EnableMouseButtonReporting,
    EnableMouseDragReporting,
    EnableMouseAllMotionReporting,
    EnableSgrMouse,
    DisableMouseReporting,
    EnableFocusReporting,
    DisableFocusReporting,
    EnableBracketedPaste,
    DisableBracketedPaste,
    HideCursor,
    ShowCursor,
    SetCursorSteadyBlock,
    RestoreCursorShape,
    EnterAlternateScreen,
    ExitAlternateScreen,
    DisableAutowrap,
    EnableAutowrap,
    ResetStyle,
    ClearScreen,
    CursorHome,
}

/// Named terminal session controls emitted by the selected control profile.
///
/// These are diagnostics-friendly control names, not raw byte sequences. A
/// concrete backend may emit an ANSI escape, call a native console API, or
/// ignore a control that is unsupported by the selected terminal profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalSessionControl {
    EnableMouseButtonReporting,
    EnableMouseDragReporting,
    EnableMouseAllMotionReporting,
    EnableSgrMouse,
    DisableMouseReporting,
    EnableFocusReporting,
    DisableFocusReporting,
    EnableBracketedPaste,
    DisableBracketedPaste,
    HideCursor,
    ShowCursor,
    SetCursorSteadyBlock,
    RestoreCursorShape,
    EnterAlternateScreen,
    ExitAlternateScreen,
    DisableAutowrap,
    EnableAutowrap,
}

impl TerminalSessionControl {
    fn from_terminal_control(control: TerminalControl) -> Option<Self> {
        match control {
            TerminalControl::EnableMouseButtonReporting => Some(Self::EnableMouseButtonReporting),
            TerminalControl::EnableMouseDragReporting => Some(Self::EnableMouseDragReporting),
            TerminalControl::EnableMouseAllMotionReporting => {
                Some(Self::EnableMouseAllMotionReporting)
            }
            TerminalControl::EnableSgrMouse => Some(Self::EnableSgrMouse),
            TerminalControl::DisableMouseReporting => Some(Self::DisableMouseReporting),
            TerminalControl::EnableFocusReporting => Some(Self::EnableFocusReporting),
            TerminalControl::DisableFocusReporting => Some(Self::DisableFocusReporting),
            TerminalControl::EnableBracketedPaste => Some(Self::EnableBracketedPaste),
            TerminalControl::DisableBracketedPaste => Some(Self::DisableBracketedPaste),
            TerminalControl::HideCursor => Some(Self::HideCursor),
            TerminalControl::ShowCursor => Some(Self::ShowCursor),
            TerminalControl::SetCursorSteadyBlock => Some(Self::SetCursorSteadyBlock),
            TerminalControl::RestoreCursorShape => Some(Self::RestoreCursorShape),
            TerminalControl::EnterAlternateScreen => Some(Self::EnterAlternateScreen),
            TerminalControl::ExitAlternateScreen => Some(Self::ExitAlternateScreen),
            TerminalControl::DisableAutowrap => Some(Self::DisableAutowrap),
            TerminalControl::EnableAutowrap => Some(Self::EnableAutowrap),
            TerminalControl::ResetStyle
            | TerminalControl::ClearScreen
            | TerminalControl::CursorHome => None,
        }
    }
}

/// Input/output terminal controls the built-in ANSI drivers can actually emit.
///
/// This is intended for diagnostics and tests. It lets applications inspect the
/// profile-filtered effect of terminal capability detection and
/// [`TerminalSessionOptions`] without entering raw mode or writing escape
/// sequences to the terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalSessionPlan {
    pub control_profile: TerminalControlProfile,
    pub input_enter: Vec<TerminalSessionControl>,
    pub input_exit: Vec<TerminalSessionControl>,
    pub output_enter: Vec<TerminalSessionControl>,
    pub output_exit: Vec<TerminalSessionControl>,
}

impl TerminalSessionPlan {
    #[must_use]
    pub fn from_capabilities(capabilities: TerminalCapabilities) -> Self {
        Self::from_capabilities_and_options(capabilities, TerminalSessionOptions::default())
    }

    #[must_use]
    pub fn from_capabilities_and_options(
        capabilities: TerminalCapabilities,
        options: TerminalSessionOptions,
    ) -> Self {
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        let options = options.effective_for_capabilities(capabilities);
        Self {
            control_profile: profile,
            input_enter: map_session_controls(controls_emitted_by_profile(
                profile,
                input_session_enter_controls(capabilities, options),
            )),
            input_exit: map_session_controls(controls_emitted_by_profile(
                profile,
                input_session_exit_controls(capabilities, options),
            )),
            output_enter: map_session_controls(controls_emitted_by_profile(
                profile,
                output_session_enter_controls(capabilities, options),
            )),
            output_exit: map_session_controls(controls_emitted_by_profile(
                profile,
                output_session_exit_controls(capabilities, options),
            )),
        }
    }
}

fn controls_emitted_by_profile(
    profile: TerminalControlProfile,
    controls: Vec<TerminalControl>,
) -> Vec<TerminalControl> {
    controls
        .into_iter()
        .filter(|control| profile.sequence(*control).is_some())
        .collect()
}

fn map_session_controls(controls: Vec<TerminalControl>) -> Vec<TerminalSessionControl> {
    controls
        .into_iter()
        .filter_map(TerminalSessionControl::from_terminal_control)
        .collect()
}

impl TerminalControl {
    const fn xterm_sequence(self) -> &'static [u8] {
        match self {
            Self::EnableMouseButtonReporting => b"\x1b[?1000h",
            Self::EnableMouseDragReporting => b"\x1b[?1000h\x1b[?1002h",
            Self::EnableMouseAllMotionReporting => b"\x1b[?1000h\x1b[?1003h",
            Self::EnableSgrMouse => b"\x1b[?1006h",
            Self::DisableMouseReporting => b"\x1b[?1006l\x1b[?1003l\x1b[?1002l\x1b[?1000l",
            Self::EnableFocusReporting => b"\x1b[?1004h",
            Self::DisableFocusReporting => b"\x1b[?1004l",
            Self::EnableBracketedPaste => b"\x1b[?2004h",
            Self::DisableBracketedPaste => b"\x1b[?2004l",
            Self::HideCursor => b"\x1b[?25l",
            Self::ShowCursor => b"\x1b[?25h",
            Self::SetCursorSteadyBlock => b"\x1b[2 q",
            Self::RestoreCursorShape => b"\x1b[0 q",
            Self::EnterAlternateScreen => b"\x1b[?1049h",
            Self::ExitAlternateScreen => b"\x1b[?1049l",
            Self::DisableAutowrap => b"\x1b[?7l",
            Self::EnableAutowrap => b"\x1b[?7h",
            Self::ResetStyle => b"\x1b[0m",
            Self::ClearScreen => b"\x1b[2J",
            Self::CursorHome => b"\x1b[H",
        }
    }
}

/// Coarse terminal-control profile selected from detected capabilities.
///
/// This says which family of control sequences the built-in ANSI drivers can
/// actually emit for a detected terminal. It is intentionally broader than
/// [`TerminalCapabilities`]: capabilities describe what is desirable or known,
/// while the control profile describes the current writer's supported escape
/// vocabulary for that host family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalControlProfile {
    Xterm,
    LinuxConsole,
    BasicAnsi,
    BasicAnsiWithAcs,
}

impl TerminalControlProfile {
    #[must_use]
    pub const fn from_capabilities(capabilities: TerminalCapabilities) -> Self {
        match capabilities.family {
            TerminalFamily::PosixTerminal | TerminalFamily::WindowsVirtualTerminal => Self::Xterm,
            TerminalFamily::LinuxConsole => Self::LinuxConsole,
            TerminalFamily::WindowsNativeConsole => Self::BasicAnsi,
            TerminalFamily::FreeBsdConsole | TerminalFamily::Unknown => {
                if matches!(
                    capabilities.glyph_mode,
                    TerminalGlyphMode::AlternateCharacterSet
                ) {
                    Self::BasicAnsiWithAcs
                } else {
                    Self::BasicAnsi
                }
            }
        }
    }

    pub(super) const fn sequence(self, control: TerminalControl) -> Option<&'static [u8]> {
        match self {
            Self::Xterm => Some(control.xterm_sequence()),
            Self::LinuxConsole => match control {
                TerminalControl::ResetStyle
                | TerminalControl::ClearScreen
                | TerminalControl::CursorHome
                | TerminalControl::HideCursor
                | TerminalControl::ShowCursor => Some(control.xterm_sequence()),
                TerminalControl::EnableMouseButtonReporting
                | TerminalControl::EnableMouseDragReporting
                | TerminalControl::EnableMouseAllMotionReporting
                | TerminalControl::EnableSgrMouse
                | TerminalControl::DisableMouseReporting
                | TerminalControl::EnableFocusReporting
                | TerminalControl::DisableFocusReporting
                | TerminalControl::EnableBracketedPaste
                | TerminalControl::DisableBracketedPaste
                | TerminalControl::SetCursorSteadyBlock
                | TerminalControl::RestoreCursorShape
                | TerminalControl::EnterAlternateScreen
                | TerminalControl::ExitAlternateScreen
                | TerminalControl::DisableAutowrap
                | TerminalControl::EnableAutowrap => None,
            },
            Self::BasicAnsi => match control {
                TerminalControl::ResetStyle
                | TerminalControl::ClearScreen
                | TerminalControl::CursorHome => Some(control.xterm_sequence()),
                TerminalControl::EnableMouseButtonReporting
                | TerminalControl::EnableMouseDragReporting
                | TerminalControl::EnableMouseAllMotionReporting
                | TerminalControl::EnableSgrMouse
                | TerminalControl::DisableMouseReporting
                | TerminalControl::EnableFocusReporting
                | TerminalControl::DisableFocusReporting
                | TerminalControl::EnableBracketedPaste
                | TerminalControl::DisableBracketedPaste
                | TerminalControl::HideCursor
                | TerminalControl::ShowCursor
                | TerminalControl::SetCursorSteadyBlock
                | TerminalControl::RestoreCursorShape
                | TerminalControl::EnterAlternateScreen
                | TerminalControl::ExitAlternateScreen
                | TerminalControl::DisableAutowrap
                | TerminalControl::EnableAutowrap => None,
            },
            Self::BasicAnsiWithAcs => match control {
                TerminalControl::ResetStyle
                | TerminalControl::ClearScreen
                | TerminalControl::CursorHome => Some(control.xterm_sequence()),
                TerminalControl::EnableMouseButtonReporting
                | TerminalControl::EnableMouseDragReporting
                | TerminalControl::EnableMouseAllMotionReporting
                | TerminalControl::EnableSgrMouse
                | TerminalControl::DisableMouseReporting
                | TerminalControl::EnableFocusReporting
                | TerminalControl::DisableFocusReporting
                | TerminalControl::EnableBracketedPaste
                | TerminalControl::DisableBracketedPaste
                | TerminalControl::HideCursor
                | TerminalControl::ShowCursor
                | TerminalControl::SetCursorSteadyBlock
                | TerminalControl::RestoreCursorShape
                | TerminalControl::EnterAlternateScreen
                | TerminalControl::ExitAlternateScreen
                | TerminalControl::DisableAutowrap
                | TerminalControl::EnableAutowrap => None,
            },
        }
    }

    pub(super) const fn supports_alternate_character_set(self) -> bool {
        match self {
            Self::Xterm | Self::BasicAnsiWithAcs => true,
            Self::LinuxConsole | Self::BasicAnsi => false,
        }
    }
}

pub(super) fn write_control_with_profile<W: Write>(
    writer: &mut W,
    profile: TerminalControlProfile,
    control: TerminalControl,
) -> io::Result<()> {
    if let Some(sequence) = profile.sequence(control) {
        writer.write_all(sequence)?;
    }
    Ok(())
}

pub(super) fn write_controls_with_profile<W: Write>(
    writer: &mut W,
    profile: TerminalControlProfile,
    controls: &[TerminalControl],
) -> io::Result<()> {
    for control in controls {
        write_control_with_profile(writer, profile, *control)?;
    }
    Ok(())
}

pub(super) fn emitted_controls_for_profile(
    profile: TerminalControlProfile,
    controls: &[TerminalControl],
) -> Vec<TerminalControl> {
    controls_emitted_by_profile(profile, controls.to_vec())
}

#[cfg(test)]
pub(super) fn control_transcript_for_profile(
    profile: TerminalControlProfile,
    controls: &[TerminalControl],
) -> Vec<u8> {
    let mut transcript = Vec::new();
    write_controls_with_profile(&mut transcript, profile, controls).unwrap();
    transcript
}

pub(super) fn write_cursor_position_with_profile<W: Write>(
    writer: &mut W,
    profile: TerminalControlProfile,
    row: u16,
    column: u16,
) -> io::Result<()> {
    match profile {
        TerminalControlProfile::Xterm
        | TerminalControlProfile::LinuxConsole
        | TerminalControlProfile::BasicAnsi
        | TerminalControlProfile::BasicAnsiWithAcs => {
            write!(writer, "\x1b[{};{}H", row + 1, column + 1)
        }
    }
}

#[cfg(test)]
pub(super) fn write_style_with_profile<W: Write>(
    writer: &mut W,
    profile: TerminalControlProfile,
    capabilities: TerminalCapabilities,
    style: Style,
) -> io::Result<()> {
    write_style_with_profile_and_table(
        writer,
        profile,
        capabilities,
        style,
        ANSI16_COLOR_TABLE,
        false,
    )
}

#[cfg(test)]
pub(super) fn write_style_with_profile_and_table<W: Write>(
    writer: &mut W,
    profile: TerminalControlProfile,
    capabilities: TerminalCapabilities,
    style: Style,
    color_table_16: ColorTable16,
    preserve_ansi16_slots: bool,
) -> io::Result<()> {
    write_style_with_profile_table_and_policy(
        writer,
        profile,
        capabilities,
        style,
        color_table_16,
        preserve_ansi16_slots,
        Ansi16ColorPolicy::Direct,
    )
}

pub(super) fn write_style_with_profile_table_and_policy<W: Write>(
    writer: &mut W,
    profile: TerminalControlProfile,
    capabilities: TerminalCapabilities,
    style: Style,
    color_table_16: ColorTable16,
    preserve_ansi16_slots: bool,
    ansi16_policy: Ansi16ColorPolicy,
) -> io::Result<()> {
    match profile {
        TerminalControlProfile::Xterm
        | TerminalControlProfile::LinuxConsole
        | TerminalControlProfile::BasicAnsi
        | TerminalControlProfile::BasicAnsiWithAcs => write_sgr_style(
            writer,
            profile,
            capabilities,
            style,
            color_table_16,
            preserve_ansi16_slots,
            ansi16_policy,
        ),
    }
}

fn write_sgr_style<W: Write>(
    writer: &mut W,
    profile: TerminalControlProfile,
    capabilities: TerminalCapabilities,
    style: Style,
    color_table_16: ColorTable16,
    preserve_ansi16_slots: bool,
    ansi16_policy: Ansi16ColorPolicy,
) -> io::Result<()> {
    write!(writer, "\x1b[0")?;

    if style.bold
        && !(preserve_ansi16_slots && capabilities.color_mode == TerminalColorMode::Ansi16)
    {
        write!(writer, ";1")?;
    }
    // The Linux virtual console implements underline through a legacy
    // attribute color rather than an independent decoration. Emitting SGR 4
    // can therefore replace an explicitly selected foreground (commonly with
    // cyan), which makes mnemonic colors incorrect. Preserve the foreground
    // and omit the unsupported decoration on that profile.
    if style.underline && profile != TerminalControlProfile::LinuxConsole {
        write!(writer, ";4")?;
    }
    if style.reverse {
        write!(writer, ";7")?;
    }

    let background = terminal_output_color_with_policy_and_target(
        capabilities.color_mode,
        style.background,
        color_table_16,
        ansi16_policy,
        Ansi16ColorTarget::Background,
    );
    let foreground = freebsd_dark_disabled_foreground(
        capabilities,
        style.foreground,
        color_table_16,
        ansi16_policy,
        background,
    );

    write_sgr_foreground(writer, foreground)?;
    write_sgr_background(writer, capabilities, background)?;
    write!(writer, "m")
}

fn freebsd_dark_disabled_foreground(
    capabilities: TerminalCapabilities,
    color: Color,
    color_table_16: ColorTable16,
    ansi16_policy: Ansi16ColorPolicy,
    background: TerminalOutputColor,
) -> TerminalOutputColor {
    if capabilities.color_mode == TerminalColorMode::Ansi16
        && ansi16_policy == Ansi16ColorPolicy::FreeBsdDark
        && color == DARK_DISABLED
    {
        // Disabled controls use black text on colored/gray surfaces.  On a
        // black field, retain a dark-gray foreground so the label stays
        // visible while remaining clearly subdued.
        return if background == TerminalOutputColor::Ansi16(0) {
            TerminalOutputColor::Ansi16(8)
        } else {
            TerminalOutputColor::Ansi16(0)
        };
    }

    terminal_output_color_with_policy_and_target(
        capabilities.color_mode,
        color,
        color_table_16,
        ansi16_policy,
        Ansi16ColorTarget::Foreground,
    )
}

fn write_sgr_foreground<W: Write>(writer: &mut W, color: TerminalOutputColor) -> io::Result<()> {
    match color {
        TerminalOutputColor::Default => write!(writer, ";39"),
        TerminalOutputColor::Ansi16(index) if index < 8 => write!(writer, ";3{index}"),
        TerminalOutputColor::Ansi16(index) => write!(writer, ";9{}", index - 8),
        TerminalOutputColor::Ansi256(index) => write!(writer, ";38;5;{index}"),
        TerminalOutputColor::Rgb(r, g, b) => write!(writer, ";38;2;{r};{g};{b}"),
    }
}

fn write_sgr_background<W: Write>(
    writer: &mut W,
    capabilities: TerminalCapabilities,
    color: TerminalOutputColor,
) -> io::Result<()> {
    match color {
        TerminalOutputColor::Default => write!(writer, ";49"),
        TerminalOutputColor::Ansi16(index) if index < 8 => write!(writer, ";4{index}"),
        TerminalOutputColor::Ansi16(index)
            if capabilities.family == TerminalFamily::LinuxConsole =>
        {
            write!(writer, ";5;4{}", index - 8)
        }
        TerminalOutputColor::Ansi16(index) => write!(writer, ";10{}", index - 8),
        TerminalOutputColor::Ansi256(index) => write!(writer, ";48;5;{index}"),
        TerminalOutputColor::Rgb(r, g, b) => write!(writer, ";48;2;{r};{g};{b}"),
    }
}

pub(super) fn write_full_terminal_reset_with_profile<W: Write>(
    writer: &mut W,
    profile: TerminalControlProfile,
) -> io::Result<()> {
    write_control_with_profile(writer, profile, TerminalControl::ResetStyle)?;
    write_control_with_profile(writer, profile, TerminalControl::ShowCursor)?;
    write_control_with_profile(writer, profile, TerminalControl::RestoreCursorShape)?;
    write_control_with_profile(writer, profile, TerminalControl::ClearScreen)?;
    write_control_with_profile(writer, profile, TerminalControl::CursorHome)
}

pub(super) fn mouse_reporting_tracking_control(
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
) -> Option<TerminalControl> {
    let options = options.effective_for_capabilities(capabilities);
    if !options.mouse_reporting || !capabilities.mouse_reporting {
        return None;
    }

    match options.mouse_tracking {
        TerminalMouseTrackingMode::AllMotion if capabilities.mouse_all_motion_reporting => {
            Some(TerminalControl::EnableMouseAllMotionReporting)
        }
        TerminalMouseTrackingMode::AllMotion | TerminalMouseTrackingMode::Drag
            if capabilities.mouse_drag_reporting =>
        {
            Some(TerminalControl::EnableMouseDragReporting)
        }
        TerminalMouseTrackingMode::AllMotion
        | TerminalMouseTrackingMode::Drag
        | TerminalMouseTrackingMode::ButtonOnly => {
            Some(TerminalControl::EnableMouseButtonReporting)
        }
    }
}

pub(super) const fn sgr_mouse_reporting_control(
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
) -> Option<TerminalControl> {
    let options = options.effective_for_capabilities(capabilities);
    if options.mouse_reporting && capabilities.mouse_reporting && capabilities.sgr_mouse {
        Some(TerminalControl::EnableSgrMouse)
    } else {
        None
    }
}

pub(super) fn mouse_reporting_enter_controls(
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
) -> Vec<TerminalControl> {
    let mut controls = Vec::new();
    if let Some(control) = mouse_reporting_tracking_control(capabilities, options) {
        controls.push(control);
    }
    if let Some(control) = sgr_mouse_reporting_control(capabilities, options) {
        controls.push(control);
    }
    controls
}

pub(super) fn input_session_enter_controls(
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
) -> Vec<TerminalControl> {
    let options = options.effective_for_capabilities(capabilities);
    let mut controls = Vec::new();
    if options.mouse_reporting && capabilities.mouse_reporting {
        controls.extend(mouse_reporting_enter_controls(capabilities, options));
    }
    if options.focus_reporting && capabilities.focus_reporting {
        controls.push(TerminalControl::EnableFocusReporting);
    }
    if options.bracketed_paste && capabilities.bracketed_paste {
        controls.push(TerminalControl::EnableBracketedPaste);
    }
    controls
}

#[allow(dead_code)]
pub(super) fn input_session_exit_controls(
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
) -> Vec<TerminalControl> {
    let options = options.effective_for_capabilities(capabilities);
    let mut controls = Vec::new();
    if options.bracketed_paste && capabilities.bracketed_paste {
        controls.push(TerminalControl::DisableBracketedPaste);
    }
    if options.focus_reporting && capabilities.focus_reporting {
        controls.push(TerminalControl::DisableFocusReporting);
    }
    if options.mouse_reporting && capabilities.mouse_reporting {
        controls.push(TerminalControl::DisableMouseReporting);
    }
    controls
}

pub(super) fn output_session_enter_controls(
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
) -> Vec<TerminalControl> {
    let options = options.effective_for_capabilities(capabilities);
    let mut controls = Vec::new();
    if options.alternate_screen && capabilities.alternate_screen {
        controls.push(TerminalControl::EnterAlternateScreen);
    }
    if options.disable_autowrap && capabilities.autowrap_control {
        controls.push(TerminalControl::DisableAutowrap);
    }
    if options.set_cursor_shape && capabilities.cursor_shape {
        controls.push(TerminalControl::SetCursorSteadyBlock);
    }
    if options.hide_cursor && capabilities.cursor_visibility {
        controls.push(TerminalControl::HideCursor);
    }
    controls
}

#[allow(dead_code)]
pub(super) fn output_session_exit_controls(
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
) -> Vec<TerminalControl> {
    let options = options.effective_for_capabilities(capabilities);
    let mut controls = Vec::new();
    if options.hide_cursor && capabilities.cursor_visibility {
        controls.push(TerminalControl::ShowCursor);
    }
    if options.set_cursor_shape && capabilities.cursor_shape {
        controls.push(TerminalControl::RestoreCursorShape);
    }
    if options.disable_autowrap && capabilities.autowrap_control {
        controls.push(TerminalControl::EnableAutowrap);
    }
    if options.alternate_screen && capabilities.alternate_screen {
        controls.push(TerminalControl::ExitAlternateScreen);
    }
    controls
}
