use crate::core::{
    AxisConstraints, Cell, CommandId, ControlThemeContext, ControlThemeSet, Event, FrameGlyphs,
    KeyEvent, LayoutAlignment, LayoutChildOptions, LayoutDirection, LayoutInsets,
    LayoutInvalidation, LayoutKind, MeasureContext, MouseEvent, Point, Rect, Size, SizeConstraints,
    Style, Surface, Theme, WeightedAllocation, distribute_weighted_surplus,
};

use super::widget_node::child_index_containing;
use super::{
    ButtonRole, EventResult, Feedback, HelpContext, NO_HELP_CONTEXT, Themed, WidgetId, WidgetNode,
};

/// Border shape used by [`BorderBox`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderBoxBorder {
    /// No visible frame; used by semantic retained layout containers.
    None,
    SingleBorder,
    DoubleBorder,
}

/// A lightweight bordered container with its own client coordinate space.
#[derive(Debug, Clone)]
pub struct BorderBox {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    border: BorderBoxBorder,
    frame_style: Themed<Style>,
    content_style: Themed<Style>,
    single_glyphs: Themed<FrameGlyphs>,
    double_glyphs: Themed<FrameGlyphs>,
    pub(super) children: Vec<WidgetNode>,
    child_layout: Vec<LayoutChildOptions>,
    intrinsic_constraints: Vec<SizeConstraints>,
    layout_kind: Option<LayoutKind>,
    padding: LayoutInsets,
    spacing: u16,
    main_alignment: LayoutAlignment,
    cross_alignment: LayoutAlignment,
}

impl BorderBox {
    #[must_use]
    pub(crate) fn new(id: WidgetId, bounds: Rect, border: BorderBoxBorder) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            border,
            frame_style: Themed::new(theme.window.active_frame_style),
            content_style: Themed::new(theme.dialog_controls.static_text_style),
            single_glyphs: Themed::new(FrameGlyphs::WINDOW_INACTIVE),
            double_glyphs: Themed::new(FrameGlyphs::WINDOW_ACTIVE),
            children: Vec::new(),
            child_layout: Vec::new(),
            intrinsic_constraints: Vec::new(),
            layout_kind: None,
            padding: LayoutInsets::ZERO,
            spacing: 0,
            main_alignment: LayoutAlignment::Start,
            cross_alignment: LayoutAlignment::Stretch,
        }
    }

    /// Creates a retained bordered client container without authored geometry.
    #[must_use]
    pub fn bordered(id: WidgetId, border: BorderBoxBorder) -> Self {
        Self::new(id, Rect::default(), border)
    }

    /// Creates a borderless retained row.
    #[must_use]
    pub fn row(id: WidgetId) -> Self {
        Self::layout(id, LayoutKind::Linear(LayoutDirection::Row))
    }

    /// Creates a borderless retained column.
    #[must_use]
    pub fn column(id: WidgetId) -> Self {
        Self::layout(id, LayoutKind::Linear(LayoutDirection::Column))
    }

    /// Creates a borderless retained grid with a fixed number of columns.
    #[must_use]
    pub fn grid(id: WidgetId, columns: u16) -> Self {
        Self::layout(
            id,
            LayoutKind::Grid {
                columns: columns.max(1),
            },
        )
    }

    fn layout(id: WidgetId, kind: LayoutKind) -> Self {
        let mut layout = Self::new(id, Rect::default(), BorderBoxBorder::None);
        layout.layout_kind = Some(kind);
        layout
    }

    pub(super) const fn is_layout(&self) -> bool {
        self.layout_kind.is_some()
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
    pub const fn border(&self) -> BorderBoxBorder {
        self.border
    }

    pub fn set_border(&mut self, border: BorderBoxBorder) {
        self.border = border;
    }

    #[must_use]
    pub const fn with_border(mut self, border: BorderBoxBorder) -> Self {
        self.border = border;
        self
    }

    #[must_use]
    pub const fn client_bounds(&self) -> Rect {
        let inset = self.border_inset();
        Rect::new(
            inset as i32,
            inset as i32,
            self.bounds
                .size
                .width
                .saturating_sub(inset.saturating_mul(2)),
            self.bounds
                .size
                .height
                .saturating_sub(inset.saturating_mul(2)),
        )
    }

    const fn border_inset(&self) -> u16 {
        match self.border {
            BorderBoxBorder::None => 0,
            BorderBoxBorder::SingleBorder | BorderBoxBorder::DoubleBorder => 1,
        }
    }

    #[must_use]
    pub const fn with_padding(mut self, padding: LayoutInsets) -> Self {
        self.padding = padding;
        self
    }

    #[must_use]
    pub const fn with_spacing(mut self, spacing: u16) -> Self {
        self.spacing = spacing;
        self
    }

    #[must_use]
    pub const fn with_main_alignment(mut self, alignment: LayoutAlignment) -> Self {
        self.main_alignment = alignment;
        self
    }

    #[must_use]
    pub const fn with_cross_alignment(mut self, alignment: LayoutAlignment) -> Self {
        self.cross_alignment = alignment;
        self
    }

    pub fn push_child(&mut self, child: impl Into<WidgetNode>) {
        self.push_layout_child(child, LayoutChildOptions::default());
    }

    pub fn push_layout_child(&mut self, child: impl Into<WidgetNode>, options: LayoutChildOptions) {
        let child = child.into();
        let intrinsic = child.measure(MeasureContext::new(Size::new(u16::MAX, u16::MAX)));
        self.children.push(child);
        self.child_layout.push(options);
        self.intrinsic_constraints.push(intrinsic);
        if self.layout_kind.is_none() {
            self.arrange_client_layout_children();
        }
    }

    pub(super) fn insert_child(&mut self, index: usize, child: impl Into<WidgetNode>) {
        let child = child.into();
        let intrinsic = child.measure(MeasureContext::new(Size::new(u16::MAX, u16::MAX)));
        let index = index.min(self.children.len());
        self.children.insert(index, child);
        self.child_layout
            .insert(index, LayoutChildOptions::default());
        self.intrinsic_constraints.insert(index, intrinsic);
        if self.layout_kind.is_some() {
            self.arrange(self.bounds);
        }
    }

    #[must_use]
    pub(super) fn child_count(&self) -> usize {
        self.children.len()
    }

    /// Appends an exact main-axis spacer to a retained row or column.
    pub fn push_fixed_spacer(&mut self, id: WidgetId, size: u16) {
        let Some(LayoutKind::Linear(direction)) = self.layout_kind else {
            return;
        };
        let main = AxisConstraints::fixed(size);
        let cross = AxisConstraints::flexible(0, 0, 1);
        self.push_layout_child(
            Self::new(id, Rect::default(), BorderBoxBorder::None),
            LayoutChildOptions::default().with_constraints(from_axes(main, cross, direction)),
        );
    }

    /// Appends a spacer that reserves `minimum` cells and receives surplus in
    /// proportion to `weight` on the containing layout's main axis.
    pub fn push_weighted_spacer(&mut self, id: WidgetId, minimum: u16, weight: u16) {
        let Some(LayoutKind::Linear(direction)) = self.layout_kind else {
            return;
        };
        let main = AxisConstraints::flexible(minimum, minimum, weight);
        let cross = AxisConstraints::flexible(0, 0, 1);
        self.push_layout_child(
            Self::new(id, Rect::default(), BorderBoxBorder::None),
            LayoutChildOptions::default().with_constraints(from_axes(main, cross, direction)),
        );
    }

    #[must_use]
    pub fn with_child(mut self, child: impl Into<WidgetNode>) -> Self {
        self.push_child(child);
        self
    }

    #[must_use]
    pub fn with_layout_child(
        mut self,
        child: impl Into<WidgetNode>,
        options: LayoutChildOptions,
    ) -> Self {
        self.push_layout_child(child, options);
        self
    }

    /// Changes a direct child's visibility and reports the required work.
    pub fn set_child_visibility(
        &mut self,
        id: WidgetId,
        visibility: crate::core::LayoutVisibility,
    ) -> LayoutInvalidation {
        let Some(index) = self.children.iter().position(|child| child.id() == id) else {
            return LayoutInvalidation::None;
        };
        self.ensure_layout_metadata();
        let previous = self.child_layout[index].visibility;
        if previous == visibility {
            return LayoutInvalidation::None;
        }
        self.child_layout[index].visibility = visibility;
        if previous.participates_in_layout() != visibility.participates_in_layout() {
            LayoutInvalidation::Layout
        } else {
            LayoutInvalidation::Render
        }
    }

    /// Overrides a direct child's measured constraints.
    pub fn set_child_constraints(
        &mut self,
        id: WidgetId,
        constraints: SizeConstraints,
    ) -> LayoutInvalidation {
        let Some(index) = self.children.iter().position(|child| child.id() == id) else {
            return LayoutInvalidation::None;
        };
        self.ensure_layout_metadata();
        if self.child_layout[index].constraints == Some(constraints) {
            return LayoutInvalidation::None;
        }
        self.child_layout[index].constraints = Some(constraints);
        LayoutInvalidation::Layout
    }

    /// Replaces all retained layout metadata for one direct child.
    pub fn set_child_layout_options(
        &mut self,
        id: WidgetId,
        options: LayoutChildOptions,
    ) -> LayoutInvalidation {
        let Some(index) = self.children.iter().position(|child| child.id() == id) else {
            return LayoutInvalidation::None;
        };
        self.ensure_layout_metadata();
        let previous = self.child_layout[index];
        if previous == options {
            return LayoutInvalidation::None;
        }
        self.child_layout[index] = options;
        let layout_changed = previous.constraints != options.constraints
            || previous.width_constraints != options.width_constraints
            || previous.height_constraints != options.height_constraints
            || previous.row != options.row
            || previous.column != options.column
            || previous.row_span != options.row_span
            || previous.column_span != options.column_span
            || previous.visibility.participates_in_layout()
                != options.visibility.participates_in_layout();
        if layout_changed {
            if self.layout_kind.is_some() {
                self.arrange(self.bounds);
            }
            LayoutInvalidation::Layout
        } else {
            LayoutInvalidation::Render
        }
    }

    #[must_use]
    pub fn measure(&self, context: MeasureContext) -> SizeConstraints {
        let inset = self.border_inset().saturating_mul(2);
        let available = Size::new(
            context
                .available
                .width
                .saturating_sub(inset)
                .saturating_sub(self.padding.horizontal()),
            context
                .available
                .height
                .saturating_sub(inset)
                .saturating_sub(self.padding.vertical()),
        );
        let Some(kind) = self.layout_kind else {
            return SizeConstraints::fixed(self.bounds.size);
        };
        let measured = match kind {
            LayoutKind::Linear(direction) => self.measure_linear(direction, available),
            LayoutKind::Grid { columns } => self.measure_grid(columns.max(1), available),
        };
        SizeConstraints::new(
            add_axis_insets(
                measured.width,
                inset.saturating_add(self.padding.horizontal()),
            ),
            add_axis_insets(
                measured.height,
                inset.saturating_add(self.padding.vertical()),
            ),
        )
    }

    /// Assigns this container and recursively arranges its retained children.
    pub(super) fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let Some(kind) = self.layout_kind else {
            self.arrange_client_layout_children();
            return;
        };
        self.ensure_layout_metadata();
        let client = self.client_bounds();
        let content = Rect::new(
            i32::from(self.padding.left),
            i32::from(self.padding.top),
            client.size.width.saturating_sub(self.padding.horizontal()),
            client.size.height.saturating_sub(self.padding.vertical()),
        );
        match kind {
            LayoutKind::Linear(direction) => self.arrange_linear(direction, content),
            LayoutKind::Grid { columns } => self.arrange_grid(columns.max(1), content),
        }
    }

    /// Arranges a top-level or manually hosted layout inside `bounds`.
    pub(crate) fn arrange_in(&mut self, bounds: Rect) {
        self.arrange(bounds);
    }

    /// Refreshes cached intrinsic measurements after a retained child mutation.
    pub(super) fn refresh_retained_layout(&mut self) -> bool {
        let mut changed = false;
        for child in &mut self.children {
            changed |= child.refresh_retained_layout();
        }
        self.ensure_layout_metadata();
        for (index, child) in self.children.iter().enumerate() {
            let measured = child.measure(MeasureContext::new(Size::new(u16::MAX, u16::MAX)));
            if self.intrinsic_constraints[index] != measured {
                self.intrinsic_constraints[index] = measured;
                changed = true;
            }
        }
        if changed && self.layout_kind.is_some() {
            self.arrange(self.bounds);
        }
        changed
    }

    fn arrange_client_layout_children(&mut self) {
        let client = self.client_bounds();
        let bounds = Rect::new(0, 0, client.size.width, client.size.height);
        for child in &mut self.children {
            let _ = child.arrange_layout_root(bounds);
        }
    }

    fn ensure_layout_metadata(&mut self) {
        self.child_layout
            .resize(self.children.len(), LayoutChildOptions::default());
        while self.intrinsic_constraints.len() < self.children.len() {
            let index = self.intrinsic_constraints.len();
            self.intrinsic_constraints.push(
                self.children[index].measure(MeasureContext::new(Size::new(u16::MAX, u16::MAX))),
            );
        }
    }

    fn child_constraints(&self, index: usize, available: Size) -> SizeConstraints {
        let options = self.child_layout.get(index).copied().unwrap_or_default();
        let mut constraints = if let Some(constraints) = options.constraints {
            constraints
        } else if matches!(&self.children[index], WidgetNode::StaticText(_))
            || matches!(
                &self.children[index],
                WidgetNode::BorderBox(layout) if layout.layout_kind.is_some()
            )
        {
            self.children[index].measure(MeasureContext::new(available))
        } else {
            self.intrinsic_constraints
                .get(index)
                .copied()
                .unwrap_or_else(|| self.children[index].measure(MeasureContext::new(available)))
        };
        if let Some(width) = options.width_constraints {
            constraints.width = width;
        }
        if let Some(height) = options.height_constraints {
            constraints.height = height;
        }
        constraints
    }

    fn participating_indices(&self) -> Vec<usize> {
        self.children
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                self.child_layout
                    .get(*index)
                    .copied()
                    .unwrap_or_default()
                    .visibility
                    .participates_in_layout()
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn visible_child(&self, index: usize) -> bool {
        self.child_layout
            .get(index)
            .copied()
            .unwrap_or_default()
            .visibility
            .is_rendered()
    }

    fn measure_linear(&self, direction: LayoutDirection, available: Size) -> SizeConstraints {
        let indices = self.participating_indices();
        let gap = self
            .spacing
            .saturating_mul(indices.len().saturating_sub(1) as u16);
        let trailing_reserve = indices.iter().fold(0u16, |total, index| {
            total.saturating_add(self.children[*index].trailing_layout_reserve(direction))
        });
        let fixed_space = gap.saturating_add(trailing_reserve);
        let mut main_min = fixed_space;
        let mut main_preferred = fixed_space;
        let mut main_max = Some(fixed_space);
        let mut main_stretch = 0u16;
        let mut cross_min = 0u16;
        let mut cross_preferred = 0u16;
        let mut cross_max = None;
        let mut cross_stretch = 0u16;

        for index in indices {
            let constraints = self.child_constraints(index, available);
            let (main, cross) = axes(constraints, direction);
            main_min = main_min.saturating_add(main.minimum);
            main_preferred = main_preferred.saturating_add(main.preferred);
            main_max = match (main_max, main.maximum) {
                (Some(total), Some(maximum)) => Some(total.saturating_add(maximum)),
                _ => None,
            };
            main_stretch = main_stretch.saturating_add(main.stretch);
            cross_min = cross_min.max(cross.minimum);
            cross_preferred = cross_preferred.max(cross.preferred);
            cross_max = match (cross_max, cross.maximum) {
                (None, maximum) => maximum,
                (Some(current), Some(maximum)) => Some(current.max(maximum)),
                (_, None) => None,
            };
            cross_stretch = cross_stretch.max(cross.stretch);
        }

        from_axes(
            AxisConstraints {
                minimum: main_min,
                preferred: main_preferred,
                maximum: main_max,
                stretch: main_stretch.max(1),
            }
            .normalized(),
            AxisConstraints {
                minimum: cross_min,
                preferred: cross_preferred,
                maximum: cross_max,
                stretch: cross_stretch.max(1),
            }
            .normalized(),
            direction,
        )
    }

    fn arrange_linear(&mut self, direction: LayoutDirection, content: Rect) {
        let indices = self.participating_indices();
        let available_size = content.size;
        let constraints: Vec<_> = indices
            .iter()
            .map(|index| self.child_constraints(*index, available_size))
            .collect();
        let trailing_reserves: Vec<_> = indices
            .iter()
            .map(|index| self.children[*index].trailing_layout_reserve(direction))
            .collect();
        let main_available = match direction {
            LayoutDirection::Row => content.size.width,
            LayoutDirection::Column => content.size.height,
        };
        let cross_available = match direction {
            LayoutDirection::Row => content.size.height,
            LayoutDirection::Column => content.size.width,
        };
        let total_gap = self
            .spacing
            .saturating_mul(indices.len().saturating_sub(1) as u16);
        let total_reserve = trailing_reserves
            .iter()
            .fold(0u16, |total, reserve| total.saturating_add(*reserve));
        let child_available = main_available
            .saturating_sub(total_gap)
            .saturating_sub(total_reserve);
        let mut allocations: Vec<_> = constraints
            .iter()
            .map(|constraints| {
                let (main, _) = axes(*constraints, direction);
                WeightedAllocation::new(
                    main.minimum,
                    Some(main.preferred),
                    main.preferred.saturating_sub(main.minimum),
                )
            })
            .collect();
        let minimum_total = allocations
            .iter()
            .fold(0u16, |total, item| total.saturating_add(item.size));
        let mut remaining = child_available.saturating_sub(minimum_total);
        remaining = distribute_weighted_surplus(&mut allocations, remaining);
        for (allocation, constraints) in allocations.iter_mut().zip(&constraints) {
            let (main, _) = axes(*constraints, direction);
            allocation.maximum = main.maximum;
            allocation.weight = main.stretch;
        }
        remaining = distribute_weighted_surplus(&mut allocations, remaining);

        let leading = match self.main_alignment {
            LayoutAlignment::Center => remaining / 2,
            LayoutAlignment::End => remaining,
            LayoutAlignment::Start | LayoutAlignment::Stretch => 0,
        };
        let mut cursor = match direction {
            LayoutDirection::Row => content.origin.x + i32::from(leading),
            LayoutDirection::Column => content.origin.y + i32::from(leading),
        };

        for (((index, constraints), allocation), trailing_reserve) in indices
            .into_iter()
            .zip(constraints)
            .zip(allocations)
            .zip(trailing_reserves)
        {
            let (_, cross) = axes(constraints, direction);
            let cross_size = if matches!(self.cross_alignment, LayoutAlignment::Stretch) {
                cross.clamp(cross_available)
            } else {
                cross.clamp(cross.preferred.min(cross_available))
            };
            let cross_offset = alignment_offset(
                self.cross_alignment,
                cross_available.saturating_sub(cross_size),
            );
            let bounds = match direction {
                LayoutDirection::Row => Rect::new(
                    cursor,
                    content.origin.y + i32::from(cross_offset),
                    allocation.size,
                    cross_size,
                ),
                LayoutDirection::Column => Rect::new(
                    content.origin.x + i32::from(cross_offset),
                    cursor,
                    cross_size,
                    allocation.size,
                ),
            };
            self.children[index].set_layout_bounds(bounds);
            cursor += i32::from(
                allocation
                    .size
                    .saturating_add(trailing_reserve)
                    .saturating_add(self.spacing),
            );
        }
    }

    fn measure_grid(&self, columns: u16, available: Size) -> SizeConstraints {
        let placements = self.grid_placements(columns);
        let rows = placements
            .iter()
            .map(|placement| placement.0.saturating_add(placement.2))
            .max()
            .unwrap_or(1)
            .max(1);
        let (minimum_columns, preferred_columns, minimum_rows, preferred_rows) =
            self.grid_tracks(columns, rows, available, &placements);
        let horizontal_gap = self.spacing.saturating_mul(columns.saturating_sub(1));
        let vertical_gap = self.spacing.saturating_mul(rows.saturating_sub(1));
        SizeConstraints::new(
            AxisConstraints::new(
                sum_saturating(&minimum_columns).saturating_add(horizontal_gap),
                sum_saturating(&preferred_columns).saturating_add(horizontal_gap),
                None,
            )
            .with_stretch(1),
            AxisConstraints::new(
                sum_saturating(&minimum_rows).saturating_add(vertical_gap),
                sum_saturating(&preferred_rows).saturating_add(vertical_gap),
                None,
            )
            .with_stretch(1),
        )
    }

    fn arrange_grid(&mut self, columns: u16, content: Rect) {
        let placements = self.grid_placements(columns);
        let rows = placements
            .iter()
            .map(|placement| placement.0.saturating_add(placement.2))
            .max()
            .unwrap_or(1)
            .max(1);
        let (column_min, column_pref, row_min, row_pref) =
            self.grid_tracks(columns, rows, content.size, &placements);
        let column_sizes = allocate_tracks(
            &column_min,
            &column_pref,
            content
                .size
                .width
                .saturating_sub(self.spacing.saturating_mul(columns.saturating_sub(1))),
        );
        let row_sizes = allocate_tracks(
            &row_min,
            &row_pref,
            content
                .size
                .height
                .saturating_sub(self.spacing.saturating_mul(rows.saturating_sub(1))),
        );
        let column_offsets = track_offsets(content.origin.x, &column_sizes, self.spacing);
        let row_offsets = track_offsets(content.origin.y, &row_sizes, self.spacing);

        for (index, (row, column, row_span, column_span)) in placements.into_iter().enumerate() {
            if !self
                .child_layout
                .get(index)
                .copied()
                .unwrap_or_default()
                .visibility
                .participates_in_layout()
            {
                continue;
            }
            let width = span_size(&column_sizes, column, column_span, self.spacing);
            let height = span_size(&row_sizes, row, row_span, self.spacing);
            self.children[index].set_layout_bounds(Rect::new(
                column_offsets[column as usize],
                row_offsets[row as usize],
                width,
                height,
            ));
        }
    }

    fn grid_placements(&self, columns: u16) -> Vec<(u16, u16, u16, u16)> {
        let mut automatic = 0u16;
        self.children
            .iter()
            .enumerate()
            .map(|(index, _)| {
                let options = self.child_layout.get(index).copied().unwrap_or_default();
                let (row, column) = match (options.row, options.column) {
                    (Some(row), Some(column)) => (row, column.min(columns.saturating_sub(1))),
                    (Some(row), None) => (row, 0),
                    (None, Some(column)) => {
                        (automatic / columns, column.min(columns.saturating_sub(1)))
                    }
                    (None, None) => (automatic / columns, automatic % columns),
                };
                automatic = automatic.saturating_add(1);
                (
                    row,
                    column,
                    options.row_span.max(1),
                    options
                        .column_span
                        .max(1)
                        .min(columns.saturating_sub(column)),
                )
            })
            .collect()
    }

    fn grid_tracks(
        &self,
        columns: u16,
        rows: u16,
        available: Size,
        placements: &[(u16, u16, u16, u16)],
    ) -> (Vec<u16>, Vec<u16>, Vec<u16>, Vec<u16>) {
        let mut column_min = vec![0; columns as usize];
        let mut column_pref = vec![0; columns as usize];
        let mut row_min = vec![0; rows as usize];
        let mut row_pref = vec![0; rows as usize];
        for (index, &(row, column, row_span, column_span)) in placements.iter().enumerate() {
            let options = self.child_layout.get(index).copied().unwrap_or_default();
            if !options.visibility.participates_in_layout() {
                continue;
            }
            let constraints = self.child_constraints(index, available);
            ensure_span_requirement(
                &mut column_min,
                column,
                column_span,
                constraints.width.minimum,
            );
            ensure_span_requirement(
                &mut column_pref,
                column,
                column_span,
                constraints.width.preferred,
            );
            ensure_span_requirement(&mut row_min, row, row_span, constraints.height.minimum);
            ensure_span_requirement(&mut row_pref, row, row_span, constraints.height.preferred);
        }
        (column_min, column_pref, row_min, row_pref)
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme, context: ControlThemeContext) {
        self.apply_theme_with_controls(theme, context, theme.control_themes(context));
    }

    pub(super) fn apply_theme_with_controls(
        &mut self,
        theme: &Theme,
        context: ControlThemeContext,
        controls: ControlThemeSet,
    ) {
        let frame_theme = match context {
            ControlThemeContext::Desktop => theme.window,
            ControlThemeContext::Window(family) => theme.window_frame_theme(family),
            ControlThemeContext::Dialog(family) => theme.dialog_frame_theme(family),
        };
        self.frame_style.apply_theme(frame_theme.active_frame_style);
        self.content_style.apply_theme(controls.static_text_style);
        self.single_glyphs.apply_theme(frame_theme.dragging_glyphs);
        self.double_glyphs.apply_theme(frame_theme.active_glyphs);

        for child in &mut self.children {
            child.apply_theme_with_controls(theme, context, &controls);
        }
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id || self.children.iter().any(|child| child.contains_id(id))
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        self.children
            .iter()
            .enumerate()
            .filter(|(index, _)| self.visible_child(*index))
            .find_map(|(_, child)| child.first_focusable())
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        for (index, child) in self.children.iter().enumerate() {
            if self.visible_child(index) {
                child.collect_focusable_ids(ids);
            }
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if target == self.id {
            return EventResult::ignored();
        }
        let Some(index) = child_index_containing(&self.children, target) else {
            return EventResult::ignored();
        };
        if !self.visible_child(index) {
            return EventResult::ignored();
        }
        self.children[index].route_event_to(target, event)
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        if target == self.id {
            return EventResult::ignored();
        }
        let Some(index) = child_index_containing(&self.children, target) else {
            return EventResult::ignored();
        };
        if !self.visible_child(index) {
            return EventResult::ignored();
        }
        self.children[index].route_command_to(target, command, clipboard)
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        if target == self.id {
            return None;
        }
        let index = child_index_containing(&self.children, target)?;
        if !self.visible_child(index) {
            return None;
        }
        self.children[index].command_enabled_for(target, command, clipboard_available)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if target == self.id {
            return EventResult::ignored();
        }
        let Some((client_origin, child_clip)) = self.child_origin_and_clip(parent_origin, clip)
        else {
            return EventResult::ignored();
        };
        let Some(index) = child_index_containing(&self.children, target) else {
            return EventResult::ignored();
        };
        if !self.visible_child(index) {
            return EventResult::ignored();
        }
        self.children[index].route_mouse_event_to(target, mouse, client_origin, child_clip)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        if !clipped.contains(point) {
            return None;
        }
        if let Some((client_origin, child_clip)) = self.child_origin_and_clip(parent_origin, clip) {
            for (index, child) in self.children.iter().enumerate().rev() {
                if self.visible_child(index)
                    && let Some(target) = child.hit_test(point, client_origin, child_clip)
                {
                    return Some(target);
                }
            }
        }
        Some(self.id)
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        if !clipped.contains(point) {
            return None;
        }
        let (client_origin, child_clip) = self.child_origin_and_clip(parent_origin, clip)?;
        for (index, child) in self.children.iter().enumerate().rev() {
            if self.visible_child(index)
                && let Some(target) = child.focus_target_at(point, client_origin, child_clip)
            {
                return Some(target);
            }
        }
        None
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        if let Some(glyphs) = self.glyphs() {
            let frame_style = self.frame_style.resolve();
            self.draw_border(
                surface,
                absolute_bounds,
                clipped_bounds,
                surface_origin,
                glyphs,
                frame_style,
            );
            self.draw_client(surface, absolute_bounds, clipped_bounds, surface_origin);
        }

        let Some((client_origin, child_clip)) = self.child_origin_and_clip(parent_origin, clip)
        else {
            return;
        };
        for (index, child) in self.children.iter().enumerate() {
            if self.visible_child(index) {
                child.draw(surface, client_origin, child_clip, surface_origin, focused);
            }
        }
    }

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        for child in &mut self.children {
            child.apply_focus_change(previous, current);
        }
    }

    pub(super) fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.children
            .iter()
            .find_map(|child| child.command_for(target))
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.children.iter_mut().find_map(WidgetNode::first_invalid)
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.id {
            return Some(self.help_ctx);
        }
        self.children
            .iter()
            .find_map(|child| child.help_ctx_for(target))
            .or(Some(self.help_ctx))
    }

    pub(super) fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(|child| child.label_hotkey_target(key))
    }

    pub(super) fn button_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(|child| child.button_hotkey_target(key))
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.children
            .iter()
            .find_map(|child| child.feedback_for(target))
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        let (client_origin, child_clip) = self.child_origin_and_clip(parent_origin, clip)?;
        self.children
            .iter()
            .find_map(|child| child.text_cursor_position(client_origin, child_clip, focused))
    }

    pub(super) fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(|child| child.find_button_by_role(role))
    }

    pub(super) fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.children
            .iter()
            .find_map(|child| child.role_for(target))
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.children
            .iter_mut()
            .any(|child| child.cancel_pointer_interaction(target))
    }

    pub(super) fn child_origin_and_clip(
        &self,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<(Point, Rect)> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        let inset = self.border_inset();
        let client_origin = absolute_bounds
            .origin
            .offset(i32::from(inset), i32::from(inset));
        let client_bounds = Rect::new(
            client_origin.x,
            client_origin.y,
            self.bounds
                .size
                .width
                .saturating_sub(inset.saturating_mul(2)),
            self.bounds
                .size
                .height
                .saturating_sub(inset.saturating_mul(2)),
        );
        let child_clip = client_bounds.intersect(clipped)?;
        Some((client_origin, child_clip))
    }

    fn glyphs(&self) -> Option<FrameGlyphs> {
        match self.border {
            BorderBoxBorder::None => None,
            BorderBoxBorder::SingleBorder => Some(self.single_glyphs.resolve()),
            BorderBoxBorder::DoubleBorder => Some(self.double_glyphs.resolve()),
        }
    }

    fn draw_client(&self, surface: &mut Surface, bounds: Rect, clip: Rect, surface_origin: Point) {
        if bounds.size.width < 3 || bounds.size.height < 3 {
            return;
        }
        let style = self.content_style.resolve();
        for y in bounds.top() + 1..bounds.bottom() - 1 {
            for x in bounds.left() + 1..bounds.right() - 1 {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", style),
                    surface_origin,
                    clip,
                );
            }
        }
    }

    fn draw_border(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        glyphs: FrameGlyphs,
        style: Style,
    ) {
        if bounds.size.width == 0 || bounds.size.height == 0 {
            return;
        }

        if bounds.size.height == 1 {
            for x in bounds.left()..bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, bounds.top()),
                    Cell::new(glyphs.horizontal.to_string(), style),
                    surface_origin,
                    clip,
                );
            }
            return;
        }

        if bounds.size.width == 1 {
            for y in bounds.top()..bounds.bottom() {
                let _ = surface.write_cell(
                    Point::new(bounds.left(), y),
                    Cell::new(glyphs.vertical.to_string(), style),
                    surface_origin,
                    clip,
                );
            }
            return;
        }

        let left = bounds.left();
        let right = bounds.right() - 1;
        let top = bounds.top();
        let bottom = bounds.bottom() - 1;

        let _ = surface.write_cell(
            Point::new(left, top),
            Cell::new(glyphs.top_left.to_string(), style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(right, top),
            Cell::new(glyphs.top_right.to_string(), style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(left, bottom),
            Cell::new(glyphs.bottom_left.to_string(), style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(right, bottom),
            Cell::new(glyphs.bottom_right.to_string(), style),
            surface_origin,
            clip,
        );

        for x in left + 1..right {
            let _ = surface.write_cell(
                Point::new(x, top),
                Cell::new(glyphs.horizontal.to_string(), style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(x, bottom),
                Cell::new(glyphs.horizontal.to_string(), style),
                surface_origin,
                clip,
            );
        }

        for y in top + 1..bottom {
            let _ = surface.write_cell(
                Point::new(left, y),
                Cell::new(glyphs.vertical.to_string(), style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(right, y),
                Cell::new(glyphs.vertical.to_string(), style),
                surface_origin,
                clip,
            );
        }
    }
}

fn add_axis_insets(axis: AxisConstraints, insets: u16) -> AxisConstraints {
    AxisConstraints {
        minimum: axis.minimum.saturating_add(insets),
        preferred: axis.preferred.saturating_add(insets),
        maximum: axis.maximum.map(|value| value.saturating_add(insets)),
        stretch: axis.stretch,
    }
    .normalized()
}

fn axes(
    constraints: SizeConstraints,
    direction: LayoutDirection,
) -> (AxisConstraints, AxisConstraints) {
    match direction {
        LayoutDirection::Row => (constraints.width, constraints.height),
        LayoutDirection::Column => (constraints.height, constraints.width),
    }
}

fn from_axes(
    main: AxisConstraints,
    cross: AxisConstraints,
    direction: LayoutDirection,
) -> SizeConstraints {
    match direction {
        LayoutDirection::Row => SizeConstraints::new(main, cross),
        LayoutDirection::Column => SizeConstraints::new(cross, main),
    }
}

fn alignment_offset(alignment: LayoutAlignment, surplus: u16) -> u16 {
    match alignment {
        LayoutAlignment::Start | LayoutAlignment::Stretch => 0,
        LayoutAlignment::Center => surplus / 2,
        LayoutAlignment::End => surplus,
    }
}

fn sum_saturating(values: &[u16]) -> u16 {
    values
        .iter()
        .fold(0u16, |total, value| total.saturating_add(*value))
}

fn ensure_span_requirement(tracks: &mut [u16], start: u16, span: u16, required: u16) {
    let start = usize::from(start).min(tracks.len());
    let end = start
        .saturating_add(usize::from(span.max(1)))
        .min(tracks.len());
    if start >= end {
        return;
    }
    let current = sum_saturating(&tracks[start..end]);
    let deficit = required.saturating_sub(current);
    let count = (end - start) as u16;
    let each = deficit / count;
    let mut remainder = deficit % count;
    for track in &mut tracks[start..end] {
        let extra = u16::from(remainder > 0);
        remainder = remainder.saturating_sub(extra);
        *track = track.saturating_add(each).saturating_add(extra);
    }
}

fn allocate_tracks(minimum: &[u16], preferred: &[u16], available: u16) -> Vec<u16> {
    let mut allocations: Vec<_> = minimum
        .iter()
        .zip(preferred)
        .map(|(minimum, preferred)| {
            WeightedAllocation::new(
                *minimum,
                Some(*preferred),
                preferred.saturating_sub(*minimum),
            )
        })
        .collect();
    let used = sum_saturating(minimum);
    let mut remaining = available.saturating_sub(used);
    remaining = distribute_weighted_surplus(&mut allocations, remaining);
    for item in &mut allocations {
        item.maximum = None;
        item.weight = 1;
    }
    let _ = distribute_weighted_surplus(&mut allocations, remaining);
    allocations.into_iter().map(|item| item.size).collect()
}

fn track_offsets(origin: i32, sizes: &[u16], spacing: u16) -> Vec<i32> {
    let mut cursor = origin;
    sizes
        .iter()
        .map(|size| {
            let offset = cursor;
            cursor += i32::from(size.saturating_add(spacing));
            offset
        })
        .collect()
}

fn span_size(sizes: &[u16], start: u16, span: u16, spacing: u16) -> u16 {
    let start = usize::from(start).min(sizes.len());
    let end = start
        .saturating_add(usize::from(span.max(1)))
        .min(sizes.len());
    sum_saturating(&sizes[start..end])
        .saturating_add(spacing.saturating_mul((end.saturating_sub(start + 1)) as u16))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::{InputLine, StaticText};

    fn text(id: u64, width: u16, height: u16) -> StaticText {
        StaticText::with_bounds(
            WidgetId::new(id),
            Rect::new(0, 0, width, height),
            "x".repeat(usize::from(width)),
        )
    }

    #[test]
    fn fixed_column_spacer_reserves_exact_rows() {
        let mut column = BorderBox::column(WidgetId::new(1));
        column.push_child(text(2, 4, 1));
        column.push_fixed_spacer(WidgetId::new(3), 2);
        column.push_child(text(4, 4, 1));
        column.arrange(Rect::new(0, 0, 4, 4));

        assert_eq!(column.children[0].bounds(), Rect::new(0, 0, 4, 1));
        assert_eq!(column.children[1].bounds(), Rect::new(0, 1, 4, 2));
        assert_eq!(column.children[2].bounds(), Rect::new(0, 3, 4, 1));
    }

    #[test]
    fn weighted_spacers_split_six_columns_one_to_two() {
        let mut row = BorderBox::row(WidgetId::new(10));
        row.push_child(text(11, 2, 1));
        row.push_weighted_spacer(WidgetId::new(12), 0, 1);
        row.push_weighted_spacer(WidgetId::new(13), 0, 2);
        row.arrange(Rect::new(0, 0, 8, 1));

        assert_eq!(row.children[1].bounds().size.width, 2);
        assert_eq!(row.children[2].bounds().size.width, 4);
    }

    #[test]
    fn collapsed_child_consumes_neither_size_nor_spacing() {
        let mut row = BorderBox::row(WidgetId::new(20)).with_spacing(1);
        row.push_child(text(21, 2, 1));
        row.push_layout_child(
            text(22, 5, 1),
            LayoutChildOptions::default().with_visibility(crate::core::LayoutVisibility::Collapsed),
        );
        row.push_child(text(23, 2, 1));
        row.arrange(Rect::new(0, 0, 5, 1));

        assert_eq!(row.children[0].bounds(), Rect::new(0, 0, 2, 1));
        assert_eq!(row.children[2].bounds(), Rect::new(3, 0, 2, 1));
    }

    #[test]
    fn nested_layout_is_rearranged_in_place() {
        let mut inner = BorderBox::row(WidgetId::new(31));
        inner.push_child(text(32, 2, 1));
        inner.push_weighted_spacer(WidgetId::new(33), 0, 1);

        let mut outer = BorderBox::column(WidgetId::new(30));
        outer.push_layout_child(
            inner,
            LayoutChildOptions::default().with_constraints(SizeConstraints::new(
                AxisConstraints::flexible(2, 2, 1),
                AxisConstraints::fixed(1),
            )),
        );
        outer.arrange(Rect::new(0, 0, 10, 1));

        let WidgetNode::BorderBox(inner) = &outer.children[0] else {
            panic!("nested layout");
        };
        assert_eq!(inner.bounds(), Rect::new(0, 0, 10, 1));
        assert_eq!(inner.children[0].bounds().size.width, 2);
        assert_eq!(inner.children[1].bounds().size.width, 8);
    }

    #[test]
    fn grid_span_is_recomputed_after_resize() {
        let mut grid = BorderBox::grid(WidgetId::new(40), 2).with_spacing(1);
        grid.push_layout_child(
            text(41, 4, 1),
            LayoutChildOptions::default().in_grid(0, 0).with_span(1, 2),
        );
        grid.push_layout_child(text(42, 1, 1), LayoutChildOptions::default().in_grid(1, 0));
        grid.push_layout_child(text(43, 1, 1), LayoutChildOptions::default().in_grid(1, 1));
        grid.arrange(Rect::new(0, 0, 9, 3));
        assert_eq!(grid.children[0].bounds(), Rect::new(0, 0, 9, 1));

        grid.arrange(Rect::new(0, 0, 13, 3));
        assert_eq!(grid.children[0].bounds(), Rect::new(0, 0, 13, 1));
        assert_eq!(grid.children[2].bounds().origin.x, 7);
    }

    #[test]
    fn hit_testing_uses_rearranged_geometry_after_resize() {
        let input_id = WidgetId::new(51);
        let mut row = BorderBox::row(WidgetId::new(50));
        row.push_layout_child(
            InputLine::with_bounds(input_id, Rect::default(), 40),
            LayoutChildOptions::default().with_constraints(SizeConstraints::new(
                AxisConstraints::flexible(1, 8, 1),
                AxisConstraints::fixed(1),
            )),
        );
        row.arrange(Rect::new(0, 0, 8, 1));
        let narrow = row.children[0].bounds();
        assert_eq!(
            row.hit_test(narrow.origin, Point::new(0, 0), Rect::new(0, 0, 20, 2)),
            Some(input_id)
        );

        row.arrange(Rect::new(0, 0, 16, 1));
        let wide = row.children[0].bounds();
        assert!(wide.size.width > narrow.size.width);
        assert_eq!(
            row.hit_test(
                Point::new(wide.right() - 1, wide.top()),
                Point::new(0, 0),
                Rect::new(0, 0, 20, 2),
            ),
            Some(input_id)
        );
    }
}
