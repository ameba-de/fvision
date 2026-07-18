use crate::core::{Cell, ControlThemeSet, Point, Rect, Style, Surface, Theme};

use super::{HelpContext, NO_HELP_CONTEXT, Themed, WidgetId};

/// A non-interactive single-line progress indicator.
///
/// FVision does not include a stock progress bar, so this is a deliberate
/// Rust extension for long-running tasks. It keeps the API small on purpose:
/// a numeric range, a current position, and an optional centered percentage
/// label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressBar {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    min: u32,
    max: u32,
    position: u32,
    label: bool,
    empty_style: Themed<Style>,
    filled_style: Themed<Style>,
    label_style: Themed<Style>,
}

impl ProgressBar {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, min: u32, max: u32) -> Self {
        let theme = Theme::default();
        let mut progress_bar = Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            min,
            max,
            position: min,
            label: false,
            empty_style: Themed::new(theme.desktop_controls.progress_bar.empty_style),
            filled_style: Themed::new(theme.desktop_controls.progress_bar.filled_style),
            label_style: Themed::new(theme.desktop_controls.progress_bar.label_style),
        };
        progress_bar.clamp_position();
        progress_bar
    }

    #[must_use]
    pub fn new(id: WidgetId, min: u32, max: u32) -> Self {
        Self::with_bounds(id, Rect::default(), min, max)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub const fn with_label(mut self, label: bool) -> Self {
        self.label = label;
        self
    }

    #[must_use]
    pub fn with_position(mut self, position: u32) -> Self {
        self.position = position;
        self.clamp_position();
        self
    }

    pub(super) fn set_position(&mut self, position: u32) -> bool {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let clamped = position.clamp(lower, upper);
        let changed = self.position != clamped;
        self.position = clamped;
        changed
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.empty_style
            .apply_theme(controls.progress_bar.empty_style);
        self.filled_style
            .apply_theme(controls.progress_bar.filled_style);
        self.label_style
            .apply_theme(controls.progress_bar.label_style);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let width = self.bounds.size.width as usize;
        if width == 0 {
            return;
        }

        let filled_width = self.filled_width(width);
        let empty_style = self.empty_style.resolve();
        let filled_style = self.filled_style.resolve();

        for offset in 0..width {
            let style = if offset < filled_width {
                filled_style
            } else {
                empty_style
            };
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }

        if !self.label {
            return;
        }

        let text = format!("{}%", self.percent_complete());
        let text_width = text.chars().count();
        if text_width == 0 || text_width > width {
            return;
        }
        let start = (width - text_width) / 2;
        let emphasis = self.label_style.resolve();
        for (index, ch) in text.chars().enumerate() {
            let column = start + index;
            let segment_style = if column < filled_width {
                filled_style
            } else {
                empty_style
            };
            let label_style = Style {
                foreground: emphasis.foreground,
                background: segment_style.background,
                bold: emphasis.bold,
                underline: emphasis.underline,
                reverse: emphasis.reverse,
            };
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(column as i32, 0),
                Cell::new(ch.to_string(), label_style),
                surface_origin,
                clipped_bounds,
            );
        }
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;
        hit_bounds.contains(point).then_some(self.id)
    }

    fn clamp_position(&mut self) {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        self.position = self.position.clamp(lower, upper);
    }

    fn filled_width(&self, width: usize) -> usize {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let span = upper.saturating_sub(lower);
        if span == 0 {
            return width;
        }
        let completed = self.position.saturating_sub(lower);
        ((completed as u64 * width as u64) / span as u64) as usize
    }

    fn percent_complete(&self) -> u32 {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let span = upper.saturating_sub(lower);
        if span == 0 {
            return 100;
        }
        let completed = self.position.saturating_sub(lower);
        ((completed as u64 * 100) / span as u64) as u32
    }
}
