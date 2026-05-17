use unicode_segmentation::UnicodeSegmentation;

use crate::core::{Cell, Color, Point, Rect, Style, Surface, terminal_cell_width};

const fn colored_text_palette_color(index: u8) -> Color {
    match index & 0x0F {
        0x0 => Color::Rgb(0x00, 0x00, 0x00),
        0x1 => Color::Rgb(0xAA, 0x00, 0x00),
        0x2 => Color::Rgb(0x00, 0xAA, 0x00),
        0x3 => Color::Rgb(0xAA, 0x55, 0x00),
        0x4 => Color::Rgb(0x00, 0x00, 0xAA),
        0x5 => Color::Rgb(0xAA, 0x00, 0xAA),
        0x6 => Color::Rgb(0x00, 0xAA, 0xAA),
        0x7 => Color::Rgb(0xAA, 0xAA, 0xAA),
        0x8 => Color::Rgb(0x55, 0x55, 0x55),
        0x9 => Color::Rgb(0xFF, 0x55, 0x55),
        0xA => Color::Rgb(0x55, 0xFF, 0x55),
        0xB => Color::Rgb(0xFF, 0xFF, 0x55),
        0xC => Color::Rgb(0x55, 0x55, 0xFF),
        0xD => Color::Rgb(0xFF, 0x55, 0xFF),
        0xE => Color::Rgb(0x55, 0xFF, 0xFF),
        _ => Color::Rgb(0xFF, 0xFF, 0xFF),
    }
}

const fn colored_text_dos_color_index(index: u8) -> u8 {
    match index & 0x0F {
        0x0 => 0,
        0x1 => 4,
        0x2 => 2,
        0x3 => 6,
        0x4 => 1,
        0x5 => 5,
        0x6 => 3,
        0x7 => 7,
        0x8 => 8,
        0x9 => 12,
        0xA => 10,
        0xB => 14,
        0xC => 9,
        0xD => 13,
        0xE => 11,
        _ => 15,
    }
}

pub(super) const fn colored_text_dos_style(attribute: u8) -> Style {
    Style::new(
        colored_text_palette_color(colored_text_dos_color_index(attribute & 0x0F)),
        colored_text_palette_color(colored_text_dos_color_index((attribute >> 4) & 0x0F)),
    )
}

pub(super) fn draw_menu_text(
    surface: &mut Surface,
    position: Point,
    raw_text: &str,
    base_style: Style,
    hotkey_style: Style,
    surface_origin: Point,
    clip: Rect,
) {
    let mut x = position.x;
    let mut highlighted = false;
    for ch in raw_text.chars() {
        if ch == '~' {
            highlighted = !highlighted;
            continue;
        }

        let _ = surface.write_cell(
            Point::new(x, position.y),
            Cell::new(
                ch.to_string(),
                if highlighted {
                    hotkey_style
                } else {
                    base_style
                },
            ),
            surface_origin,
            clip,
        );
        x += 1;
    }
}

pub(super) fn marked_text_width(raw_text: &str) -> usize {
    raw_text.chars().filter(|ch| *ch != '~').count()
}

pub(super) fn text_mnemonic(raw_text: &str) -> Option<char> {
    let mut chars = raw_text.chars();
    while let Some(ch) = chars.next() {
        if ch == '~' {
            return chars.next().map(|mnemonic| mnemonic.to_ascii_uppercase());
        }
    }

    None
}

pub(super) fn byte_index_at_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .map(|(index, _)| index)
        .nth(char_index)
        .unwrap_or(text.len())
}

#[derive(Debug, Clone, Copy)]
pub(super) struct GraphemeCell<'a> {
    pub(super) text: &'a str,
    pub(super) start_char: usize,
    pub(super) end_char: usize,
    pub(super) width: usize,
}

pub(super) fn grapheme_cells(text: &str) -> Vec<GraphemeCell<'_>> {
    let mut start_char = 0usize;
    text.graphemes(true)
        .map(|grapheme| {
            let char_len = grapheme.chars().count();
            let cell = GraphemeCell {
                text: grapheme,
                start_char,
                end_char: start_char + char_len,
                width: terminal_cell_width(grapheme).max(1),
            };
            start_char += char_len;
            cell
        })
        .collect()
}

pub(super) fn display_width_up_to_char(text: &str, char_index: usize) -> usize {
    grapheme_cells(text)
        .into_iter()
        .take_while(|cell| cell.start_char < char_index)
        .map(|cell| cell.width)
        .sum()
}

pub(super) fn char_index_for_display_column(text: &str, display_column: usize) -> usize {
    let mut column = 0usize;
    for cell in grapheme_cells(text) {
        let next = column + cell.width;
        if display_column < next {
            let offset = display_column.saturating_sub(column);
            if offset == 0 {
                return cell.start_char;
            }
            if cell.width <= 1 {
                return cell.start_char;
            }
            return if offset * 2 < cell.width {
                cell.start_char
            } else {
                cell.end_char
            };
        }
        column = next;
    }
    text.chars().count()
}
