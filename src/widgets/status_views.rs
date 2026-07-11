use crate::core::{Cell, CommandId, ControlThemeSet, Point, Rect, Style, Surface, Theme};

use super::{HC_NO_CONTEXT, HelpContext, Themed, WidgetId, WidgetNode};

/// An updateable status text view.
///
/// FV's `TStatus` descends from `TParamText` and is meant to be updated by an
/// external activity. The Rust port keeps that same "passive status view"
/// spirit, but uses direct setter APIs instead of pointer-based parameter
/// blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusText {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    update_command: CommandId,
    text: String,
    style: Themed<Style>,
}

impl StatusText {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        update_command: CommandId,
        text: impl Into<String>,
    ) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            update_command,
            text: text.into(),
            style: Themed::new(theme.desktop_controls.gauge.normal_style),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, update_command: CommandId, text: impl Into<String>) -> Self {
        Self::with_bounds(id, Rect::default(), update_command, text)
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
    pub const fn update_command(&self) -> CommandId {
        self.update_command
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub(super) fn set_text_content(&mut self, text: impl Into<String>) -> bool {
        let text = text.into();
        let changed = self.text != text;
        self.text = text;
        changed
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        // FV status views do not use ordinary static-text colors. They map
        // through the owner's status palette, which in our theme model lives
        // next to the gauge family because both descend from `TStatus`.
        self.style.apply_theme(controls.gauge.normal_style);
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

        for (line_index, line) in self.text.lines().enumerate() {
            let y = absolute_bounds.top() + line_index as i32;
            if y >= absolute_bounds.bottom() {
                break;
            }

            surface.write_text(
                Point::new(absolute_bounds.left(), y),
                line,
                self.style.resolve(),
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

/// A desktop/application flavored status text view.
///
/// In FV, `TAppStatus` exists mainly to pick up the application palette
/// instead of dialog/window colors. In the Rust port the desktop owner already
/// provides that palette, so this wrapper is intentionally thin and semantic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppStatusText {
    inner: StatusText,
}

impl AppStatusText {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        update_command: CommandId,
        text: impl Into<String>,
    ) -> Self {
        Self {
            inner: StatusText::with_bounds(id, bounds, update_command, text),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, update_command: CommandId, text: impl Into<String>) -> Self {
        Self::with_bounds(id, Rect::default(), update_command, text)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.inner.id()
    }

    #[must_use]
    pub const fn update_command(&self) -> CommandId {
        self.inner.update_command()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.inner = self.inner.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.inner = self.inner.with_text(text);
        self
    }
}

impl From<AppStatusText> for WidgetNode {
    fn from(value: AppStatusText) -> Self {
        WidgetNode::StatusText(value.inner)
    }
}

/// A simple digital clock view.
///
/// FV's `TClockView` is a lightweight gadget that redraws a local time string.
/// The Rust port keeps it passive and non-focusable for now. It computes the
/// current time during drawing, so it updates whenever the application redraws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockView {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    style: Themed<Style>,
}

impl ClockView {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            style: Themed::new(theme.desktop_controls.gauge.other_style),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId) -> Self {
        Self::with_bounds(id, Rect::default())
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

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        // `TClockView` uses the owner's secondary color slot in Pascal.
        self.style.apply_theme(controls.gauge.other_style);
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
        let style = self.style.resolve();
        let width = self.bounds.size.width as usize;
        for offset in 0..width {
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        surface.write_text(
            absolute_bounds.origin,
            &current_local_time_string(),
            style,
            surface_origin,
            clipped_bounds,
        );
    }
}

#[cfg(unix)]
pub(super) fn current_local_time_string() -> String {
    use std::mem::MaybeUninit;

    unsafe {
        // SAFETY: `time` is called with a null output pointer because only the
        // returned value is needed.
        let now = libc::time(std::ptr::null_mut());
        // SAFETY: `local` is writable storage for `localtime_r`; on null
        // return we do not read it.
        let mut local = MaybeUninit::<libc::tm>::uninit();
        if libc::localtime_r(&now, local.as_mut_ptr()).is_null() {
            return "00:00:00".to_string();
        }
        // SAFETY: successful `localtime_r` fully initialized `local`.
        let local = local.assume_init();
        format!(
            "{:02}:{:02}:{:02}",
            local.tm_hour, local.tm_min, local.tm_sec
        )
    }
}

#[cfg(not(unix))]
pub(super) fn current_local_time_string() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let day_seconds = seconds % 86_400;
    let hour = day_seconds / 3_600;
    let minute = (day_seconds % 3_600) / 60;
    let second = day_seconds % 60;
    format!("{hour:02}:{minute:02}:{second:02}")
}
