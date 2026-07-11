use crate::core::{
    CommandId, ControlThemeSet, Event, MouseButton, MouseEvent, Point, Rect, Surface,
};

use super::{CheckBoxes, EventResult, HelpContext, RadioButtons, StaticText, WidgetId};

/// FV-style radio-button cluster that emits a command when its value changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRadioButtons {
    pub(super) radio_buttons: RadioButtons,
    commands: Vec<CommandId>,
    mouse_selection_before_press: Option<Option<usize>>,
}

impl CommandRadioButtons {
    #[must_use]
    pub(crate) fn with_bounds<I, S>(id: WidgetId, bounds: Rect, items: I) -> Self
    where
        I: IntoIterator<Item = (S, CommandId)>,
        S: Into<String>,
    {
        let mut labels = Vec::new();
        let mut commands = Vec::new();
        for (label, command) in items {
            labels.push(label.into());
            commands.push(command);
        }
        Self {
            radio_buttons: RadioButtons::with_bounds(id, bounds, labels),
            commands,
            mouse_selection_before_press: None,
        }
    }
    #[must_use]
    pub fn new<I, S>(id: WidgetId, items: I) -> Self
    where
        I: IntoIterator<Item = (S, CommandId)>,
        S: Into<String>,
    {
        Self::with_bounds(id, Rect::default(), items)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.radio_buttons.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.radio_buttons.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.radio_buttons.help_ctx()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.radio_buttons.selected()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.radio_buttons = self.radio_buttons.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.radio_buttons = self.radio_buttons.with_selected(selected);
        self
    }

    #[must_use]
    pub fn with_disabled_item(mut self, index: usize) -> Self {
        self.radio_buttons = self.radio_buttons.with_disabled_item(index);
        self
    }

    pub(super) fn is_focusable(&self) -> bool {
        self.radio_buttons.is_focusable()
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.radio_buttons.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.radio_buttons
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        let previous = self.selected();
        let result = self.radio_buttons.route_event_to(target, event);
        self.result_for_selection_change(previous, result)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                ..
            } => {
                self.mouse_selection_before_press = Some(self.selected());
                self.radio_buttons
                    .route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                ..
            } => {
                let previous = self
                    .mouse_selection_before_press
                    .take()
                    .unwrap_or(self.selected());
                let result =
                    self.radio_buttons
                        .route_mouse_event_to(target, mouse, parent_origin, clip);
                self.result_for_selection_change(previous, result)
            }
            _ => self
                .radio_buttons
                .route_mouse_event_to(target, mouse, parent_origin, clip),
        }
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.radio_buttons.hit_test(point, parent_origin, clip)
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.radio_buttons.hit_test(point, parent_origin, clip)
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.mouse_selection_before_press = None;
        self.radio_buttons.cancel_pointer_interaction(target)
    }

    fn result_for_selection_change(
        &self,
        previous: Option<usize>,
        result: EventResult,
    ) -> EventResult {
        let Some(selected) = self.selected() else {
            return result;
        };
        if previous == Some(selected) {
            return result;
        }
        let Some(command) = self.commands.get(selected).copied() else {
            return result;
        };
        if result.is_handled() {
            EventResult::command(command).with_focus(self.id())
        } else {
            result
        }
    }
}

/// FV-style checkbox cluster that emits a command when an item's value changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandCheckBoxes {
    pub(super) check_boxes: CheckBoxes,
    commands: Vec<CommandId>,
    mouse_mask_before_press: Option<u32>,
}

impl CommandCheckBoxes {
    #[must_use]
    pub(crate) fn with_bounds<I, S>(id: WidgetId, bounds: Rect, items: I) -> Self
    where
        I: IntoIterator<Item = (S, CommandId)>,
        S: Into<String>,
    {
        let mut labels = Vec::new();
        let mut commands = Vec::new();
        for (label, command) in items {
            labels.push(label.into());
            commands.push(command);
        }
        Self {
            check_boxes: CheckBoxes::with_bounds(id, bounds, labels),
            commands,
            mouse_mask_before_press: None,
        }
    }
    #[must_use]
    pub fn new<I, S>(id: WidgetId, items: I) -> Self
    where
        I: IntoIterator<Item = (S, CommandId)>,
        S: Into<String>,
    {
        Self::with_bounds(id, Rect::default(), items)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.check_boxes.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.check_boxes.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.check_boxes.help_ctx()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.check_boxes.selected()
    }

    #[must_use]
    pub const fn checked_mask(&self) -> u32 {
        self.check_boxes.checked_mask()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.check_boxes = self.check_boxes.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.check_boxes = self.check_boxes.with_selected(selected);
        self
    }

    #[must_use]
    pub fn with_disabled_item(mut self, index: usize) -> Self {
        self.check_boxes = self.check_boxes.with_disabled_item(index);
        self
    }

    #[must_use]
    pub fn with_checked_item(mut self, index: usize) -> Self {
        self.check_boxes = self.check_boxes.with_checked_item(index);
        self
    }

    #[must_use]
    pub fn with_checked_mask(mut self, value: u32) -> Self {
        self.check_boxes = self.check_boxes.with_checked_mask(value);
        self
    }

    pub(super) fn is_focusable(&self) -> bool {
        self.check_boxes.is_focusable()
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.check_boxes.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.check_boxes
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        let previous_mask = self.checked_mask();
        let result = self.check_boxes.route_event_to(target, event);
        self.result_for_mask_change(previous_mask, result)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                ..
            } => {
                self.mouse_mask_before_press = Some(self.checked_mask());
                self.check_boxes
                    .route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                ..
            } => {
                let previous_mask = self
                    .mouse_mask_before_press
                    .take()
                    .unwrap_or(self.checked_mask());
                let result =
                    self.check_boxes
                        .route_mouse_event_to(target, mouse, parent_origin, clip);
                self.result_for_mask_change(previous_mask, result)
            }
            _ => self
                .check_boxes
                .route_mouse_event_to(target, mouse, parent_origin, clip),
        }
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.check_boxes.hit_test(point, parent_origin, clip)
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.check_boxes.hit_test(point, parent_origin, clip)
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.mouse_mask_before_press = None;
        self.check_boxes.cancel_pointer_interaction(target)
    }

    fn result_for_mask_change(&self, previous_mask: u32, result: EventResult) -> EventResult {
        if self.checked_mask() == previous_mask {
            return result;
        }
        let Some(selected) = self.selected() else {
            return result;
        };
        let Some(command) = self.commands.get(selected).copied() else {
            return result;
        };
        if result.is_handled() {
            EventResult::command(command).with_focus(self.id())
        } else {
            result
        }
    }
}

/// FV-style static text that emits a command when clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandIcon {
    pub(super) text: StaticText,
    command: CommandId,
}

impl CommandIcon {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        text: impl Into<String>,
        command: CommandId,
    ) -> Self {
        Self {
            text: StaticText::with_bounds(id, bounds, text),
            command,
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, text: impl Into<String>, command: CommandId) -> Self {
        Self::with_bounds(id, Rect::default(), text, command)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.text.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.text.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.text.help_ctx()
    }

    #[must_use]
    pub const fn command(&self) -> CommandId {
        self.command
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.text = self.text.with_help_ctx(help_ctx);
        self
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.text.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        self.text.draw(surface, parent_origin, clip, surface_origin);
    }

    pub(super) fn route_event_to(&mut self, _target: WidgetId, _event: &Event) -> EventResult {
        EventResult::ignored()
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if self.hit_test(position, parent_origin, clip).is_some() => {
                EventResult::command(self.command)
            }
            _ => EventResult::ignored(),
        }
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;
        hit_bounds.contains(point).then_some(self.id())
    }

    pub(super) fn focus_target_at(
        &self,
        _point: Point,
        _parent_origin: Point,
        _clip: Rect,
    ) -> Option<WidgetId> {
        None
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.id() == target
    }
}
