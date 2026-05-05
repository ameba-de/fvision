use std::io::{self, Write};

use unicode_width::UnicodeWidthStr;

use crate::core::{Point, Style, Surface};

use super::control::{
    TerminalControl, TerminalControlProfile, write_control_with_profile,
    write_cursor_position_with_profile, write_style_with_profile,
};
use super::glyph::write_glyph_with_profile;
use super::{AnsiBackend, RenderMetrics};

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
        let mut metrics = RenderMetrics::default();
        {
            let mut writer = RenderWriter::new(writer, &mut metrics);
            self.render_to_counted(&mut writer, surface, cursor_position)?;
        }
        self.last_render_metrics = metrics;
        self.total_render_metrics.add_assign(metrics);
        Ok(())
    }

    fn render_to_counted<W: Write>(
        &mut self,
        writer: &mut RenderWriter<'_, W>,
        surface: &Surface,
        cursor_position: Option<Point>,
    ) -> io::Result<()> {
        let control_profile = TerminalControlProfile::from_capabilities(self.capabilities);
        self.last_style = None;
        write_control_with_profile(writer, control_profile, TerminalControl::HideCursor)?;

        let full_repaint = self
            .last_surface
            .as_ref()
            .is_none_or(|previous| previous.size() != surface.size());

        if full_repaint {
            writer.metrics.full_repaints += 1;
            write_control_with_profile(writer, control_profile, TerminalControl::CursorHome)?;
            write_control_with_profile(writer, control_profile, TerminalControl::ClearScreen)?;
            for (row_index, row) in surface.rows().enumerate() {
                self.render_row(writer, control_profile, row_index as u16, row)?;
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
                        self.render_row(writer, control_profile, y, current_row)?;
                    }
                    continue;
                }
                for x in 0..surface.size().width {
                    let current = surface.get(x, y).expect("surface cell in bounds");
                    let prior = previous.get(x, y).expect("previous surface cell in bounds");
                    if current == prior {
                        continue;
                    }

                    writer.metrics.cell_updates += 1;
                    write_cursor_position_with_profile(writer, control_profile, y, x)?;
                    writer.metrics.cursor_moves += 1;
                    self.write_style(writer, control_profile, current.style)?;
                    self.write_symbol(writer, control_profile, &current.symbol)?;
                }
            }
        }

        write_control_with_profile(writer, control_profile, TerminalControl::ResetStyle)?;
        if let Some(cursor) = cursor_position {
            write_cursor_position_with_profile(
                writer,
                control_profile,
                cursor.y as u16,
                cursor.x as u16,
            )?;
            writer.metrics.cursor_moves += 1;
            write_control_with_profile(writer, control_profile, TerminalControl::ShowCursor)?;
        }
        writer.flush()?;
        self.last_surface = Some(surface.clone());
        Ok(())
    }

    fn render_row<W: Write>(
        &mut self,
        writer: &mut RenderWriter<'_, W>,
        control_profile: TerminalControlProfile,
        row_index: u16,
        row: &[crate::core::Cell],
    ) -> io::Result<()> {
        writer.metrics.row_repaints += 1;
        let mut x = 0usize;
        while x < row.len() {
            let cell = &row[x];
            let width = cell_display_width(&cell.symbol).max(1);
            self.write_style(writer, control_profile, cell.style)?;
            write_cursor_position_with_profile(writer, control_profile, row_index, x as u16)?;
            writer.metrics.cursor_moves += 1;
            self.write_symbol(writer, control_profile, &cell.symbol)?;
            x += width;
        }
        Ok(())
    }

    fn write_style<W: Write>(
        &mut self,
        writer: &mut RenderWriter<'_, W>,
        control_profile: TerminalControlProfile,
        style: Style,
    ) -> io::Result<()> {
        if self.last_style == Some(style) {
            return Ok(());
        }

        write_style_with_profile(writer, control_profile, self.capabilities, style)?;
        writer.metrics.style_writes += 1;
        self.last_style = Some(style);
        Ok(())
    }

    fn write_symbol<W: Write>(
        &self,
        writer: &mut RenderWriter<'_, W>,
        control_profile: TerminalControlProfile,
        symbol: &str,
    ) -> io::Result<()> {
        writer.metrics.glyph_writes += 1;
        write_glyph_with_profile(writer, control_profile, self.capabilities, symbol)
    }
}

struct RenderWriter<'a, W> {
    inner: &'a mut W,
    metrics: &'a mut RenderMetrics,
}

impl<'a, W> RenderWriter<'a, W> {
    fn new(inner: &'a mut W, metrics: &'a mut RenderMetrics) -> Self {
        Self { inner, metrics }
    }
}

impl<W: Write> Write for RenderWriter<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buf)?;
        self.metrics.bytes_written += written;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

fn cell_display_width(symbol: &str) -> usize {
    UnicodeWidthStr::width(symbol)
}

fn row_contains_wide_glyph(row: &[crate::core::Cell]) -> bool {
    row.iter().any(|cell| cell_display_width(&cell.symbol) != 1)
}
