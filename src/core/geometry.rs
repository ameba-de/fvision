//! Basic geometry primitives for text UI layout.

/// A point in terminal cell coordinates.
///
/// We keep geometry signed so layout code can represent offsets and clipped
/// intermediate values before a point is known to be visible on screen.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    #[must_use]
    pub const fn offset(self, dx: i32, dy: i32) -> Self {
        Self::new(self.x + dx, self.y + dy)
    }
}

/// A width/height pair measured in terminal cells.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Size {
    pub width: u16,
    pub height: u16,
}

impl Size {
    #[must_use]
    pub const fn new(width: u16, height: u16) -> Self {
        Self { width, height }
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// A rectangular region in the terminal cell grid.
///
/// This is the basic unit for widget bounds, clipping, and later damage
/// tracking.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    #[must_use]
    pub const fn new(x: i32, y: i32, width: u16, height: u16) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    #[must_use]
    pub const fn left(self) -> i32 {
        self.origin.x
    }

    #[must_use]
    pub const fn top(self) -> i32 {
        self.origin.y
    }

    #[must_use]
    pub const fn right(self) -> i32 {
        self.origin.x + self.size.width as i32
    }

    #[must_use]
    pub const fn bottom(self) -> i32 {
        self.origin.y + self.size.height as i32
    }

    #[must_use]
    pub const fn contains(self, point: Point) -> bool {
        point.x >= self.left()
            && point.x < self.right()
            && point.y >= self.top()
            && point.y < self.bottom()
    }

    #[must_use]
    pub const fn translate(self, dx: i32, dy: i32) -> Self {
        Self {
            origin: self.origin.offset(dx, dy),
            size: self.size,
        }
    }

    #[must_use]
    pub fn intersect(self, other: Self) -> Option<Self> {
        // Intersections are the core of parent/child clipping in a retained
        // text UI. `None` means the region is fully clipped away.
        let left = self.left().max(other.left());
        let top = self.top().max(other.top());
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());

        if right <= left || bottom <= top {
            return None;
        }

        Some(Self::new(
            left,
            top,
            (right - left) as u16,
            (bottom - top) as u16,
        ))
    }
}
