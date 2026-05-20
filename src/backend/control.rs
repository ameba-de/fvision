use std::io::{self, Write};

use crate::core::{Color, Style};

use super::color::{TerminalOutputColor, terminal_output_color};
use super::{
    TerminalCapabilities, TerminalFamily, TerminalMouseTrackingMode, TerminalSessionOptions,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TerminalControlProfile {
    Xterm,
    BasicAnsi,
}

impl TerminalControlProfile {
    pub(super) const fn from_capabilities(capabilities: TerminalCapabilities) -> Self {
        match capabilities.family {
            TerminalFamily::PosixTerminal | TerminalFamily::WindowsVirtualTerminal => Self::Xterm,
            TerminalFamily::LinuxConsole
            | TerminalFamily::FreeBsdConsole
            | TerminalFamily::WindowsNativeConsole
            | TerminalFamily::Unknown => Self::BasicAnsi,
        }
    }

    pub(super) const fn sequence(self, control: TerminalControl) -> Option<&'static [u8]> {
        match self {
            Self::Xterm => Some(control.xterm_sequence()),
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
        }
    }

    pub(super) const fn supports_alternate_character_set(self) -> bool {
        match self {
            Self::Xterm => true,
            Self::BasicAnsi => false,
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

#[cfg(test)]
pub(super) fn emitted_controls_for_profile(
    profile: TerminalControlProfile,
    controls: &[TerminalControl],
) -> Vec<TerminalControl> {
    controls
        .iter()
        .copied()
        .filter(|control| profile.sequence(*control).is_some())
        .collect()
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
        TerminalControlProfile::Xterm | TerminalControlProfile::BasicAnsi => {
            write!(writer, "\x1b[{};{}H", row + 1, column + 1)
        }
    }
}

pub(super) fn write_style_with_profile<W: Write>(
    writer: &mut W,
    profile: TerminalControlProfile,
    capabilities: TerminalCapabilities,
    style: Style,
) -> io::Result<()> {
    match profile {
        TerminalControlProfile::Xterm | TerminalControlProfile::BasicAnsi => {
            write_sgr_style(writer, capabilities, style)
        }
    }
}

fn write_sgr_style<W: Write>(
    writer: &mut W,
    capabilities: TerminalCapabilities,
    style: Style,
) -> io::Result<()> {
    write!(writer, "\x1b[0")?;

    if style.bold {
        write!(writer, ";1")?;
    }
    if style.underline {
        write!(writer, ";4")?;
    }
    if style.reverse {
        write!(writer, ";7")?;
    }

    write_sgr_foreground(writer, capabilities, style.foreground)?;
    write_sgr_background(writer, capabilities, style.background)?;
    write!(writer, "m")
}

fn write_sgr_foreground<W: Write>(
    writer: &mut W,
    capabilities: TerminalCapabilities,
    color: Color,
) -> io::Result<()> {
    match terminal_output_color(capabilities.color_mode, color) {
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
    color: Color,
) -> io::Result<()> {
    match terminal_output_color(capabilities.color_mode, color) {
        TerminalOutputColor::Default => write!(writer, ";49"),
        TerminalOutputColor::Ansi16(index) if index < 8 => write!(writer, ";4{index}"),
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
