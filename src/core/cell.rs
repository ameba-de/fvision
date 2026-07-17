//! Cell-based rendering primitives.

use crate::core::{Point, Rect, Size, Style};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// One visible terminal cell.
///
/// The symbol is stored as a `String` so the public API can accept UTF-8 from
/// the start, even though width handling will become more sophisticated later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub symbol: String,
    pub style: Style,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            symbol: " ".to_string(),
            style: Style::default(),
        }
    }
}

impl Cell {
    #[must_use]
    pub fn new(symbol: impl Into<String>, style: Style) -> Self {
        Self {
            symbol: symbol.into(),
            style,
        }
    }
}

/// Returns the terminal cell width FVision should reserve for one grapheme.
///
/// Emoji-like graphemes are treated as width 2 before consulting
/// `unicode-width`. This is intentionally conservative: even when the active
/// font cannot draw a particular emoji and the terminal shows a fallback box,
/// mainstream terminals still reserve a two-cell emoji slot.
#[must_use]
pub fn terminal_cell_width(symbol: &str) -> usize {
    if terminal_wide_emoji_sequence(symbol) {
        return 2;
    }

    UnicodeWidthStr::width(symbol)
}

fn terminal_wide_emoji_sequence(symbol: &str) -> bool {
    let mut char_count = 0usize;
    let mut has_emoji_scalar = false;
    let mut has_keycap_marker = false;
    let mut has_sequence_marker = false;
    let mut regional_indicators = 0usize;

    for ch in symbol.chars() {
        char_count += 1;
        let code = ch as u32;
        if is_regional_indicator(code) {
            regional_indicators += 1;
            has_emoji_scalar = true;
        }
        if is_emoji_presentation_scalar(code) {
            has_emoji_scalar = true;
        }
        if code == 0x20E3 {
            has_keycap_marker = true;
        }
        if matches!(code, 0x200D | 0x20E3 | 0xFE0F)
            || (0x1F3FB..=0x1F3FF).contains(&code)
            || (0xE0020..=0xE007F).contains(&code)
        {
            has_sequence_marker = true;
        }
    }

    has_keycap_marker
        || regional_indicators >= 2
        || (has_emoji_scalar && (has_sequence_marker || char_count > 1))
        || symbol
            .chars()
            .next()
            .is_some_and(|ch| is_wide_single_emoji_scalar(ch as u32))
}

fn is_regional_indicator(code: u32) -> bool {
    (0x1F1E6..=0x1F1FF).contains(&code)
}

fn is_wide_single_emoji_scalar(code: u32) -> bool {
    (0x1F300..=0x1FAFF).contains(&code)
}

fn is_emoji_presentation_scalar(code: u32) -> bool {
    is_regional_indicator(code)
        || is_wide_single_emoji_scalar(code)
        || matches!(
            code,
            0x00A9
                | 0x00AE
                | 0x203C
                | 0x2049
                | 0x2122
                | 0x2139
                | 0x2194..=0x21AA
                | 0x231A..=0x231B
                | 0x2328
                | 0x23CF
                | 0x23E9..=0x23F3
                | 0x23F8..=0x23FA
                | 0x24C2
                | 0x25AA..=0x25AB
                | 0x25B6
                | 0x25C0
                | 0x25FB..=0x25FE
                | 0x2600..=0x27BF
                | 0x2934..=0x2935
                | 0x2B05..=0x2B55
                | 0x3030
                | 0x303D
                | 0x3297
                | 0x3299
        )
}

/// An off-screen cell buffer used as the drawing target for widgets.
///
/// Rendering into a surface first keeps clipping and redraw logic in the
/// runtime instead of scattering it through terminal escape-sequence code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surface {
    size: Size,
    cells: Vec<Cell>,
    color_table_16: Option<super::ColorTable16>,
}

#[derive(Debug, Clone)]
struct SurfaceRows<'a> {
    cells: &'a [Cell],
    width: usize,
    next_row: usize,
    height: usize,
}

impl<'a> Iterator for SurfaceRows<'a> {
    type Item = &'a [Cell];

    fn next(&mut self) -> Option<Self::Item> {
        if self.next_row >= self.height {
            return None;
        }
        let start = self.next_row * self.width;
        self.next_row += 1;
        Some(&self.cells[start..start + self.width])
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.height - self.next_row;
        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for SurfaceRows<'_> {}

impl std::iter::FusedIterator for SurfaceRows<'_> {}

impl Surface {
    #[must_use]
    pub fn new(size: Size) -> Self {
        // The surface is a dense 2D grid flattened into one vector so we have
        // a simple base for future diffing and damage tracking.
        let len = size.width as usize * size.height as usize;
        Self {
            size,
            cells: vec![Cell::default(); len],
            color_table_16: None,
        }
    }

    /// Returns the optional physical palette requested for 16-color outputs.
    #[must_use]
    pub const fn color_table_16(&self) -> Option<super::ColorTable16> {
        self.color_table_16
    }

    /// Sets the physical palette hint used by programmable 16-color outputs.
    pub fn set_color_table_16(&mut self, color_table: Option<super::ColorTable16>) {
        self.color_table_16 = color_table;
    }

    #[must_use]
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Iterates exactly `height` rows, each containing exactly `width` cells.
    ///
    /// A zero-width surface therefore yields `height` empty rows.
    #[must_use]
    pub fn rows(&self) -> impl ExactSizeIterator<Item = &[Cell]> {
        SurfaceRows {
            cells: &self.cells,
            width: self.size.width as usize,
            next_row: 0,
            height: self.size.height as usize,
        }
    }

    #[must_use]
    pub fn get(&self, x: u16, y: u16) -> Option<&Cell> {
        self.index_of(x, y).map(|index| &self.cells[index])
    }

    pub fn set(&mut self, x: u16, y: u16, cell: Cell) -> Option<()> {
        let index = self.index_of(x, y)?;
        self.cells[index] = cell;
        Some(())
    }

    pub fn clear(&mut self, cell: Cell) {
        self.cells.fill(cell);
    }

    /// Writes one cell if it survives clipping and maps into the current
    /// surface.
    ///
    /// `surface_origin` lets callers draw in an absolute coordinate space while
    /// still rendering into a local off-screen buffer.
    pub fn write_cell(
        &mut self,
        position: Point,
        cell: Cell,
        surface_origin: Point,
        clip: Rect,
    ) -> Option<()> {
        if !clip.contains(position) {
            return None;
        }

        let local_x = position.x - surface_origin.x;
        let local_y = position.y - surface_origin.y;

        if local_x < 0 || local_y < 0 {
            return None;
        }

        self.set(local_x as u16, local_y as u16, cell)
    }

    /// Writes text into the surface using a grapheme/display-width aware cell
    /// model.
    pub fn write_text(
        &mut self,
        origin: Point,
        text: &str,
        style: Style,
        surface_origin: Point,
        clip: Rect,
    ) {
        let mut offset = 0i32;
        for grapheme in text.graphemes(true) {
            let position = origin.offset(offset, 0);
            let _ = self.write_cell(
                position,
                Cell::new(grapheme.to_string(), style),
                surface_origin,
                clip,
            );
            offset += terminal_cell_width(grapheme).max(1) as i32;
        }
    }

    fn index_of(&self, x: u16, y: u16) -> Option<usize> {
        // Returning `None` makes out-of-bounds writes explicit while the higher
        // level clipping layer is still being built.
        if x >= self.size.width || y >= self.size.height {
            return None;
        }

        Some(y as usize * self.size.width as usize + x as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_cell_width_treats_emoji_sequences_as_wide() {
        assert_eq!(terminal_cell_width("😶‍🌫️"), 2);
        assert_eq!(terminal_cell_width("🇦🇩"), 2);
        assert_eq!(terminal_cell_width("🏳️‍🌈"), 2);
        assert_eq!(terminal_cell_width("#️⃣"), 2);
        assert_eq!(terminal_cell_width("☠️"), 2);
        assert_eq!(terminal_cell_width("👩🏻"), 2);
    }

    #[test]
    fn write_text_advances_by_terminal_cell_width() {
        let mut surface = Surface::new(Size::new(6, 1));
        surface.write_text(
            Point::new(0, 0),
            "A🇦🇩B",
            Style::default(),
            Point::new(0, 0),
            Rect::new(0, 0, 6, 1),
        );

        assert_eq!(surface.get(0, 0).unwrap().symbol, "A");
        assert_eq!(surface.get(1, 0).unwrap().symbol, "🇦🇩");
        assert_eq!(surface.get(3, 0).unwrap().symbol, "B");
    }

    #[test]
    fn empty_axis_surfaces_keep_exact_non_panicking_row_semantics() {
        for (size, expected_rows, expected_width) in [
            (Size::new(0, 5), 5, 0),
            (Size::new(5, 0), 0, 5),
            (Size::new(0, 0), 0, 0),
            (Size::new(3, 2), 2, 3),
        ] {
            let mut surface = Surface::new(size);
            {
                let mut rows = surface.rows();
                assert_eq!(rows.len(), expected_rows);
                assert!(rows.all(|row| row.len() == expected_width));
            }
            if size.is_empty() {
                assert_eq!(surface.get(0, 0), None);
                assert_eq!(surface.set(0, 0, Cell::default()), None);
            } else {
                assert!(surface.get(0, 0).is_some());
                assert_eq!(surface.set(0, 0, Cell::default()), Some(()));
            }
            surface.clear(Cell::new("x", Style::default()));
            assert_eq!(surface.clone(), surface);
        }
    }
}
