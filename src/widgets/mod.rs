//! High-level widget building blocks.

use crate::core::{
    Cell, Color, CommandId, Event, KeyCode, KeyEvent, MouseButton, MouseEvent, Point, Rect, Style,
    Surface,
};

const SHADOW_OFFSET_X: i32 = 2;
const SHADOW_OFFSET_Y: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameGlyphs {
    top_left: char,
    top_right: char,
    bottom_left: char,
    bottom_right: char,
    horizontal: char,
    vertical: char,
    close: char,
    zoom: char,
    grow: char,
}

impl FrameGlyphs {
    const ACTIVE: Self = Self {
        top_left: '┌',
        top_right: '┐',
        bottom_left: '└',
        bottom_right: '┘',
        horizontal: '─',
        vertical: '│',
        close: '×',
        zoom: '□',
        grow: '◢',
    };

    const INACTIVE: Self = Self {
        top_left: '┌',
        top_right: '┐',
        bottom_left: '└',
        bottom_right: '┘',
        horizontal: '─',
        vertical: '│',
        close: '·',
        zoom: '·',
        grow: '·',
    };
}

/// A stable widget identity inside the retained tree.
///
/// Free Vision relies heavily on stable object identity. We keep that concept
/// early even though richer ownership and lookup mechanics will come later.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId(pub u64);

impl WidgetId {
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

/// A button's dialog-oriented meaning.
///
/// Free Vision dialogs distinguish between ordinary controls and buttons that
/// participate in default or cancel handling. Keeping that meaning explicit
/// lets dialogs own those semantics instead of relying on ad-hoc command IDs.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ButtonRole {
    #[default]
    Normal,
    Default,
    Cancel,
}

/// The current retained widget tree.
///
/// This starts as an enum because it keeps the first rendering path simple
/// while we are still learning what abstraction the runtime really wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetNode {
    Window(Window),
    Dialog(Dialog),
    Label(Label),
    Button(Button),
}

impl WidgetNode {
    #[must_use]
    pub const fn id(&self) -> WidgetId {
        match self {
            Self::Window(window) => window.id(),
            Self::Dialog(dialog) => dialog.id(),
            Self::Label(label) => label.id(),
            Self::Button(button) => button.id(),
        }
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        match self {
            Self::Window(window) => window.bounds(),
            Self::Dialog(dialog) => dialog.bounds(),
            Self::Label(label) => label.bounds(),
            Self::Button(button) => button.bounds(),
        }
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        match self {
            Self::Window(window) => {
                window.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Dialog(dialog) => {
                dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Label(label) => label.draw(surface, parent_origin, clip, surface_origin),
            Self::Button(button) => {
                button.draw(surface, parent_origin, clip, surface_origin, focused);
            }
        }
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        match self {
            Self::Window(window) => window.collect_focusable_ids(ids),
            Self::Dialog(dialog) => dialog.collect_focusable_ids(ids),
            Self::Label(_) => {}
            Self::Button(button) => ids.push(button.id()),
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> Option<CommandId> {
        match self {
            Self::Window(window) => window.route_event_to(target, event),
            Self::Dialog(dialog) => dialog.route_event_to(target, event),
            Self::Label(_) => None,
            Self::Button(button) => button.route_event_to(target, event),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.hit_test(point, parent_origin, clip),
            Self::Dialog(dialog) => dialog.hit_test(point, parent_origin, clip),
            Self::Label(label) => label.hit_test(point, parent_origin, clip),
            Self::Button(button) => button.hit_test(point, parent_origin, clip),
        }
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.focus_target_at(point, parent_origin, clip),
            Self::Dialog(dialog) => dialog.focus_target_at(point, parent_origin, clip),
            Self::Label(_) => None,
            Self::Button(button) => button.hit_test(point, parent_origin, clip),
        }
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        match self {
            Self::Window(window) => window.cancel_pointer_interaction(target),
            Self::Dialog(dialog) => dialog.cancel_pointer_interaction(target),
            Self::Label(_) => false,
            Self::Button(button) => button.cancel_pointer_interaction(target),
        }
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.first_focusable(),
            Self::Dialog(dialog) => dialog.first_focusable(),
            Self::Label(_) => None,
            Self::Button(button) => Some(button.id()),
        }
    }

    fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.find_button_by_role(role),
            Self::Dialog(dialog) => dialog.find_button_by_role(role),
            Self::Label(_) => None,
            Self::Button(button) => (button.role() == role).then_some(button.id()),
        }
    }

    fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        match self {
            Self::Window(window) => window.command_for(target),
            Self::Dialog(dialog) => dialog.command_for(target),
            Self::Label(_) => None,
            Self::Button(button) => (button.id() == target).then_some(button.command()),
        }
    }
}

impl From<Window> for WidgetNode {
    fn from(value: Window) -> Self {
        Self::Window(value)
    }
}

impl From<Dialog> for WidgetNode {
    fn from(value: Dialog) -> Self {
        Self::Dialog(value)
    }
}

impl From<Label> for WidgetNode {
    fn from(value: Label) -> Self {
        Self::Label(value)
    }
}

impl From<Button> for WidgetNode {
    fn from(value: Button) -> Self {
        Self::Button(value)
    }
}

/// The root of the retained tree.
///
/// The root establishes the coordinate space that a rendered surface covers and
/// owns the top-level widgets that will later correspond to desktop contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    bounds: Rect,
    children: Vec<WidgetNode>,
    background: Cell,
    focused: Option<WidgetId>,
    pointer_capture: Option<WidgetId>,
}

impl Root {
    #[must_use]
    pub fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            children: Vec::new(),
            background: Cell::default(),
            focused: None,
            pointer_capture: None,
        }
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn push_child(&mut self, child: WidgetNode) {
        self.children.push(child);
        self.ensure_focus();
    }

    #[must_use]
    pub const fn focused(&self) -> Option<WidgetId> {
        self.focused
    }

    /// Routes an event through the retained tree.
    ///
    /// Keyboard events still default to the focused widget, but pointer events
    /// now use hit-testing so the tree can evolve toward real Turbo Vision
    /// style dispatch instead of a focus-only shortcut.
    pub fn handle_event(&mut self, event: &Event) -> Option<CommandId> {
        self.ensure_focus();

        if let Event::Mouse(mouse) = event {
            return self.handle_mouse_event(*mouse);
        }

        if self.handle_focus_navigation(event) {
            return None;
        }

        let focused = self.focused?;

        for child in &mut self.children {
            if let Some(command) = child.route_event_to(focused, event) {
                return Some(command);
            }
        }

        None
    }

    #[must_use]
    pub fn render(&self) -> Surface {
        let mut surface = Surface::new(self.bounds.size);
        self.render_into(&mut surface);
        surface
    }

    pub fn render_into(&self, surface: &mut Surface) {
        surface.clear(self.background.clone());

        for child in &self.children {
            child.draw(
                surface,
                self.bounds.origin,
                self.bounds,
                self.bounds.origin,
                self.focused,
            );
        }
    }

    fn ensure_focus(&mut self) {
        let ids = self.focusable_ids();

        if ids.is_empty() {
            self.focused = None;
            return;
        }

        if self.focused.is_none_or(|focused| !ids.contains(&focused)) {
            self.focused = ids.first().copied();
        }
    }

    fn focusable_ids(&self) -> Vec<WidgetId> {
        let mut ids = Vec::new();
        for child in &self.children {
            child.collect_focusable_ids(&mut ids);
        }
        ids
    }

    fn handle_focus_navigation(&mut self, event: &Event) -> bool {
        let Event::Key(key) = event else {
            return false;
        };

        match key.code {
            KeyCode::Tab if !key.modifiers.shift => {
                self.move_focus(1);
                true
            }
            KeyCode::BackTab => {
                self.move_focus(-1);
                true
            }
            KeyCode::Tab if key.modifiers.shift => {
                self.move_focus(-1);
                true
            }
            // Global arrow focus movement is a pragmatic early approximation
            // for interactive testing. More widget-specific navigation can be
            // layered on later without discarding these decoded keys.
            KeyCode::Right | KeyCode::Down => {
                self.move_focus(1);
                true
            }
            KeyCode::Left | KeyCode::Up => {
                self.move_focus(-1);
                true
            }
            KeyCode::Home => {
                self.focus_first();
                true
            }
            KeyCode::End => {
                self.focus_last();
                true
            }
            _ => false,
        }
    }

    fn move_focus(&mut self, direction: i32) {
        let ids = self.focusable_ids();
        if ids.is_empty() {
            self.focused = None;
            return;
        }

        let current_index = self
            .focused
            .and_then(|focused| ids.iter().position(|id| *id == focused))
            .unwrap_or(0) as i32;

        let next_index = (current_index + direction).rem_euclid(ids.len() as i32) as usize;
        self.focused = Some(ids[next_index]);
    }

    fn focus_first(&mut self) {
        self.focused = self.focusable_ids().first().copied();
    }

    fn focus_last(&mut self) {
        self.focused = self.focusable_ids().last().copied();
    }

    fn handle_mouse_event(&mut self, mouse: MouseEvent) -> Option<CommandId> {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                self.cancel_pointer_interaction();

                if let Some(focus_target) = self.resolve_focus_target(position) {
                    self.focused = Some(focus_target);
                }

                let target = self.hit_test(position)?;
                self.pointer_capture = Some(target);
                self.route_event_to(target, &Event::Mouse(mouse))
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let captured = self.pointer_capture.take()?;
                let release_target = self.hit_test(position);

                if release_target == Some(captured) {
                    return self.route_event_to(captured, &Event::Mouse(mouse));
                }

                self.cancel_pointer_interaction_for(captured);
                None
            }
            MouseEvent::Move { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => None,
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> Option<CommandId> {
        for child in &mut self.children {
            if let Some(command) = child.route_event_to(target, event) {
                return Some(command);
            }
        }

        None
    }

    fn hit_test(&self, point: Point) -> Option<WidgetId> {
        self.children
            .iter()
            .rev()
            .find_map(|child| child.hit_test(point, self.bounds.origin, self.bounds))
    }

    fn resolve_focus_target(&self, point: Point) -> Option<WidgetId> {
        self.children
            .iter()
            .rev()
            .find_map(|child| child.focus_target_at(point, self.bounds.origin, self.bounds))
    }

    fn cancel_pointer_interaction(&mut self) {
        if let Some(target) = self.pointer_capture.take() {
            self.cancel_pointer_interaction_for(target);
        }
    }

    fn cancel_pointer_interaction_for(&mut self, target: WidgetId) {
        for child in &mut self.children {
            if child.cancel_pointer_interaction(target) {
                return;
            }
        }
    }
}

/// A simple static text widget.
///
/// Labels use bounds relative to their parent content area, not the global
/// screen. That keeps coordinate translation local to the retained tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    id: WidgetId,
    bounds: Rect,
    text: String,
    style: Style,
}

impl Label {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        Self {
            id,
            bounds,
            text: text.into(),
            style: Style::new(Color::Default, Color::Default),
        }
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
    pub const fn with_style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        surface.write_text(
            absolute_bounds.origin,
            &self.text,
            self.style,
            surface_origin,
            clipped_bounds,
        );
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id)
    }
}

/// A command-emitting button widget.
///
/// Buttons are modeled in terms of commands because that mirrors Free Vision's
/// architecture and keeps widgets decoupled from application-specific logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    id: WidgetId,
    bounds: Rect,
    label: String,
    command: CommandId,
    role: ButtonRole,
    style: Style,
    focused_style: Style,
    pressed_style: Style,
    pressed: bool,
}

impl Button {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, label: impl Into<String>, command: CommandId) -> Self {
        Self {
            id,
            bounds,
            label: label.into(),
            command,
            role: ButtonRole::Normal,
            style: Style::new(Color::Default, Color::Default),
            focused_style: Style::new(Color::Default, Color::Default).with_reverse(true),
            pressed_style: Style::new(Color::Default, Color::Default)
                .with_reverse(true)
                .with_bold(true),
            pressed: false,
        }
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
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
    pub const fn command(&self) -> CommandId {
        self.command
    }

    #[must_use]
    pub const fn role(&self) -> ButtonRole {
        self.role
    }

    #[must_use]
    pub const fn with_style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    #[must_use]
    pub const fn with_focused_style(mut self, style: Style) -> Self {
        self.focused_style = style;
        self
    }

    #[must_use]
    pub const fn with_pressed_style(mut self, style: Style) -> Self {
        self.pressed_style = style;
        self
    }

    #[must_use]
    pub const fn with_role(mut self, role: ButtonRole) -> Self {
        self.role = role;
        self
    }

    #[must_use]
    pub const fn default(mut self) -> Self {
        self.role = ButtonRole::Default;
        self
    }

    #[must_use]
    pub const fn cancel(mut self) -> Self {
        self.role = ButtonRole::Cancel;
        self
    }

    fn draw(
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

        let style = if self.pressed {
            self.pressed_style
        } else if focused == Some(self.id) {
            self.focused_style
        } else if self.role == ButtonRole::Default {
            self.style.with_bold(true)
        } else {
            self.style
        };

        let content = format!("[{}]", self.label);
        surface.write_text(
            absolute_bounds.origin,
            &content,
            style,
            surface_origin,
            clipped_bounds,
        );
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> Option<CommandId> {
        if self.id != target {
            return None;
        }

        match event {
            Event::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                ..
            }) => {
                self.pressed = true;
                None
            }
            Event::Mouse(MouseEvent::Up {
                button: MouseButton::Left,
                ..
            }) => {
                let was_pressed = self.pressed;
                self.pressed = false;
                was_pressed.then_some(self.command)
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter | KeyCode::Char(' '),
                ..
            }) => Some(self.command),
            _ => None,
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id)
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id != target {
            return false;
        }

        self.pressed = false;
        true
    }
}

/// A top-level framed region that can host other widgets.
///
/// This is the Rust starting point for the `TWindow` family in Free Vision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    id: WidgetId,
    title: String,
    bounds: Rect,
    active_frame_style: Style,
    inactive_frame_style: Style,
    active_title_style: Style,
    inactive_title_style: Style,
    active_content_style: Style,
    inactive_content_style: Style,
    shadow_style: Style,
    has_shadow: bool,
    show_close: bool,
    show_zoom: bool,
    show_grow: bool,
    children: Vec<WidgetNode>,
}

impl Window {
    #[must_use]
    pub fn new(id: WidgetId, title: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id,
            title: title.into(),
            bounds,
            active_frame_style: Style::new(Color::Indexed(15), Color::Indexed(4)),
            inactive_frame_style: Style::new(Color::Indexed(7), Color::Indexed(0)),
            active_title_style: Style::new(Color::Indexed(15), Color::Indexed(4)).with_bold(true),
            inactive_title_style: Style::new(Color::Indexed(7), Color::Indexed(0)),
            active_content_style: Style::new(Color::Indexed(15), Color::Indexed(1)),
            inactive_content_style: Style::new(Color::Indexed(7), Color::Indexed(0)),
            shadow_style: Style::new(Color::Default, Color::Indexed(8)),
            has_shadow: true,
            show_close: true,
            show_zoom: true,
            show_grow: true,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn push_child(&mut self, child: WidgetNode) {
        self.children.push(child);
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
        self.push_child(child);
        self
    }

    #[must_use]
    pub const fn with_shadow(mut self, has_shadow: bool) -> Self {
        self.has_shadow = has_shadow;
        self
    }

    #[must_use]
    pub const fn with_active_frame_style(mut self, style: Style) -> Self {
        self.active_frame_style = style;
        self
    }

    #[must_use]
    pub const fn with_inactive_frame_style(mut self, style: Style) -> Self {
        self.inactive_frame_style = style;
        self
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        for child in &self.children {
            child.collect_focusable_ids(ids);
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> Option<CommandId> {
        for child in &mut self.children {
            if let Some(command) = child.route_event_to(target, event) {
                return Some(command);
            }
        }

        None
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        if !window_clip.contains(point) {
            return None;
        }

        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip);

        if let Some(content_clip) = content_clip {
            for child in self.children.iter().rev() {
                if let Some(target) = child.hit_test(point, content_origin, content_clip) {
                    return Some(target);
                }
            }
        }

        Some(self.id)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        if !window_clip.contains(point) {
            return None;
        }

        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip);

        if let Some(content_clip) = content_clip {
            for child in self.children.iter().rev() {
                if let Some(target) = child.focus_target_at(point, content_origin, content_clip) {
                    return Some(target);
                }
            }
        }

        self.first_focusable()
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        self.children.iter().find_map(WidgetNode::first_focusable)
    }

    fn contains_id(&self, id: WidgetId) -> bool {
        self.children.iter().any(|child| child.contains_id(id))
    }

    fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(|child| child.find_button_by_role(role))
    }

    fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.children
            .iter()
            .find_map(|child| child.command_for(target))
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        for child in &mut self.children {
            if child.cancel_pointer_interaction(target) {
                return true;
            }
        }

        false
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return;
        };

        let is_active = self.contains_focus(focused);
        let frame_style = if is_active {
            self.active_frame_style
        } else {
            self.inactive_frame_style
        };
        let title_style = if is_active {
            self.active_title_style
        } else {
            self.inactive_title_style
        };
        let content_style = if is_active {
            self.active_content_style
        } else {
            self.inactive_content_style
        };
        let glyphs = if is_active {
            FrameGlyphs::ACTIVE
        } else {
            FrameGlyphs::INACTIVE
        };

        if self.has_shadow {
            self.draw_shadow(surface, absolute_bounds, clip, surface_origin);
        }
        self.draw_frame(
            surface,
            absolute_bounds,
            window_clip,
            surface_origin,
            frame_style,
            title_style,
            glyphs,
        );

        // Child coordinates are relative to the inner content area, not the
        // outer frame, so widgets do not need to care about border thickness.
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return;
        };

        self.draw_content_background(
            surface,
            content_bounds,
            content_clip,
            surface_origin,
            content_style,
        );

        for child in &self.children {
            child.draw(
                surface,
                content_origin,
                content_clip,
                surface_origin,
                focused,
            );
        }
    }

    fn contains_focus(&self, focused: Option<WidgetId>) -> bool {
        let Some(focused) = focused else {
            return false;
        };

        self.children.iter().any(|child| child.contains_id(focused))
    }

    fn draw_shadow(&self, surface: &mut Surface, bounds: Rect, clip: Rect, surface_origin: Point) {
        // Turbo Vision shadows affect cells outside the window proper. We keep
        // that idea here so later shadow refinement can stay compatible with
        // the Pascal rendering model instead of being bolted on afterwards.
        let vertical_shadow_x = bounds.right();
        let vertical_shadow_top = bounds.top() + SHADOW_OFFSET_Y;
        let vertical_shadow_bottom = bounds.bottom() + SHADOW_OFFSET_Y;

        for y in vertical_shadow_top..vertical_shadow_bottom {
            for x in vertical_shadow_x..(vertical_shadow_x + SHADOW_OFFSET_X) {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", self.shadow_style),
                    surface_origin,
                    clip,
                );
            }
        }

        let horizontal_shadow_y = bounds.bottom();
        for y in horizontal_shadow_y..(horizontal_shadow_y + SHADOW_OFFSET_Y) {
            for x in (bounds.left() + SHADOW_OFFSET_X)..(bounds.right() + SHADOW_OFFSET_X) {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", self.shadow_style),
                    surface_origin,
                    clip,
                );
            }
        }
    }

    fn draw_content_background(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
    ) {
        // The client area is a real painted surface in Free Vision, not just
        // “whatever cells happen to remain after drawing the frame”.
        for y in bounds.top()..bounds.bottom() {
            for x in bounds.left()..bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", style),
                    surface_origin,
                    clip,
                );
            }
        }
    }

    fn draw_frame(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        frame_style: Style,
        title_style: Style,
        glyphs: FrameGlyphs,
    ) {
        if bounds.size.width < 2 || bounds.size.height < 2 {
            return;
        }

        let left = bounds.left();
        let right = bounds.right() - 1;
        let top = bounds.top();
        let bottom = bounds.bottom() - 1;

        let _ = surface.write_cell(
            Point::new(left, top),
            Cell::new(glyphs.top_left.to_string(), frame_style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(right, top),
            Cell::new(glyphs.top_right.to_string(), frame_style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(left, bottom),
            Cell::new(glyphs.bottom_left.to_string(), frame_style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(right, bottom),
            Cell::new(glyphs.bottom_right.to_string(), frame_style),
            surface_origin,
            clip,
        );

        for x in (left + 1)..right {
            let _ = surface.write_cell(
                Point::new(x, top),
                Cell::new(glyphs.horizontal.to_string(), frame_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(x, bottom),
                Cell::new(glyphs.horizontal.to_string(), frame_style),
                surface_origin,
                clip,
            );
        }

        for y in (top + 1)..bottom {
            let _ = surface.write_cell(
                Point::new(left, y),
                Cell::new(glyphs.vertical.to_string(), frame_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(right, y),
                Cell::new(glyphs.vertical.to_string(), frame_style),
                surface_origin,
                clip,
            );
        }

        self.draw_border_controls(surface, bounds, clip, surface_origin, frame_style, glyphs);
        self.draw_title(surface, bounds, clip, surface_origin, title_style);

        if self.show_grow {
            // Keep a visual grow marker in the bottom-right corner. Turbo
            // Vision exposes resize affordances inside the frame itself rather
            // than as a separate widget.
            let _ = surface.write_cell(
                Point::new(right - 1, bottom),
                Cell::new(glyphs.grow.to_string(), frame_style),
                surface_origin,
                clip,
            );
        }
    }

    fn draw_border_controls(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
        glyphs: FrameGlyphs,
    ) {
        if self.show_close {
            let close = format!("[{}]", glyphs.close);
            surface.write_text(
                Point::new(bounds.left() + 2, bounds.top()),
                &close,
                style,
                surface_origin,
                clip,
            );
        }

        if self.show_zoom {
            let zoom = format!("[{}]", glyphs.zoom);
            let zoom_x = bounds.right() - 5;
            surface.write_text(
                Point::new(zoom_x, bounds.top()),
                &zoom,
                style,
                surface_origin,
                clip,
            );
        }
    }

    fn draw_title(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
    ) {
        let reserved = 10;
        let available = bounds.size.width.saturating_sub(reserved) as usize;
        if available == 0 || self.title.is_empty() {
            return;
        }

        let title: String = self.title.chars().take(available).collect();
        let title_width = title.chars().count() as i32;
        let title_x = bounds.left() + ((bounds.size.width as i32 - title_width) / 2);

        let left_pad = Point::new(title_x - 1, bounds.top());
        let right_pad = Point::new(title_x + title_width, bounds.top());

        let _ = surface.write_cell(left_pad, Cell::new(" ", style), surface_origin, clip);
        surface.write_text(
            Point::new(title_x, bounds.top()),
            &title,
            style,
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(right_pad, Cell::new(" ", style), surface_origin, clip);
    }
}

/// A modal-oriented framed container with dialog semantics.
///
/// Free Vision dialogs inherit a lot of rendering machinery from windows, but
/// they change the meaning of `Enter`, `Esc`, and the available frame
/// controls. Keeping `Dialog` distinct in Rust preserves that behavioral seam
/// instead of burying it inside a generic window type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialog {
    window: Window,
}

impl Dialog {
    #[must_use]
    pub fn new(id: WidgetId, title: impl Into<String>, bounds: Rect) -> Self {
        let mut window = Window::new(id, title, bounds);
        window.active_frame_style = Style::new(Color::Indexed(0), Color::Indexed(7));
        window.inactive_frame_style = Style::new(Color::Indexed(8), Color::Indexed(7));
        window.active_title_style =
            Style::new(Color::Indexed(0), Color::Indexed(7)).with_bold(true);
        window.inactive_title_style = Style::new(Color::Indexed(8), Color::Indexed(7));
        window.active_content_style = Style::new(Color::Indexed(0), Color::Indexed(7));
        window.inactive_content_style = Style::new(Color::Indexed(8), Color::Indexed(7));
        window.shadow_style = Style::new(Color::Default, Color::Indexed(8));
        window.show_zoom = false;
        window.show_grow = false;

        Self { window }
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.window.title()
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.window.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.window.bounds()
    }

    pub fn push_child(&mut self, child: WidgetNode) {
        self.window.push_child(child);
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
        self.push_child(child);
        self
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        self.window.collect_focusable_ids(ids);
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> Option<CommandId> {
        if !self.window.contains_id(target) && self.id() != target {
            return None;
        }

        match event {
            // In Free Vision, Enter in a dialog activates the dialog's
            // default action only when focus is not already on a button.
            // Focused buttons still own Enter themselves.
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => {
                if self.command_for(target).is_some() {
                    return self.window.route_event_to(target, event);
                }

                if let Some(default_button) = self.find_button_by_role(ButtonRole::Default) {
                    return self.window.route_event_to(default_button, event);
                }
            }
            // Escape is dialog cancellation. Returning the cancel command lets
            // the application loop stop modally without hard-wiring the dialog
            // into the runner.
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            }) => {
                if let Some(cancel_button) = self.find_button_by_role(ButtonRole::Cancel) {
                    return self.command_for(cancel_button);
                }
            }
            _ => {}
        }

        self.window.route_event_to(target, event)
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.window.hit_test(point, parent_origin, clip)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.window.focus_target_at(point, parent_origin, clip)
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        self.window.first_focusable()
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.window.cancel_pointer_interaction(target)
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.window
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.window.find_button_by_role(role)
    }

    fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.window.command_for(target)
    }
}

impl WidgetNode {
    fn contains_id(&self, id: WidgetId) -> bool {
        if self.id() == id {
            return true;
        }

        match self {
            Self::Window(window) => window.children.iter().any(|child| child.contains_id(id)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .any(|child| child.contains_id(id)),
            Self::Label(_) | Self::Button(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Modifiers;

    #[test]
    fn renders_window_frame_and_child_label() {
        let mut root = Root::new(Rect::new(0, 0, 20, 8));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 12, 5))
            .with_child(Label::new(WidgetId::new(2), Rect::new(1, 1, 5, 1), "Hello").into());

        root.push_child(window.into());
        let surface = root.render();

        assert_eq!(surface.get(1, 1).unwrap().symbol, "┌");
        assert_eq!(surface.get(12, 1).unwrap().symbol, "┐");
        assert_eq!(surface.get(3, 1).unwrap().symbol, "[");
        assert_eq!(surface.get(4, 1).unwrap().symbol, "·");
        assert_eq!(surface.get(3, 3).unwrap().symbol, "H");
        assert_eq!(surface.get(7, 3).unwrap().symbol, "o");
    }

    #[test]
    fn clips_child_text_to_window_and_root_bounds() {
        let mut root = Root::new(Rect::new(0, 0, 8, 4));
        let window = Window::new(WidgetId::new(1), "T", Rect::new(0, 0, 8, 4))
            .with_child(Label::new(WidgetId::new(2), Rect::new(4, 1, 6, 1), "abcdef").into());

        root.push_child(window.into());
        let surface = root.render();

        assert_eq!(surface.get(5, 2).unwrap().symbol, "a");
        assert_eq!(surface.get(6, 2).unwrap().symbol, "b");
        assert_eq!(surface.get(7, 2).unwrap().symbol, "│");
    }

    #[test]
    fn window_fills_client_area_before_drawing_children() {
        let mut root = Root::new(Rect::new(0, 0, 20, 8));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 12, 5));

        root.push_child(window.into());
        let surface = root.render();

        assert_eq!(surface.get(2, 2).unwrap().symbol, " ");
        assert_eq!(
            surface.get(2, 2).unwrap().style.background,
            Color::Indexed(0)
        );
    }

    #[test]
    fn tabs_focus_between_buttons_in_tree_order() {
        let mut root = Root::new(Rect::new(0, 0, 30, 10));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6))
            .with_child(
                Button::new(
                    WidgetId::new(2),
                    Rect::new(1, 1, 6, 1),
                    "One",
                    CommandId::new(10),
                )
                .into(),
            )
            .with_child(
                Button::new(
                    WidgetId::new(3),
                    Rect::new(1, 2, 6, 1),
                    "Two",
                    CommandId::new(20),
                )
                .into(),
            );

        root.push_child(window.into());
        assert_eq!(root.focused(), Some(WidgetId::new(2)));

        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(3)));

        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::BackTab,
            modifiers: Modifiers::default(),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(2)));
    }

    #[test]
    fn focused_button_emits_command_on_enter() {
        let mut root = Root::new(Rect::new(0, 0, 20, 8));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(
            Button::new(
                WidgetId::new(2),
                Rect::new(1, 1, 5, 1),
                "Run",
                CommandId::new(42),
            )
            .into(),
        );

        root.push_child(window.into());
        let command = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }));

        assert_eq!(command, Some(CommandId::new(42)));
    }

    #[test]
    fn focused_button_uses_focused_style_when_rendered() {
        let mut root = Root::new(Rect::new(0, 0, 20, 8));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(
            Button::new(
                WidgetId::new(2),
                Rect::new(1, 1, 5, 1),
                "Run",
                CommandId::new(42),
            )
            .into(),
        );

        root.push_child(window.into());
        let surface = root.render();

        assert_eq!(surface.get(3, 3).unwrap().symbol, "[");
        assert!(surface.get(3, 3).unwrap().style.reverse);
    }

    #[test]
    fn window_shadow_affects_cells_outside_window_bounds() {
        let mut root = Root::new(Rect::new(0, 0, 20, 8));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 10, 4));

        root.push_child(window.into());
        let surface = root.render();

        assert_eq!(surface.get(11, 2).unwrap().symbol, " ");
        assert_eq!(
            surface.get(11, 2).unwrap().style.background,
            Color::Indexed(8)
        );
        assert_eq!(surface.get(3, 5).unwrap().symbol, " ");
        assert_eq!(
            surface.get(3, 5).unwrap().style.background,
            Color::Indexed(8)
        );
    }

    #[test]
    fn arrow_keys_and_home_end_move_focus() {
        let mut root = Root::new(Rect::new(0, 0, 30, 10));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6))
            .with_child(
                Button::new(
                    WidgetId::new(2),
                    Rect::new(1, 1, 6, 1),
                    "One",
                    CommandId::new(10),
                )
                .into(),
            )
            .with_child(
                Button::new(
                    WidgetId::new(3),
                    Rect::new(1, 2, 6, 1),
                    "Two",
                    CommandId::new(20),
                )
                .into(),
            );

        root.push_child(window.into());

        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Right,
            modifiers: Default::default(),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(3)));

        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Home,
            modifiers: Default::default(),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(2)));

        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::End,
            modifiers: Default::default(),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(3)));
    }

    #[test]
    fn mouse_click_focuses_and_activates_button() {
        let mut root = Root::new(Rect::new(0, 0, 30, 10));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6))
            .with_child(
                Button::new(
                    WidgetId::new(2),
                    Rect::new(1, 1, 6, 1),
                    "One",
                    CommandId::new(10),
                )
                .into(),
            )
            .with_child(
                Button::new(
                    WidgetId::new(3),
                    Rect::new(1, 2, 6, 1),
                    "Two",
                    CommandId::new(20),
                )
                .into(),
            );

        root.push_child(window.into());
        assert_eq!(root.focused(), Some(WidgetId::new(2)));

        let press = Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(3, 4),
        });
        assert_eq!(root.handle_event(&press), None);
        assert_eq!(root.focused(), Some(WidgetId::new(3)));

        let release = Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(3, 4),
        });
        assert_eq!(root.handle_event(&release), Some(CommandId::new(20)));
    }

    #[test]
    fn mouse_release_outside_button_cancels_press() {
        let mut root = Root::new(Rect::new(0, 0, 30, 10));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6)).with_child(
            Button::new(
                WidgetId::new(2),
                Rect::new(1, 1, 6, 1),
                "Run",
                CommandId::new(42),
            )
            .into(),
        );

        root.push_child(window.into());
        let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(3, 3),
        }));

        assert_eq!(
            root.handle_event(&Event::Mouse(MouseEvent::Up {
                button: MouseButton::Left,
                position: Point::new(15, 7),
            })),
            None
        );

        let surface = root.render();
        assert!(!surface.get(3, 3).unwrap().style.bold);
    }

    #[test]
    fn clicking_window_frame_focuses_first_control_in_window() {
        let mut root = Root::new(Rect::new(0, 0, 30, 10));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6))
            .with_child(
                Button::new(
                    WidgetId::new(2),
                    Rect::new(1, 1, 6, 1),
                    "One",
                    CommandId::new(10),
                )
                .into(),
            )
            .with_child(
                Button::new(
                    WidgetId::new(3),
                    Rect::new(1, 2, 6, 1),
                    "Two",
                    CommandId::new(20),
                )
                .into(),
            );

        root.push_child(window.into());
        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::End,
            modifiers: Default::default(),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(3)));

        let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(2, 1),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(2)));
    }

    #[test]
    fn dialog_enter_activates_focused_button_before_default_button() {
        let mut root = Root::new(Rect::new(0, 0, 30, 10));
        let dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
            .with_child(
                Button::new(
                    WidgetId::new(2),
                    Rect::new(1, 1, 6, 1),
                    "OK",
                    CommandId::new(10),
                )
                .default()
                .into(),
            )
            .with_child(
                Button::new(
                    WidgetId::new(3),
                    Rect::new(10, 1, 10, 1),
                    "Cancel",
                    CommandId::new(20),
                )
                .cancel()
                .into(),
            );

        root.push_child(dialog.into());
        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(3)));

        let command = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }));
        assert_eq!(command, Some(CommandId::new(20)));
    }

    #[test]
    fn dialog_enter_falls_back_to_default_button_for_non_button_target() {
        let mut dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
            .with_child(Label::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), "Prompt").into())
            .with_child(
                Button::new(
                    WidgetId::new(3),
                    Rect::new(1, 3, 6, 1),
                    "OK",
                    CommandId::new(10),
                )
                .default()
                .into(),
            )
            .with_child(
                Button::new(
                    WidgetId::new(4),
                    Rect::new(10, 3, 10, 1),
                    "Cancel",
                    CommandId::new(20),
                )
                .cancel()
                .into(),
            );

        let command = dialog.route_event_to(
            WidgetId::new(2),
            &Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
        );

        assert_eq!(command, Some(CommandId::new(10)));
    }

    #[test]
    fn dialog_escape_returns_cancel_command() {
        let mut root = Root::new(Rect::new(0, 0, 30, 10));
        let dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
            .with_child(
                Button::new(
                    WidgetId::new(2),
                    Rect::new(1, 1, 6, 1),
                    "OK",
                    CommandId::new(10),
                )
                .default()
                .into(),
            )
            .with_child(
                Button::new(
                    WidgetId::new(3),
                    Rect::new(10, 1, 10, 1),
                    "Cancel",
                    CommandId::new(20),
                )
                .cancel()
                .into(),
            );

        root.push_child(dialog.into());
        let command = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        }));

        assert_eq!(command, Some(CommandId::new(20)));
    }

    #[test]
    fn dialog_frame_omits_zoom_and_grow_controls() {
        let mut root = Root::new(Rect::new(0, 0, 24, 10));
        let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
            Button::new(
                WidgetId::new(2),
                Rect::new(1, 1, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        );

        root.push_child(dialog.into());
        let surface = root.render();

        assert_eq!(surface.get(3, 1).unwrap().symbol, "[");
        assert_eq!(surface.get(4, 1).unwrap().symbol, "×");
        assert_ne!(surface.get(12, 1).unwrap().symbol, "□");
        assert_ne!(surface.get(15, 5).unwrap().symbol, "◢");
    }

    #[test]
    fn dialog_uses_dialog_style_for_client_area() {
        let mut root = Root::new(Rect::new(0, 0, 24, 10));
        let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5));

        root.push_child(dialog.into());
        let surface = root.render();

        assert_eq!(surface.get(2, 2).unwrap().symbol, " ");
        assert_eq!(
            surface.get(2, 2).unwrap().style.background,
            Color::Indexed(7)
        );
    }
}
