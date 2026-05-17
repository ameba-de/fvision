use crate::core::{
    Cell, ControlThemeContext, KeyCode, KeyEvent, MouseButton, MouseEvent, Point, Rect, Style,
    Surface, Theme,
};

/// Orientation for a standard Free Vision scrollbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScrollBarOrientation {
    Horizontal,
    Vertical,
}

/// Options for `TWindow`-style standard scrollbars.
///
/// In Free Vision, `TWindow.StandardScrollBar(...)` is a helper that creates a
/// frame-edge scrollbar in one of the standard positions and optionally lets
/// it preprocess navigation keys. We keep that meaning explicit instead of
/// overloading ordinary child widgets with frame semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StandardScrollBarOptions {
    pub orientation: ScrollBarOrientation,
    pub handle_keyboard: bool,
}

impl StandardScrollBarOptions {
    #[must_use]
    pub const fn horizontal() -> Self {
        Self {
            orientation: ScrollBarOrientation::Horizontal,
            handle_keyboard: false,
        }
    }

    #[must_use]
    pub const fn vertical() -> Self {
        Self {
            orientation: ScrollBarOrientation::Vertical,
            handle_keyboard: false,
        }
    }

    #[must_use]
    pub const fn with_keyboard(mut self) -> Self {
        self.handle_keyboard = true;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScrollBarPart {
    ArrowBackward,
    ArrowForward,
    PageBackward,
    PageForward,
    Indicator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ScrollBarDrag {
    Indicator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct StandardScrollBar {
    pub(super) context: ControlThemeContext,
    pub(super) orientation: ScrollBarOrientation,
    handle_keyboard: bool,
    pub(super) value: i32,
    min: i32,
    max: i32,
    page_step: i32,
    arrow_step: i32,
    track_style: Style,
    arrow_style: Style,
    thumb_style: Style,
    disabled_track_style: Style,
    horizontal_left_arrow: char,
    horizontal_right_arrow: char,
    vertical_up_arrow: char,
    vertical_down_arrow: char,
    track_char: char,
    thumb_char: char,
    disabled_track_char: char,
    pub(super) drag: Option<ScrollBarDrag>,
}

impl StandardScrollBar {
    pub(super) fn new(
        options: StandardScrollBarOptions,
        theme: &Theme,
        context: ControlThemeContext,
    ) -> Self {
        let palette = theme.scrollbar_theme(context);
        let mut scrollbar = Self {
            context,
            orientation: options.orientation,
            handle_keyboard: options.handle_keyboard,
            value: 0,
            min: 0,
            max: 0,
            page_step: 1,
            arrow_step: 1,
            track_style: palette.track_style,
            arrow_style: palette.arrow_style,
            thumb_style: palette.thumb_style,
            disabled_track_style: palette.disabled_track_style,
            horizontal_left_arrow: palette.horizontal_left_arrow,
            horizontal_right_arrow: palette.horizontal_right_arrow,
            vertical_up_arrow: palette.vertical_up_arrow,
            vertical_down_arrow: palette.vertical_down_arrow,
            track_char: palette.track_char,
            thumb_char: palette.thumb_char,
            disabled_track_char: palette.disabled_track_char,
            drag: None,
        };
        scrollbar.apply_theme(theme);
        scrollbar
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        let palette = theme.scrollbar_theme(self.context);
        self.track_style = palette.track_style;
        self.arrow_style = palette.arrow_style;
        self.thumb_style = palette.thumb_style;
        self.disabled_track_style = palette.disabled_track_style;
        self.horizontal_left_arrow = palette.horizontal_left_arrow;
        self.horizontal_right_arrow = palette.horizontal_right_arrow;
        self.vertical_up_arrow = palette.vertical_up_arrow;
        self.vertical_down_arrow = palette.vertical_down_arrow;
        self.track_char = palette.track_char;
        self.thumb_char = palette.thumb_char;
        self.disabled_track_char = palette.disabled_track_char;
    }

    pub(super) fn apply_theme_in_context(&mut self, theme: &Theme, context: ControlThemeContext) {
        self.context = context;
        self.apply_theme(theme);
    }

    pub(super) fn set_params(
        &mut self,
        value: i32,
        min: i32,
        max: i32,
        page_step: i32,
        arrow_step: i32,
    ) {
        let max = max.max(min);
        let value = value.clamp(min, max);
        self.value = value;
        self.min = min;
        self.max = max;
        self.page_step = page_step.max(1);
        self.arrow_step = arrow_step.max(1);
    }

    pub(super) fn bounds_in(&self, window_bounds: Rect) -> Rect {
        match self.orientation {
            ScrollBarOrientation::Horizontal => Rect::new(
                window_bounds.left() + 2,
                window_bounds.bottom() - 1,
                window_bounds.size.width.saturating_sub(4),
                1,
            ),
            ScrollBarOrientation::Vertical => Rect::new(
                window_bounds.right() - 1,
                window_bounds.top() + 1,
                1,
                window_bounds.size.height.saturating_sub(2),
            ),
        }
    }

    fn span(&self, bounds: Rect) -> i32 {
        match self.orientation {
            ScrollBarOrientation::Horizontal => bounds.size.width as i32,
            ScrollBarOrientation::Vertical => bounds.size.height as i32,
        }
    }

    fn position_index(&self, span: i32) -> i32 {
        let span = span.max(3);
        let range = self.max - self.min;
        if range == 0 {
            1
        } else {
            (((self.value - self.min) * (span - 3)) + (range / 2)) / range + 1
        }
    }

    fn hit_part(&self, bounds: Rect, position: Point) -> Option<ScrollBarPart> {
        if !bounds.contains(position) {
            return None;
        }

        let mark = match self.orientation {
            ScrollBarOrientation::Horizontal => position.x - bounds.left(),
            ScrollBarOrientation::Vertical => position.y - bounds.top(),
        };
        let span = self.span(bounds).max(3);
        let pos = self.position_index(span);
        if mark >= pos && mark < pos + 1 {
            return Some(ScrollBarPart::Indicator);
        }

        if mark < 1 {
            Some(ScrollBarPart::ArrowBackward)
        } else if mark < pos {
            Some(ScrollBarPart::PageBackward)
        } else if mark < span - 1 {
            Some(ScrollBarPart::PageForward)
        } else {
            Some(ScrollBarPart::ArrowForward)
        }
    }

    fn scroll_step(&self, part: ScrollBarPart) -> i32 {
        let step = match part {
            ScrollBarPart::ArrowBackward | ScrollBarPart::ArrowForward => self.arrow_step,
            ScrollBarPart::PageBackward | ScrollBarPart::PageForward => self.page_step,
            ScrollBarPart::Indicator => 0,
        };
        match part {
            ScrollBarPart::ArrowBackward | ScrollBarPart::PageBackward => -step,
            ScrollBarPart::ArrowForward | ScrollBarPart::PageForward => step,
            ScrollBarPart::Indicator => 0,
        }
    }

    fn update_from_marker(&mut self, bounds: Rect, position: Point) {
        let span = self.span(bounds).max(3);
        let mark = match self.orientation {
            ScrollBarOrientation::Horizontal => position.x - bounds.left(),
            ScrollBarOrientation::Vertical => position.y - bounds.top(),
        }
        .clamp(0, span - 1);

        if self.max == self.min {
            return;
        }

        let mapped = (((mark) * (self.max - self.min)) + ((span - 1) / 2)) / (span - 1) + self.min;
        self.value = mapped.clamp(self.min, self.max);
    }

    pub(super) fn handle_key(&mut self, key: KeyEvent) -> bool {
        if !self.handle_keyboard {
            return false;
        }

        let maybe_value = match self.orientation {
            ScrollBarOrientation::Horizontal => match key.code {
                KeyCode::Left => Some(self.value - self.arrow_step),
                KeyCode::Right => Some(self.value + self.arrow_step),
                KeyCode::Home => Some(self.min),
                KeyCode::End => Some(self.max),
                _ => None,
            },
            ScrollBarOrientation::Vertical => match key.code {
                KeyCode::Up => Some(self.value - self.arrow_step),
                KeyCode::Down => Some(self.value + self.arrow_step),
                KeyCode::PageUp => Some(self.value - self.page_step),
                KeyCode::PageDown => Some(self.value + self.page_step),
                KeyCode::Home => Some(self.min),
                KeyCode::End => Some(self.max),
                _ => None,
            },
        };

        let Some(value) = maybe_value else {
            return false;
        };
        self.value = value.clamp(self.min, self.max);
        true
    }

    pub(super) fn handle_mouse(&mut self, mouse: MouseEvent, bounds: Rect) -> bool {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                let Some(part) = self.hit_part(bounds, position) else {
                    return false;
                };
                match part {
                    ScrollBarPart::Indicator => {
                        self.drag = Some(ScrollBarDrag::Indicator);
                    }
                    _ => {
                        self.value =
                            (self.value + self.scroll_step(part)).clamp(self.min, self.max);
                    }
                }
                true
            }
            MouseEvent::Move { position } | MouseEvent::Drag { position, .. } => {
                if matches!(self.drag, Some(ScrollBarDrag::Indicator)) {
                    self.update_from_marker(bounds, position);
                    true
                } else {
                    false
                }
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                if matches!(self.drag, Some(ScrollBarDrag::Indicator)) {
                    self.update_from_marker(bounds, position);
                    self.drag = None;
                    true
                } else {
                    false
                }
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => false,
        }
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
    ) {
        let span = self.span(bounds);
        if span <= 0 {
            return;
        }

        let arrow_back = match self.orientation {
            ScrollBarOrientation::Horizontal => self.horizontal_left_arrow,
            ScrollBarOrientation::Vertical => self.vertical_up_arrow,
        };
        let arrow_forward = match self.orientation {
            ScrollBarOrientation::Horizontal => self.horizontal_right_arrow,
            ScrollBarOrientation::Vertical => self.vertical_down_arrow,
        };
        let pos = self.position_index(span);

        for index in 0..span {
            let position = match self.orientation {
                ScrollBarOrientation::Horizontal => Point::new(bounds.left() + index, bounds.top()),
                ScrollBarOrientation::Vertical => Point::new(bounds.left(), bounds.top() + index),
            };
            let (symbol, style) = if index == 0 {
                (arrow_back, self.arrow_style)
            } else if index == span - 1 {
                (arrow_forward, self.arrow_style)
            } else if self.max == self.min {
                (self.disabled_track_char, self.disabled_track_style)
            } else if index == pos {
                (self.thumb_char, self.thumb_style)
            } else {
                (self.track_char, self.track_style)
            };

            let _ = surface.write_cell(
                position,
                Cell::new(symbol.to_string(), style),
                surface_origin,
                clip,
            );
        }
    }
}
