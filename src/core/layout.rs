//! Portable constraint-layout primitives for terminal-cell user interfaces.
//!
//! Layout operates in two phases. Widgets first report normalized size
//! constraints for the available area, then containers assign concrete
//! rectangles. Keeping these value types independent of widgets makes the
//! arithmetic reusable by declarative builders and future language ports.

use super::Size;

/// Primary direction of a linear retained layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutDirection {
    Row,
    Column,
}

/// Alignment within space not consumed by a child's arranged size.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutAlignment {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}

/// Kind of retained layout container.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutKind {
    Linear(LayoutDirection),
    Grid { columns: u16 },
}

/// Per-child retained layout metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayoutChildOptions {
    pub constraints: Option<SizeConstraints>,
    pub width_constraints: Option<AxisConstraints>,
    pub height_constraints: Option<AxisConstraints>,
    pub visibility: LayoutVisibility,
    pub row: Option<u16>,
    pub column: Option<u16>,
    pub row_span: u16,
    pub column_span: u16,
}

impl LayoutChildOptions {
    #[must_use]
    pub const fn with_constraints(mut self, constraints: SizeConstraints) -> Self {
        self.constraints = Some(constraints);
        self
    }

    /// Overrides only the horizontal intrinsic constraints.
    #[must_use]
    pub const fn with_width_constraints(mut self, constraints: AxisConstraints) -> Self {
        self.width_constraints = Some(constraints);
        self
    }

    /// Overrides only the vertical intrinsic constraints.
    #[must_use]
    pub const fn with_height_constraints(mut self, constraints: AxisConstraints) -> Self {
        self.height_constraints = Some(constraints);
        self
    }

    #[must_use]
    pub const fn with_visibility(mut self, visibility: LayoutVisibility) -> Self {
        self.visibility = visibility;
        self
    }

    #[must_use]
    pub const fn in_grid(mut self, row: u16, column: u16) -> Self {
        self.row = Some(row);
        self.column = Some(column);
        self
    }

    #[must_use]
    pub const fn with_span(mut self, row_span: u16, column_span: u16) -> Self {
        self.row_span = if row_span == 0 { 1 } else { row_span };
        self.column_span = if column_span == 0 { 1 } else { column_span };
        self
    }
}

impl Default for LayoutChildOptions {
    fn default() -> Self {
        Self {
            constraints: None,
            width_constraints: None,
            height_constraints: None,
            visibility: LayoutVisibility::Visible,
            row: None,
            column: None,
            row_span: 1,
            column_span: 1,
        }
    }
}

/// Visibility in both rendering and layout.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutVisibility {
    /// The widget is rendered, receives input, and participates in layout.
    #[default]
    Visible,
    /// The widget is not rendered or interactive but retains layout space.
    Hidden,
    /// The widget is absent from rendering, input, measurement, and spacing.
    Collapsed,
}

impl LayoutVisibility {
    #[must_use]
    pub const fn participates_in_layout(self) -> bool {
        !matches!(self, Self::Collapsed)
    }

    #[must_use]
    pub const fn is_rendered(self) -> bool {
        matches!(self, Self::Visible)
    }
}

/// Insets measured in terminal cells.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayoutInsets {
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
    pub left: u16,
}

impl LayoutInsets {
    pub const ZERO: Self = Self::all(0);

    #[must_use]
    pub const fn new(top: u16, right: u16, bottom: u16, left: u16) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    #[must_use]
    pub const fn all(value: u16) -> Self {
        Self::new(value, value, value, value)
    }

    #[must_use]
    pub const fn symmetric(vertical: u16, horizontal: u16) -> Self {
        Self::new(vertical, horizontal, vertical, horizontal)
    }

    #[must_use]
    pub const fn horizontal(self) -> u16 {
        self.left.saturating_add(self.right)
    }

    #[must_use]
    pub const fn vertical(self) -> u16 {
        self.top.saturating_add(self.bottom)
    }
}

/// One axis of a widget's measured constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AxisConstraints {
    pub minimum: u16,
    pub preferred: u16,
    /// `None` means that the axis has no authored maximum.
    pub maximum: Option<u16>,
    pub stretch: u16,
}

impl AxisConstraints {
    #[must_use]
    pub const fn new(minimum: u16, preferred: u16, maximum: Option<u16>) -> Self {
        Self {
            minimum,
            preferred,
            maximum,
            stretch: 0,
        }
        .normalized()
    }

    #[must_use]
    pub const fn fixed(size: u16) -> Self {
        Self::new(size, size, Some(size))
    }

    #[must_use]
    pub const fn flexible(minimum: u16, preferred: u16, stretch: u16) -> Self {
        Self {
            minimum,
            preferred,
            maximum: None,
            stretch,
        }
        .normalized()
    }

    #[must_use]
    pub const fn with_stretch(mut self, stretch: u16) -> Self {
        self.stretch = stretch;
        self
    }

    #[must_use]
    pub const fn normalized(mut self) -> Self {
        if let Some(maximum) = self.maximum {
            if self.minimum > maximum {
                self.minimum = maximum;
            }
            if self.preferred > maximum {
                self.preferred = maximum;
            }
        }
        if self.preferred < self.minimum {
            self.preferred = self.minimum;
        }
        self
    }

    #[must_use]
    pub const fn clamp(self, value: u16) -> u16 {
        let value = if value < self.minimum {
            self.minimum
        } else {
            value
        };
        match self.maximum {
            Some(maximum) if value > maximum => maximum,
            Some(_) | None => value,
        }
    }
}

impl Default for AxisConstraints {
    fn default() -> Self {
        Self::new(0, 0, None)
    }
}

/// Measured constraints on both widget axes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SizeConstraints {
    pub width: AxisConstraints,
    pub height: AxisConstraints,
}

impl SizeConstraints {
    #[must_use]
    pub const fn new(width: AxisConstraints, height: AxisConstraints) -> Self {
        Self { width, height }
    }

    #[must_use]
    pub const fn fixed(size: Size) -> Self {
        Self::new(
            AxisConstraints::fixed(size.width),
            AxisConstraints::fixed(size.height),
        )
    }

    #[must_use]
    pub const fn preferred_size(self) -> Size {
        Size::new(self.width.preferred, self.height.preferred)
    }

    #[must_use]
    pub const fn minimum_size(self) -> Size {
        Size::new(self.width.minimum, self.height.minimum)
    }
}

/// Space made available while measuring a widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeasureContext {
    pub available: Size,
}

impl MeasureContext {
    #[must_use]
    pub const fn new(available: Size) -> Self {
        Self { available }
    }
}

/// Authored target for one top-level size axis.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AxisSizeTarget {
    /// Use the measured preferred content size.
    #[default]
    Content,
    /// Request an exact number of terminal cells before environmental clamping.
    Cells(u16),
    /// Request an integer percentage of the usable desktop axis.
    Percent(u16),
    /// Request the complete usable desktop axis.
    Fill,
}

impl AxisSizeTarget {
    #[must_use]
    pub const fn normalized(self) -> Self {
        match self {
            Self::Percent(value) if value > 100 => Self::Percent(100),
            other => other,
        }
    }

    #[must_use]
    pub const fn resolve(self, desktop: u16, content: u16) -> u16 {
        match self.normalized() {
            Self::Content => content,
            Self::Cells(value) => value,
            Self::Percent(value) => {
                let result = (desktop as u32 * value as u32 + 50) / 100;
                if result > u16::MAX as u32 {
                    u16::MAX
                } else {
                    result as u16
                }
            }
            Self::Fill => desktop,
        }
    }
}

/// Complete responsive policy for one top-level size axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AxisSizePolicy {
    pub target: AxisSizeTarget,
    pub minimum: u16,
    pub maximum: Option<u16>,
}

impl AxisSizePolicy {
    #[must_use]
    pub const fn new(target: AxisSizeTarget) -> Self {
        Self {
            target,
            minimum: 0,
            maximum: None,
        }
    }

    #[must_use]
    pub const fn with_minimum(mut self, minimum: u16) -> Self {
        self.minimum = minimum;
        self
    }

    #[must_use]
    pub const fn with_maximum(mut self, maximum: u16) -> Self {
        self.maximum = Some(maximum);
        self
    }

    #[must_use]
    pub const fn normalized(mut self) -> Self {
        self.target = self.target.normalized();
        if let Some(maximum) = self.maximum
            && self.minimum > maximum
        {
            self.minimum = maximum;
        }
        self
    }

    /// Resolves the target and authored constraints inside the physical
    /// viewport envelope. The physical envelope always wins on tiny terminals.
    #[must_use]
    pub const fn resolve(self, desktop: u16, content: u16, physical_maximum: u16) -> u16 {
        let policy = self.normalized();
        let mut result = policy.target.resolve(desktop, content);
        if result < policy.minimum {
            result = policy.minimum;
        }
        if let Some(maximum) = policy.maximum
            && result > maximum
        {
            result = maximum;
        }
        if result > physical_maximum {
            physical_maximum
        } else {
            result
        }
    }
}

impl Default for AxisSizePolicy {
    fn default() -> Self {
        Self::new(AxisSizeTarget::Content)
    }
}

/// Signals whether a mutation requires rendering or geometry recomputation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LayoutInvalidation {
    #[default]
    None,
    Render,
    Layout,
}

impl LayoutInvalidation {
    #[must_use]
    pub const fn merge(self, other: Self) -> Self {
        if (self as u8) >= (other as u8) {
            self
        } else {
            other
        }
    }
}

/// One participant in weighted surplus allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeightedAllocation {
    pub size: u16,
    pub maximum: Option<u16>,
    pub weight: u16,
}

impl WeightedAllocation {
    #[must_use]
    pub const fn new(size: u16, maximum: Option<u16>, weight: u16) -> Self {
        Self {
            size,
            maximum,
            weight,
        }
    }

    const fn remaining_capacity(self) -> u16 {
        match self.maximum {
            Some(maximum) => maximum.saturating_sub(self.size),
            None => u16::MAX.saturating_sub(self.size),
        }
    }
}

/// Distributes surplus cells proportionally, reallocating shares from capped
/// participants and using largest remainders with source-order tie breaking.
pub fn distribute_weighted_surplus(items: &mut [WeightedAllocation], mut surplus: u16) -> u16 {
    while surplus > 0 {
        let total_weight: u32 = items
            .iter()
            .filter(|item| item.weight > 0 && item.remaining_capacity() > 0)
            .map(|item| u32::from(item.weight))
            .sum();
        if total_weight == 0 {
            break;
        }

        let round_surplus = surplus;
        let mut allocated = 0u16;
        let mut remainders = Vec::with_capacity(items.len());
        for (index, item) in items.iter_mut().enumerate() {
            let capacity = item.remaining_capacity();
            if item.weight == 0 || capacity == 0 {
                remainders.push((index, 0u32));
                continue;
            }
            let numerator = u32::from(round_surplus) * u32::from(item.weight);
            let share = (numerator / total_weight)
                .min(u32::from(capacity))
                .min(u32::from(surplus)) as u16;
            item.size = item.size.saturating_add(share);
            surplus -= share;
            allocated = allocated.saturating_add(share);
            remainders.push((index, numerator % total_weight));
        }

        remainders.sort_by(|(left_index, left), (right_index, right)| {
            right.cmp(left).then_with(|| left_index.cmp(right_index))
        });
        for (index, _) in remainders {
            if surplus == 0 {
                break;
            }
            let item = &mut items[index];
            if item.weight > 0 && item.remaining_capacity() > 0 {
                item.size = item.size.saturating_add(1);
                surplus -= 1;
                allocated = allocated.saturating_add(1);
            }
        }

        if allocated == 0 {
            break;
        }
    }
    surplus
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_constraints_normalize_invalid_ranges() {
        assert_eq!(
            AxisConstraints::new(8, 3, Some(5)),
            AxisConstraints {
                minimum: 5,
                preferred: 5,
                maximum: Some(5),
                stretch: 0,
            }
        );
    }

    #[test]
    fn responsive_axis_targets_resolve_and_clamp() {
        assert_eq!(AxisSizeTarget::Percent(50).resolve(80, 9), 40);
        assert_eq!(AxisSizeTarget::Percent(150).resolve(80, 9), 80);
        assert_eq!(AxisSizeTarget::Content.resolve(80, 23), 23);
        assert_eq!(AxisSizeTarget::Fill.resolve(80, 23), 80);

        let policy = AxisSizePolicy::new(AxisSizeTarget::Percent(75))
            .with_minimum(60)
            .with_maximum(120);
        assert_eq!(policy.resolve(80, 10, 80), 60);
        assert_eq!(policy.resolve(200, 10, 200), 120);
        assert_eq!(policy.resolve(200, 10, 90), 90);
    }

    #[test]
    fn weighted_surplus_matches_one_to_two_example() {
        let mut items = [
            WeightedAllocation::new(0, None, 1),
            WeightedAllocation::new(0, None, 2),
        ];
        assert_eq!(distribute_weighted_surplus(&mut items, 6), 0);
        assert_eq!([items[0].size, items[1].size], [2, 4]);
    }

    #[test]
    fn weighted_surplus_uses_source_order_for_equal_remainders() {
        let mut items = [
            WeightedAllocation::new(0, None, 1),
            WeightedAllocation::new(0, None, 1),
            WeightedAllocation::new(0, None, 1),
        ];
        assert_eq!(distribute_weighted_surplus(&mut items, 2), 0);
        assert_eq!([items[0].size, items[1].size, items[2].size], [1, 1, 0]);
    }

    #[test]
    fn weighted_surplus_redistributes_after_maximum() {
        let mut items = [
            WeightedAllocation::new(0, Some(1), 1),
            WeightedAllocation::new(0, None, 1),
        ];
        assert_eq!(distribute_weighted_surplus(&mut items, 6), 0);
        assert_eq!([items[0].size, items[1].size], [1, 5]);
    }

    #[test]
    fn weighted_surplus_returns_unallocated_cells() {
        let mut items = [WeightedAllocation::new(0, Some(2), 1)];
        assert_eq!(distribute_weighted_surplus(&mut items, 5), 3);
        assert_eq!(items[0].size, 2);
    }

    #[test]
    fn hidden_and_collapsed_have_distinct_layout_semantics() {
        assert!(LayoutVisibility::Hidden.participates_in_layout());
        assert!(!LayoutVisibility::Hidden.is_rendered());
        assert!(!LayoutVisibility::Collapsed.participates_in_layout());
    }
}
