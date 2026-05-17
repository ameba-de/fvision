use crate::core::{Cell, Point, Rect, Style, Surface};

/// Visual state for framed top-level views.
///
/// Free Vision distinguishes active, inactive, and dragging frames. The drag
/// state is not interactive yet in Rust, but the draw path should already
/// model it explicitly so later window movement does not require another
/// theming refactor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FrameVisualState {
    Inactive,
    Active,
    Dragging,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DragInteraction {
    MouseMove {
        offset: Point,
    },
    MouseGrow {
        resize_offset: Point,
        original_bounds: Rect,
    },
    KeyboardResizeMove {
        original_bounds: Rect,
        original_zoom_rect: Option<Rect>,
        allow_resize: bool,
    },
}

/// A themed value with an optional control-specific override.
///
/// This keeps the first theming refactor practical: widgets can participate in
/// global theme changes while still allowing explicit per-widget styling to
/// survive instead of being overwritten every time the root theme changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Themed<T> {
    themed: T,
    local_override: Option<T>,
}

impl<T: Copy> Themed<T> {
    pub(super) const fn new(themed: T) -> Self {
        Self {
            themed,
            local_override: None,
        }
    }

    pub(super) fn resolve(&self) -> T {
        self.local_override.unwrap_or(self.themed)
    }

    pub(super) fn apply_theme(&mut self, themed: T) {
        self.themed = themed;
    }

    pub(super) fn set_override(&mut self, value: T) {
        self.local_override = Some(value);
    }
}

pub(super) fn write_shadow_overlay(
    surface: &mut Surface,
    position: Point,
    shadow_style: Style,
    surface_origin: Point,
    clip: Rect,
) {
    if !clip.contains(position) {
        return;
    }

    let local_x = position.x - surface_origin.x;
    let local_y = position.y - surface_origin.y;
    if local_x < 0 || local_y < 0 {
        return;
    }

    let Some(existing) = surface.get(local_x as u16, local_y as u16).cloned() else {
        return;
    };

    let _ = surface.write_cell(
        position,
        Cell::new(existing.symbol, shadow_style),
        surface_origin,
        clip,
    );
}

pub(super) fn clamp_window_origin(window_bounds: Rect, desktop_bounds: Rect) -> Point {
    if desktop_bounds.size.is_empty() {
        return window_bounds.origin;
    }

    // Keep at least part of the frame reachable after a terminal resize.
    // For ordinary windows we do not recentre or resize them automatically,
    // but we also do not allow them to drift completely outside the desktop.
    let min_x = desktop_bounds.left() - window_bounds.size.width as i32 + 1;
    let max_x = desktop_bounds.right() - 1;
    let min_y = desktop_bounds.top();
    let max_y = desktop_bounds.bottom() - 1;

    Point::new(
        window_bounds.origin.x.clamp(min_x, max_x),
        window_bounds.origin.y.clamp(min_y, max_y),
    )
}

pub(super) fn clamp_dialog_origin(dialog_bounds: Rect, desktop_bounds: Rect) -> Point {
    if desktop_bounds.size.is_empty() {
        return dialog_bounds.origin;
    }

    // Dialogs are not meant to disappear partly off-screen. Unlike ordinary
    // windows, they stay fully inside the desktop so the title bar remains
    // consistently reachable while moving them with mouse or keyboard.
    let min_x = desktop_bounds.left();
    let max_x = desktop_bounds.right() - dialog_bounds.size.width as i32;
    let min_y = desktop_bounds.top();
    let max_y = desktop_bounds.bottom() - dialog_bounds.size.height as i32;

    Point::new(
        dialog_bounds.origin.x.clamp(min_x, max_x.max(min_x)),
        dialog_bounds.origin.y.clamp(min_y, max_y.max(min_y)),
    )
}
