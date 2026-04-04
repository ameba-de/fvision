//! Cell-based rendering primitives.

use crate::core::{Point, Rect, Size, Style};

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

/// An off-screen cell buffer used as the drawing target for widgets.
///
/// Rendering into a surface first keeps clipping and redraw logic in the
/// runtime instead of scattering it through terminal escape-sequence code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surface {
    size: Size,
    cells: Vec<Cell>,
}

impl Surface {
    #[must_use]
    pub fn new(size: Size) -> Self {
        // The surface is a dense 2D grid flattened into one vector so we have
        // a simple base for future diffing and damage tracking.
        let len = size.width as usize * size.height as usize;
        Self {
            size,
            cells: vec![Cell::default(); len],
        }
    }

    #[must_use]
    pub const fn size(&self) -> Size {
        self.size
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

    /// Writes text into the surface using a simple one-scalar-value-per-cell
    /// model for now.
    ///
    /// This is sufficient for the initial architecture work and basic UTF-8
    /// handling, while full grapheme and display-width support can be added
    /// later without changing the surface ownership model.
    pub fn write_text(
        &mut self,
        origin: Point,
        text: &str,
        style: Style,
        surface_origin: Point,
        clip: Rect,
    ) {
        for (offset, ch) in text.chars().enumerate() {
            let position = origin.offset(offset as i32, 0);
            let _ = self.write_cell(
                position,
                Cell::new(ch.to_string(), style),
                surface_origin,
                clip,
            );
        }
    }

    /// Draws a simple ASCII frame.
    ///
    /// ASCII is used for the first pass so the rendering rules stay obvious
    /// while the retained tree and clipping behavior are still being settled.
    pub fn draw_frame(
        &mut self,
        rect: Rect,
        style: Style,
        surface_origin: Point,
        clip: Rect,
    ) {
        if rect.size.width < 2 || rect.size.height < 2 {
            return;
        }

        let left = rect.left();
        let right = rect.right() - 1;
        let top = rect.top();
        let bottom = rect.bottom() - 1;

        let _ = self.write_cell(
            Point::new(left, top),
            Cell::new("+", style),
            surface_origin,
            clip,
        );
        let _ = self.write_cell(
            Point::new(right, top),
            Cell::new("+", style),
            surface_origin,
            clip,
        );
        let _ = self.write_cell(
            Point::new(left, bottom),
            Cell::new("+", style),
            surface_origin,
            clip,
        );
        let _ = self.write_cell(
            Point::new(right, bottom),
            Cell::new("+", style),
            surface_origin,
            clip,
        );

        for x in (left + 1)..right {
            let _ = self.write_cell(
                Point::new(x, top),
                Cell::new("-", style),
                surface_origin,
                clip,
            );
            let _ = self.write_cell(
                Point::new(x, bottom),
                Cell::new("-", style),
                surface_origin,
                clip,
            );
        }

        for y in (top + 1)..bottom {
            let _ = self.write_cell(
                Point::new(left, y),
                Cell::new("|", style),
                surface_origin,
                clip,
            );
            let _ = self.write_cell(
                Point::new(right, y),
                Cell::new("|", style),
                surface_origin,
                clip,
            );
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
