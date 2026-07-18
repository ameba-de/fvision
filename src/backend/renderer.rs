use std::io::{self, Write};

use crate::core::{Cell, Point, Style, Surface, terminal_cell_width};

use super::control::{
    TerminalControl, TerminalControlProfile, write_control_with_profile,
    write_cursor_position_with_profile, write_style_with_profile_table_and_policy,
};
use super::glyph::write_glyph_with_profile;
use super::{AnsiBackend, RenderMetrics};

impl AnsiBackend {
    /// Clears the visible target with the terminal's default rendition while
    /// a host resize is in progress, then drops retained output state so the
    /// stable frame is repainted completely.
    pub(crate) fn blank_for_resize<W: Write>(&mut self, writer: &mut W) -> io::Result<()> {
        let control_profile = TerminalControlProfile::from_capabilities(self.capabilities);
        write_control_with_profile(writer, control_profile, TerminalControl::HideCursor)?;
        write_control_with_profile(writer, control_profile, TerminalControl::ResetStyle)?;
        write_control_with_profile(writer, control_profile, TerminalControl::CursorHome)?;
        write_control_with_profile(writer, control_profile, TerminalControl::ClearScreen)?;
        writer.flush()?;
        self.invalidate_render_cache();
        Ok(())
    }

    /// Renders the current surface using ANSI/VT escape sequences.
    ///
    /// This backend keeps the previous frame and only repaints changed cells.
    /// That avoids the visible flicker of clear-and-redraw rendering and is a
    /// much closer fit to FVision's buffered screen model.
    pub(crate) fn render_to<W: Write>(
        &mut self,
        writer: &mut W,
        surface: &Surface,
        cursor_position: Option<Point>,
    ) -> io::Result<()> {
        self.configure_fixed_ansi16_output(surface.color_table_16());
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
        if self.last_surface.as_ref() == Some(surface) {
            if self.last_cursor_position == cursor_position {
                return Ok(());
            }

            self.render_cursor_change_only(writer, control_profile, cursor_position)?;
            self.last_cursor_position = cursor_position;
            return Ok(());
        }

        self.last_style = None;
        let previous_surface = self.last_surface.take();
        let render_result = self.render_to_counted_with_previous(
            writer,
            surface,
            cursor_position,
            control_profile,
            previous_surface.as_ref(),
            self.last_cursor_position,
        );

        if render_result.is_ok() {
            self.last_surface = Some(surface.clone());
            self.last_cursor_position = cursor_position;
        } else {
            self.last_surface = previous_surface;
        }
        render_result
    }

    fn render_cursor_change_only<W: Write>(
        &mut self,
        writer: &mut RenderWriter<'_, W>,
        control_profile: TerminalControlProfile,
        cursor_position: Option<Point>,
    ) -> io::Result<()> {
        if let Some(cursor) = cursor_position {
            write_cursor_position_with_profile(
                writer,
                control_profile,
                cursor.y as u16,
                cursor.x as u16,
            )?;
            writer.metrics.cursor_moves += 1;
            write_control_with_profile(writer, control_profile, TerminalControl::ShowCursor)?;
        } else {
            write_control_with_profile(writer, control_profile, TerminalControl::HideCursor)?;
        }
        writer.flush()
    }

    fn render_to_counted_with_previous<W: Write>(
        &mut self,
        writer: &mut RenderWriter<'_, W>,
        surface: &Surface,
        cursor_position: Option<Point>,
        control_profile: TerminalControlProfile,
        previous_surface: Option<&Surface>,
        previous_cursor_position: Option<Point>,
    ) -> io::Result<()> {
        if previous_surface.is_none() || previous_cursor_position.is_some() {
            write_control_with_profile(writer, control_profile, TerminalControl::HideCursor)?;
        }

        let initial_repaint = previous_surface.is_none();
        let resized_repaint =
            previous_surface.is_some_and(|previous| previous.size() != surface.size());
        let full_repaint = initial_repaint || resized_repaint;

        let mut output_cursor = None;
        if full_repaint {
            writer.metrics.full_repaints += 1;
            write_control_with_profile(writer, control_profile, TerminalControl::CursorHome)?;
            if initial_repaint {
                write_control_with_profile(writer, control_profile, TerminalControl::ClearScreen)?;
            }
            output_cursor = Some(Point::new(0, 0));
            for (row_index, row) in surface.rows().enumerate() {
                self.render_row(
                    writer,
                    control_profile,
                    row_index as u16,
                    row,
                    &mut output_cursor,
                )?;
            }
        } else if let Some(previous) = previous_surface {
            let mut sparse_run_groups = Vec::new();
            for (y, (current_row, previous_row)) in surface.rows().zip(previous.rows()).enumerate()
            {
                if current_row == previous_row {
                    continue;
                }
                if row_contains_wide_glyph(current_row) || row_contains_wide_glyph(previous_row) {
                    self.render_row(
                        writer,
                        control_profile,
                        y as u16,
                        current_row,
                        &mut output_cursor,
                    )?;
                    continue;
                }
                collect_sparse_row_runs(
                    &mut sparse_run_groups,
                    y as u16,
                    current_row,
                    previous_row,
                );
            }
            self.render_sparse_run_groups(
                writer,
                control_profile,
                &sparse_run_groups,
                &mut output_cursor,
            )?;

            write_control_with_profile(writer, control_profile, TerminalControl::ResetStyle)?;
            if let Some(cursor) = cursor_position {
                self.write_cursor_move(writer, control_profile, cursor, &mut output_cursor)?;
                write_control_with_profile(writer, control_profile, TerminalControl::ShowCursor)?;
            }
            writer.flush()?;
            return Ok(());
        }

        write_control_with_profile(writer, control_profile, TerminalControl::ResetStyle)?;
        if let Some(cursor) = cursor_position {
            self.write_cursor_move(writer, control_profile, cursor, &mut output_cursor)?;
            write_control_with_profile(writer, control_profile, TerminalControl::ShowCursor)?;
        }
        writer.flush()?;
        Ok(())
    }

    fn render_sparse_run_groups<W: Write>(
        &mut self,
        writer: &mut RenderWriter<'_, W>,
        control_profile: TerminalControlProfile,
        run_groups: &[SparseRunGroup<'_>],
        output_cursor: &mut Option<Point>,
    ) -> io::Result<()> {
        for group in run_groups {
            self.write_style(writer, control_profile, group.style)?;
            for run in &group.runs {
                self.write_cursor_move(
                    writer,
                    control_profile,
                    Point::new(run.x as i32, run.y as i32),
                    output_cursor,
                )?;
                let mut x = run.x as i32;
                for cell in run.cells {
                    let width = cell_display_width(&cell.symbol).max(1) as i32;
                    writer.metrics.cell_updates += 1;
                    self.write_symbol(writer, control_profile, &cell.symbol)?;
                    x += width;
                    *output_cursor =
                        Some(Point::new(x.min(run.row_width as i32 - 1), run.y as i32));
                }
            }
        }
        Ok(())
    }

    fn render_row<W: Write>(
        &mut self,
        writer: &mut RenderWriter<'_, W>,
        control_profile: TerminalControlProfile,
        row_index: u16,
        row: &[crate::core::Cell],
        output_cursor: &mut Option<Point>,
    ) -> io::Result<()> {
        writer.metrics.row_repaints += 1;
        if row.is_empty() {
            return Ok(());
        }

        if row_contains_wide_glyph(row) {
            return self.render_positioned_row(
                writer,
                control_profile,
                row_index,
                row,
                output_cursor,
            );
        }

        self.write_cursor_move(
            writer,
            control_profile,
            Point::new(0, row_index as i32),
            output_cursor,
        )?;

        let mut x = 0usize;
        while x < row.len() {
            let cell = &row[x];
            let width = cell_display_width(&cell.symbol).max(1);
            self.write_style(writer, control_profile, cell.style)?;
            self.write_symbol(writer, control_profile, &cell.symbol)?;
            x += width;
            *output_cursor = Some(Point::new(
                x.min(row.len().saturating_sub(1)) as i32,
                row_index as i32,
            ));
        }
        Ok(())
    }

    fn render_positioned_row<W: Write>(
        &mut self,
        writer: &mut RenderWriter<'_, W>,
        control_profile: TerminalControlProfile,
        row_index: u16,
        row: &[crate::core::Cell],
        output_cursor: &mut Option<Point>,
    ) -> io::Result<()> {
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

        // Some terminals render missing-font emoji fallbacks with an actual
        // cursor advance different from the logical two-cell emoji slot. After
        // drawing a wide/emoji row, do not trust relative moves from here.
        *output_cursor = None;
        Ok(())
    }

    fn write_cursor_move<W: Write>(
        &self,
        writer: &mut RenderWriter<'_, W>,
        control_profile: TerminalControlProfile,
        target: Point,
        output_cursor: &mut Option<Point>,
    ) -> io::Result<()> {
        if let Some(current) = *output_cursor {
            if current == target {
                return Ok(());
            }
            if target.x == 0 && target.y == current.y + 1 {
                writer.write_all(b"\r\n")?;
                writer.metrics.cursor_moves += 1;
                *output_cursor = Some(target);
                return Ok(());
            }
            if target.y == current.y {
                if target.x == 0 {
                    writer.write_all(b"\r")?;
                } else {
                    write_relative_cursor_move(writer, target.x - current.x, 'C', 'D')?;
                }
                writer.metrics.cursor_moves += 1;
                *output_cursor = Some(target);
                return Ok(());
            }
            if target.x == current.x {
                write_relative_cursor_move(writer, target.y - current.y, 'B', 'A')?;
                writer.metrics.cursor_moves += 1;
                *output_cursor = Some(target);
                return Ok(());
            }
        }

        write_cursor_position_with_profile(
            writer,
            control_profile,
            target.y as u16,
            target.x as u16,
        )?;
        writer.metrics.cursor_moves += 1;
        *output_cursor = Some(target);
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

        write_style_with_profile_table_and_policy(
            writer,
            control_profile,
            self.capabilities,
            style,
            self.color_table_16,
            self.preserve_ansi16_slots,
            self.ansi16_color_policy,
        )?;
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
    terminal_cell_width(symbol)
}

fn row_contains_wide_glyph(row: &[crate::core::Cell]) -> bool {
    row.iter().any(|cell| cell_display_width(&cell.symbol) != 1)
}

struct SparseRun<'a> {
    y: u16,
    x: u16,
    row_width: u16,
    cells: &'a [Cell],
}

struct SparseRunGroup<'a> {
    style: Style,
    runs: Vec<SparseRun<'a>>,
}

fn collect_sparse_row_runs<'a>(
    groups: &mut Vec<SparseRunGroup<'a>>,
    y: u16,
    current_row: &'a [Cell],
    previous_row: &[Cell],
) {
    let mut x = 0usize;
    while x < current_row.len() {
        if current_row[x] == previous_row[x] {
            x += 1;
            continue;
        }

        let start = x;
        let style = current_row[x].style;
        while x < current_row.len()
            && current_row[x] != previous_row[x]
            && current_row[x].style == style
        {
            x += 1;
        }
        push_sparse_run(
            groups,
            style,
            SparseRun {
                y,
                x: start as u16,
                row_width: current_row.len() as u16,
                cells: &current_row[start..x],
            },
        );
    }
}

fn push_sparse_run<'a>(groups: &mut Vec<SparseRunGroup<'a>>, style: Style, run: SparseRun<'a>) {
    if let Some(group) = groups.iter_mut().find(|group| group.style == style) {
        group.runs.push(run);
    } else {
        groups.push(SparseRunGroup {
            style,
            runs: vec![run],
        });
    }
}

fn write_relative_cursor_move<W: Write>(
    writer: &mut W,
    delta: i32,
    positive_direction: char,
    negative_direction: char,
) -> io::Result<()> {
    let direction = if delta >= 0 {
        positive_direction
    } else {
        negative_direction
    };
    write!(writer, "\x1b[{}{direction}", delta.abs())
}
