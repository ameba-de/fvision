use std::io::{self, Write};

use unicode_width::UnicodeWidthStr;

use crate::core::{Color, Point, Style, Surface};

use super::AnsiBackend;
use super::color::{TerminalOutputColor, terminal_output_color};
use super::glyph::{TerminalOutputGlyph, terminal_output_glyph};

impl AnsiBackend {
    /// Renders the current surface using ANSI/VT escape sequences.
    ///
    /// This backend keeps the previous frame and only repaints changed cells.
    /// That avoids the visible flicker of clear-and-redraw rendering and is a
    /// much closer fit to FV's buffered screen model.
    pub(crate) fn render_to<W: Write>(
        &mut self,
        writer: &mut W,
        surface: &Surface,
        cursor_position: Option<Point>,
    ) -> io::Result<()> {
        self.last_style = None;
        writer.write_all(b"\x1b[?25l")?;

        let full_repaint = self
            .last_surface
            .as_ref()
            .is_none_or(|previous| previous.size() != surface.size());

        if full_repaint {
            writer.write_all(b"\x1b[H\x1b[2J")?;
            for (row_index, row) in surface.rows().enumerate() {
                self.render_row(writer, row_index as u16, row)?;
            }
        } else if let Some(previous) = self.last_surface.clone() {
            for y in 0..surface.size().height {
                let current_row = surface
                    .rows()
                    .nth(y as usize)
                    .expect("surface row in bounds");
                let previous_row = previous
                    .rows()
                    .nth(y as usize)
                    .expect("previous surface row in bounds");
                if row_contains_wide_glyph(current_row) || row_contains_wide_glyph(previous_row) {
                    if current_row != previous_row {
                        self.render_row(writer, y, current_row)?;
                    }
                    continue;
                }
                for x in 0..surface.size().width {
                    let current = surface.get(x, y).expect("surface cell in bounds");
                    let prior = previous.get(x, y).expect("previous surface cell in bounds");
                    if current == prior {
                        continue;
                    }

                    self.write_cursor_position(writer, y, x)?;
                    self.write_style(writer, current.style)?;
                    self.write_symbol(writer, &current.symbol)?;
                }
            }
        }

        writer.write_all(b"\x1b[0m")?;
        if let Some(cursor) = cursor_position {
            self.write_cursor_position(writer, cursor.y as u16, cursor.x as u16)?;
            writer.write_all(b"\x1b[?25h")?;
        }
        writer.flush()?;
        self.last_surface = Some(surface.clone());
        Ok(())
    }

    fn render_row<W: Write>(
        &mut self,
        writer: &mut W,
        row_index: u16,
        row: &[crate::core::Cell],
    ) -> io::Result<()> {
        let mut x = 0usize;
        while x < row.len() {
            let cell = &row[x];
            let width = cell_display_width(&cell.symbol).max(1);
            self.write_style(writer, cell.style)?;
            self.write_cursor_position(writer, row_index, x as u16)?;
            self.write_symbol(writer, &cell.symbol)?;
            x += width;
        }
        Ok(())
    }

    fn write_cursor_position<W: Write>(
        &self,
        writer: &mut W,
        row: u16,
        column: u16,
    ) -> io::Result<()> {
        write!(writer, "\x1b[{};{}H", row + 1, column + 1)
    }

    fn write_style<W: Write>(&mut self, writer: &mut W, style: Style) -> io::Result<()> {
        if self.last_style == Some(style) {
            return Ok(());
        }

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

        self.write_foreground(writer, style.foreground)?;
        self.write_background(writer, style.background)?;
        write!(writer, "m")?;

        self.last_style = Some(style);
        Ok(())
    }

    fn write_symbol<W: Write>(&self, writer: &mut W, symbol: &str) -> io::Result<()> {
        match terminal_output_glyph(self.capabilities.glyph_mode, symbol) {
            TerminalOutputGlyph::Text(text) => writer.write_all(text.as_bytes()),
            TerminalOutputGlyph::Ascii(ch) => write!(writer, "{ch}"),
            TerminalOutputGlyph::Acs(ch) => {
                writer.write_all(b"\x1b(0")?;
                writer.write_all(&[ch])?;
                writer.write_all(b"\x1b(B")
            }
        }
    }

    fn write_foreground<W: Write>(&self, writer: &mut W, color: Color) -> io::Result<()> {
        match terminal_output_color(self.capabilities.color_mode, color) {
            TerminalOutputColor::Default => write!(writer, ";39"),
            TerminalOutputColor::Ansi16(index) if index < 8 => write!(writer, ";3{index}"),
            TerminalOutputColor::Ansi16(index) => write!(writer, ";9{}", index - 8),
            TerminalOutputColor::Ansi256(index) => write!(writer, ";38;5;{index}"),
            TerminalOutputColor::Rgb(r, g, b) => write!(writer, ";38;2;{r};{g};{b}"),
        }
    }

    fn write_background<W: Write>(&self, writer: &mut W, color: Color) -> io::Result<()> {
        match terminal_output_color(self.capabilities.color_mode, color) {
            TerminalOutputColor::Default => write!(writer, ";49"),
            TerminalOutputColor::Ansi16(index) if index < 8 => write!(writer, ";4{index}"),
            TerminalOutputColor::Ansi16(index) => write!(writer, ";10{}", index - 8),
            TerminalOutputColor::Ansi256(index) => write!(writer, ";48;5;{index}"),
            TerminalOutputColor::Rgb(r, g, b) => write!(writer, ";48;2;{r};{g};{b}"),
        }
    }
}

fn cell_display_width(symbol: &str) -> usize {
    UnicodeWidthStr::width(symbol)
}

fn row_contains_wide_glyph(row: &[crate::core::Cell]) -> bool {
    row.iter().any(|cell| cell_display_width(&cell.symbol) != 1)
}
