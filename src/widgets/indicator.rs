use crate::core::{Cell, Point, Rect, Style, Surface};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Indicator {
    width: u16,
    location: Point,
    modified: bool,
    auto_indent: bool,
    word_wrap: bool,
}

impl Indicator {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            width: 14,
            location: Point::new(0, 0),
            modified: false,
            auto_indent: false,
            word_wrap: false,
        }
    }

    #[must_use]
    pub const fn width(&self) -> u16 {
        self.width
    }

    #[must_use]
    pub const fn bounds_in(&self, window_bounds: Rect) -> Rect {
        Rect::new(
            window_bounds.left() + 2,
            window_bounds.bottom() - 1,
            self.width,
            1,
        )
    }

    pub fn set_value(
        &mut self,
        location: Point,
        auto_indent: bool,
        modified: bool,
        word_wrap: bool,
    ) {
        self.location = location;
        self.auto_indent = auto_indent;
        self.modified = modified;
        self.word_wrap = word_wrap;
    }

    #[must_use]
    pub const fn location(&self) -> Point {
        self.location
    }

    #[must_use]
    pub const fn modified(&self) -> bool {
        self.modified
    }

    #[must_use]
    pub const fn auto_indent(&self) -> bool {
        self.auto_indent
    }

    #[must_use]
    pub const fn word_wrap(&self) -> bool {
        self.word_wrap
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
        frame_char: char,
    ) {
        let Some(indicator_clip) = bounds.intersect(clip) else {
            return;
        };

        for x in bounds.left()..bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, bounds.top()),
                Cell::new(frame_char.to_string(), style),
                surface_origin,
                indicator_clip,
            );
        }

        if self.auto_indent {
            let _ = surface.write_cell(
                Point::new(bounds.left(), bounds.top()),
                Cell::new("I", style),
                surface_origin,
                indicator_clip,
            );
        }
        if self.modified {
            let _ = surface.write_cell(
                Point::new(bounds.left() + 1, bounds.top()),
                Cell::new("M", style),
                surface_origin,
                indicator_clip,
            );
        }
        if self.word_wrap {
            let _ = surface.write_cell(
                Point::new(bounds.left() + 2, bounds.top()),
                Cell::new("W", style),
                surface_origin,
                indicator_clip,
            );
        }

        let location_text = format!(" {}:{} ", self.location.y + 1, self.location.x + 1);
        let colon_pos = location_text.find(':').map(|index| index + 1).unwrap_or(1) as i32;
        let start = bounds.left() + 9 - colon_pos;
        surface.write_text(
            Point::new(start, bounds.top()),
            &location_text,
            style,
            surface_origin,
            indicator_clip,
        );
    }
}

impl Default for Indicator {
    fn default() -> Self {
        Self::new()
    }
}
