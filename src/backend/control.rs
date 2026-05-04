use super::{TerminalCapabilities, TerminalMouseTrackingMode, TerminalSessionOptions};

pub(super) const ENABLE_MOUSE_BUTTON_REPORTING: &[u8] = b"\x1b[?1000h";
pub(super) const ENABLE_MOUSE_DRAG_REPORTING: &[u8] = b"\x1b[?1000h\x1b[?1002h";
pub(super) const ENABLE_MOUSE_ALL_MOTION_REPORTING: &[u8] = b"\x1b[?1000h\x1b[?1003h";
pub(super) const ENABLE_SGR_MOUSE: &[u8] = b"\x1b[?1006h";
pub(super) const DISABLE_MOUSE_REPORTING: &[u8] = b"\x1b[?1006l\x1b[?1003l\x1b[?1002l\x1b[?1000l";

// Focus reports let the runtime pause hover state and react to terminal focus
// changes instead of assuming the app window is always active.
pub(super) const ENABLE_FOCUS_REPORTING: &[u8] = b"\x1b[?1004h";
pub(super) const DISABLE_FOCUS_REPORTING: &[u8] = b"\x1b[?1004l";

pub(super) const ENABLE_BRACKETED_PASTE: &[u8] = b"\x1b[?2004h";
pub(super) const DISABLE_BRACKETED_PASTE: &[u8] = b"\x1b[?2004l";
pub(super) const BRACKETED_PASTE_START: &[u8] = b"[200~";
pub(super) const BRACKETED_PASTE_END: &[u8] = b"\x1b[201~";

pub(super) const ENTER_ALTERNATE_SCREEN: &[u8] = b"\x1b[?1049h";
pub(super) const EXIT_ALTERNATE_SCREEN: &[u8] = b"\x1b[?1049l";
pub(super) const DISABLE_AUTOWRAP: &[u8] = b"\x1b[?7l";
pub(super) const ENABLE_AUTOWRAP: &[u8] = b"\x1b[?7h";

pub(super) fn mouse_reporting_tracking_sequence(
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
) -> Option<&'static [u8]> {
    if !options.mouse_reporting || !capabilities.mouse_reporting {
        return None;
    }

    match options.mouse_tracking {
        TerminalMouseTrackingMode::AllMotion if capabilities.mouse_all_motion_reporting => {
            Some(ENABLE_MOUSE_ALL_MOTION_REPORTING)
        }
        TerminalMouseTrackingMode::AllMotion | TerminalMouseTrackingMode::Drag
            if capabilities.mouse_drag_reporting =>
        {
            Some(ENABLE_MOUSE_DRAG_REPORTING)
        }
        TerminalMouseTrackingMode::AllMotion
        | TerminalMouseTrackingMode::Drag
        | TerminalMouseTrackingMode::ButtonOnly => Some(ENABLE_MOUSE_BUTTON_REPORTING),
    }
}

pub(super) const fn sgr_mouse_reporting_sequence(
    capabilities: TerminalCapabilities,
    options: TerminalSessionOptions,
) -> Option<&'static [u8]> {
    if options.mouse_reporting && capabilities.mouse_reporting && capabilities.sgr_mouse {
        Some(ENABLE_SGR_MOUSE)
    } else {
        None
    }
}
