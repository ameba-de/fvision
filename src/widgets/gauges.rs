use crate::core::{Cell, ControlThemeSet, Point, Rect, Style, Surface, Theme};

use super::{HC_NO_CONTEXT, HelpContext, Themed, WidgetId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GaugeState {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    min: u32,
    max: u32,
    current: u32,
    normal_style: Themed<Style>,
    other_style: Themed<Style>,
    highlight_style: Themed<Style>,
    empty_style: Themed<Style>,
    filled_style: Themed<Style>,
}

impl GaugeState {
    fn new(id: WidgetId, bounds: Rect, min: u32, max: u32) -> Self {
        let theme = Theme::default();
        let mut state = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            min,
            max,
            current: min,
            normal_style: Themed::new(theme.desktop_controls.gauge.normal_style),
            other_style: Themed::new(theme.desktop_controls.gauge.other_style),
            highlight_style: Themed::new(theme.desktop_controls.gauge.highlight_style),
            empty_style: Themed::new(theme.desktop_controls.gauge.empty_style),
            filled_style: Themed::new(theme.desktop_controls.gauge.filled_style),
        };
        state.clamp_current();
        state
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.normal_style.apply_theme(controls.gauge.normal_style);
        self.other_style.apply_theme(controls.gauge.other_style);
        self.highlight_style
            .apply_theme(controls.gauge.highlight_style);
        self.empty_style.apply_theme(controls.gauge.empty_style);
        self.filled_style.apply_theme(controls.gauge.filled_style);
    }

    fn set_current(&mut self, current: u32) -> bool {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let clamped = current.clamp(lower, upper);
        let changed = self.current != clamped;
        self.current = clamped;
        changed
    }

    fn clamp_current(&mut self) {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        self.current = self.current.clamp(lower, upper);
    }

    fn percent_complete(&self) -> u32 {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let span = upper.saturating_sub(lower);
        if span == 0 {
            return 100;
        }
        let completed = self.current.saturating_sub(lower);
        ((completed as u64 * 100) / span as u64) as u32
    }

    fn filled_width(&self, width: usize) -> usize {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let span = upper.saturating_sub(lower);
        if span == 0 {
            return width;
        }
        let completed = self.current.saturating_sub(lower);
        ((completed as u64 * width as u64) / span as u64) as usize
    }
}

/// A textual numeric gauge.
///
/// This mirrors the concrete `TGauge` behavior more closely than our Rust
/// `ProgressBar`: it is part of the status/gauge family and simply displays
/// the current value as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gauge {
    pub(super) state: GaugeState,
}

impl Gauge {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, min: u32, max: u32) -> Self {
        Self {
            state: GaugeState::new(id, bounds, min, max),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, min: u32, max: u32) -> Self {
        Self::with_bounds(id, Rect::default(), min, max)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.state.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.state.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.state.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.state.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_current(mut self, current: u32) -> Self {
        let _ = self.state.set_current(current);
        self
    }

    pub(super) fn set_current(&mut self, current: u32) -> bool {
        self.state.set_current(current)
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.state.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self
            .state
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let style = self.state.normal_style.resolve();
        for offset in 0..self.state.bounds.size.width as usize {
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        surface.write_text(
            absolute_bounds.origin,
            &self.state.current.to_string(),
            style,
            surface_origin,
            clipped_bounds,
        );
    }
}

/// A centered textual percentage gauge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PercentGauge {
    pub(super) state: GaugeState,
}

impl PercentGauge {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, min: u32, max: u32) -> Self {
        Self {
            state: GaugeState::new(id, bounds, min, max),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, min: u32, max: u32) -> Self {
        Self::with_bounds(id, Rect::default(), min, max)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.state.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.state.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.state.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.state.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_current(mut self, current: u32) -> Self {
        let _ = self.state.set_current(current);
        self
    }

    pub(super) fn set_current(&mut self, current: u32) -> bool {
        self.state.set_current(current)
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.state.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self
            .state
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let style = self.state.normal_style.resolve();
        let width = self.state.bounds.size.width as usize;
        for offset in 0..width {
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        let text = format!("{}%", self.state.percent_complete());
        let text_width = text.chars().count();
        let start = width.saturating_sub(text_width) / 2;
        surface.write_text(
            absolute_bounds.origin.offset(start as i32, 0),
            &text,
            style,
            surface_origin,
            clipped_bounds,
        );
    }
}

/// A filled bar gauge with centered percentage text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarGauge {
    pub(super) state: GaugeState,
}

impl BarGauge {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, min: u32, max: u32) -> Self {
        Self {
            state: GaugeState::new(id, bounds, min, max),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, min: u32, max: u32) -> Self {
        Self::with_bounds(id, Rect::default(), min, max)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.state.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.state.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.state.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.state.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_current(mut self, current: u32) -> Self {
        let _ = self.state.set_current(current);
        self
    }

    pub(super) fn set_current(&mut self, current: u32) -> bool {
        self.state.set_current(current)
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.state.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self
            .state
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let width = self.state.bounds.size.width as usize;
        if width == 0 {
            return;
        }
        let empty_style = self.state.empty_style.resolve();
        let filled_style = self.state.filled_style.resolve();
        let filled_width = self.state.filled_width(width);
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
        let text = format!("{}%", self.state.percent_complete());
        let text_width = text.chars().count();
        let start = width.saturating_sub(text_width) / 2;
        let label_style = if self.state.percent_complete() < 50 {
            empty_style
        } else {
            filled_style
        };
        surface.write_text(
            absolute_bounds.origin.offset(start as i32, 0),
            &text,
            label_style,
            surface_origin,
            clipped_bounds,
        );
    }
}

/// A left- or right-facing arrow fill gauge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrowGauge {
    pub(super) state: GaugeState,
    right: bool,
}

impl ArrowGauge {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, min: u32, max: u32, right: bool) -> Self {
        Self {
            state: GaugeState::new(id, bounds, min, max),
            right,
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, min: u32, max: u32, right: bool) -> Self {
        Self::with_bounds(id, Rect::default(), min, max, right)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.state.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.state.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.state.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.state.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_current(mut self, current: u32) -> Self {
        let _ = self.state.set_current(current);
        self
    }

    pub(super) fn set_current(&mut self, current: u32) -> bool {
        self.state.set_current(current)
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.state.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self
            .state
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let width = self.state.bounds.size.width as usize;
        let style = self.state.normal_style.resolve();
        let fill_width = self.state.filled_width(width);
        let arrow = if self.right { ">" } else { "<" };
        for offset in 0..width {
            let symbol = if self.right {
                if offset < fill_width { arrow } else { " " }
            } else if offset >= width.saturating_sub(fill_width) {
                arrow
            } else {
                " "
            };
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(symbol, style),
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

/// A one-cell spinner gauge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpinnerGauge {
    pub(super) state: GaugeState,
}

impl SpinnerGauge {
    const GLYPHS: [&'static str; 4] = ["│", "/", "─", "\\"];

    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect) -> Self {
        let mut state = GaugeState::new(id, bounds, 1, 4);
        let _ = state.set_current(1);
        Self { state }
    }
    #[must_use]
    pub fn new(id: WidgetId) -> Self {
        Self::with_bounds(id, Rect::default())
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.state.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.state.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.state.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.state.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_current(mut self, current: u32) -> Self {
        let _ = self.state.set_current(current);
        self
    }

    pub(super) fn set_current(&mut self, current: u32) -> bool {
        self.state.set_current(current)
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.state.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self
            .state
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let style = self.state.normal_style.resolve();
        let width = self.state.bounds.size.width as usize;
        for offset in 0..width {
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        let glyph_index = self.state.current.saturating_sub(1) as usize % Self::GLYPHS.len();
        let x = (width.saturating_sub(1) / 2) as i32;
        let _ = surface.write_cell(
            absolute_bounds.origin.offset(x, 0),
            Cell::new(Self::GLYPHS[glyph_index], style),
            surface_origin,
            clipped_bounds,
        );
    }
}
