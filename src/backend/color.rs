use crate::core::{Color, ColorTable16};

use super::TerminalColorMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TerminalOutputColor {
    Default,
    Ansi16(u8),
    Ansi256(u8),
    Rgb(u8, u8, u8),
}

/// Host-side policy for adapting logical ANSI16 colors to a fixed palette.
///
/// Programmable consoles install the supplied table and use `Direct`.  The
/// FreeBSD console cannot safely replace its palette at runtime, so dark-theme
/// RGB colors are classified by the logical dark table and then mapped onto
/// readable slots in the console's standard fixed ANSI palette.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ansi16ColorPolicy {
    #[default]
    Direct,
    FreeBsdDark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ansi16ColorTarget {
    Foreground,
    Background,
}

// Logical dark-table slot -> standard FreeBSD vt(4) ANSI slot.  The fixed
// console has only one useful dark neutral; semantic color families therefore
// take priority over exact RGB distance.  In particular, hotkeys stay yellow,
// secondary/alarm surfaces stay blue/red, and syntax roles do not all collapse
// to gray.
const FREEBSD_DARK_ANSI16_MAP: [u8; 16] = [
    0,  // field / desktop -> black
    1,  // alarm surface -> dark red
    10, // green -> bright green
    3,  // hotkey -> dark yellow
    4,  // selection -> dark blue
    13, // keyword -> bright magenta
    6,  // type / cyan -> dark cyan
    7,  // ordinary foreground -> light gray
    8,  // button / border neutral -> dark gray as a foreground
    9,  // string / red -> bright red
    10, // number -> bright green
    12, // comment / muted -> readable light blue
    12, // active accent -> light blue
    8,  // dialog neutral -> dark gray
    4,  // secondary window -> dark blue
    15, // bright foreground -> white
];

#[cfg(test)]
pub(super) fn terminal_output_color(mode: TerminalColorMode, color: Color) -> TerminalOutputColor {
    terminal_output_color_with_table(mode, color, ANSI16_COLOR_TABLE)
}

#[cfg(any(test, windows))]
pub(super) fn terminal_output_color_with_table(
    mode: TerminalColorMode,
    color: Color,
    color_table_16: ColorTable16,
) -> TerminalOutputColor {
    terminal_output_color_with_policy(mode, color, color_table_16, Ansi16ColorPolicy::Direct)
}

#[cfg(any(test, windows))]
pub(super) fn terminal_output_color_with_policy(
    mode: TerminalColorMode,
    color: Color,
    color_table_16: ColorTable16,
    ansi16_policy: Ansi16ColorPolicy,
) -> TerminalOutputColor {
    terminal_output_color_with_policy_and_target(
        mode,
        color,
        color_table_16,
        ansi16_policy,
        Ansi16ColorTarget::Foreground,
    )
}

pub(super) fn terminal_output_color_with_policy_and_target(
    mode: TerminalColorMode,
    color: Color,
    color_table_16: ColorTable16,
    ansi16_policy: Ansi16ColorPolicy,
    target: Ansi16ColorTarget,
) -> TerminalOutputColor {
    match (mode, color) {
        (_, Color::Default) => TerminalOutputColor::Default,
        (TerminalColorMode::Monochrome, _) => TerminalOutputColor::Default,
        (TerminalColorMode::TrueColor, Color::Rgb(r, g, b)) => TerminalOutputColor::Rgb(r, g, b),
        (TerminalColorMode::TrueColor | TerminalColorMode::Ansi256, Color::Indexed(index)) => {
            TerminalOutputColor::Ansi256(index)
        }
        (TerminalColorMode::Ansi256, Color::Rgb(r, g, b)) => {
            TerminalOutputColor::Ansi256(rgb_to_ansi256(r, g, b))
        }
        (TerminalColorMode::Ansi16, Color::Indexed(index)) if index < 16 => {
            TerminalOutputColor::Ansi16(index)
        }
        (TerminalColorMode::Ansi16, Color::Indexed(index)) => {
            let (r, g, b) = ansi256_to_rgb(index);
            TerminalOutputColor::Ansi16(rgb_to_ansi16_with_policy(
                r,
                g,
                b,
                color_table_16,
                ansi16_policy,
                target,
            ))
        }
        (TerminalColorMode::Ansi16, Color::Rgb(r, g, b)) => TerminalOutputColor::Ansi16(
            rgb_to_ansi16_with_policy(r, g, b, color_table_16, ansi16_policy, target),
        ),
    }
}

fn rgb_to_ansi16_with_policy(
    r: u8,
    g: u8,
    b: u8,
    color_table: ColorTable16,
    policy: Ansi16ColorPolicy,
    target: Ansi16ColorTarget,
) -> u8 {
    let logical_index = rgb_to_ansi16(r, g, b, color_table);
    match policy {
        Ansi16ColorPolicy::Direct => logical_index,
        Ansi16ColorPolicy::FreeBsdDark
            if target == Ansi16ColorTarget::Background && logical_index == 8 =>
        {
            // FreeBSD vt(4) has only one useful dark neutral.  A dark-blue
            // button face remains distinct from the dark-gray dialog surface
            // without changing gray border and scrollbar glyphs.
            4
        }
        Ansi16ColorPolicy::FreeBsdDark => FREEBSD_DARK_ANSI16_MAP[usize::from(logical_index)],
    }
}

fn rgb_to_ansi16(r: u8, g: u8, b: u8, color_table: ColorTable16) -> u8 {
    color_table
        .colors()
        .iter()
        .enumerate()
        .min_by_key(|(_, color)| color_distance_squared((r, g, b), (color[0], color[1], color[2])))
        .map(|(index, _)| index as u8)
        .expect("ANSI16 palette is non-empty")
}

fn rgb_to_ansi256(r: u8, g: u8, b: u8) -> u8 {
    if r == g && g == b {
        if r < 8 {
            return 16;
        }
        if r > 248 {
            return 231;
        }
        return 232 + ((u16::from(r) - 8) / 10) as u8;
    }

    let red = ((u16::from(r) * 5 + 127) / 255) as u8;
    let green = ((u16::from(g) * 5 + 127) / 255) as u8;
    let blue = ((u16::from(b) * 5 + 127) / 255) as u8;
    16 + 36 * red + 6 * green + blue
}

fn ansi256_to_rgb(index: u8) -> (u8, u8, u8) {
    match index {
        0..=15 => {
            let color = ANSI16_COLOR_TABLE.color(index);
            (color[0], color[1], color[2])
        }
        16..=231 => {
            let cube = index - 16;
            let r = cube / 36;
            let g = (cube % 36) / 6;
            let b = cube % 6;
            (
                ansi256_cube_channel(r),
                ansi256_cube_channel(g),
                ansi256_cube_channel(b),
            )
        }
        232..=255 => {
            let gray = 8 + (index - 232) * 10;
            (gray, gray, gray)
        }
    }
}

fn ansi256_cube_channel(value: u8) -> u8 {
    if value == 0 { 0 } else { 55 + value * 40 }
}

fn color_distance_squared(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
    let dr = i32::from(a.0) - i32::from(b.0);
    let dg = i32::from(a.1) - i32::from(b.1);
    let db = i32::from(a.2) - i32::from(b.2);
    (dr * dr + dg * dg + db * db) as u32
}

pub(super) const ANSI16_COLOR_TABLE: ColorTable16 = ColorTable16::new([
    [0x00, 0x00, 0x00],
    [0xAA, 0x00, 0x00],
    [0x00, 0xAA, 0x00],
    [0xAA, 0x55, 0x00],
    [0x00, 0x00, 0xAA],
    [0xAA, 0x00, 0xAA],
    [0x00, 0xAA, 0xAA],
    [0xAA, 0xAA, 0xAA],
    [0x55, 0x55, 0x55],
    [0xFF, 0x55, 0x55],
    [0x55, 0xFF, 0x55],
    [0xFF, 0xFF, 0x55],
    [0x55, 0x55, 0xFF],
    [0xFF, 0x55, 0xFF],
    [0x55, 0xFF, 0xFF],
    [0xFF, 0xFF, 0xFF],
]);
