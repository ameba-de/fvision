use crate::core::{Color, ColorTable16};

use super::TerminalColorMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TerminalOutputColor {
    Default,
    Ansi16(u8),
    Ansi256(u8),
    Rgb(u8, u8, u8),
}

#[cfg(any(windows, test))]
pub(super) fn terminal_output_color(mode: TerminalColorMode, color: Color) -> TerminalOutputColor {
    terminal_output_color_with_table(mode, color, ANSI16_COLOR_TABLE)
}

pub(super) fn terminal_output_color_with_table(
    mode: TerminalColorMode,
    color: Color,
    color_table_16: ColorTable16,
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
        (TerminalColorMode::Ansi16, Color::Indexed(index)) => {
            TerminalOutputColor::Ansi16(index_to_ansi16(index, color_table_16))
        }
        (TerminalColorMode::Ansi16, Color::Rgb(r, g, b)) => {
            TerminalOutputColor::Ansi16(rgb_to_ansi16(r, g, b, color_table_16))
        }
    }
}

fn index_to_ansi16(index: u8, color_table_16: ColorTable16) -> u8 {
    if index < 16 {
        index
    } else {
        let (r, g, b) = ansi256_to_rgb(index);
        rgb_to_ansi16(r, g, b, color_table_16)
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
