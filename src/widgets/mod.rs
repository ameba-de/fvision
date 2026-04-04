//! High-level widget building blocks.

use crate::core::{
    Cell, Color, CommandId, Event, KeyCode, KeyEvent, Point, Rect, Style, Surface,
};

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

/// The current retained widget tree.
///
/// This starts as an enum because it keeps the first rendering path simple
/// while we are still learning what abstraction the runtime really wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetNode {
    Window(Window),
    Label(Label),
    Button(Button),
}

impl WidgetNode {
    #[must_use]
    pub const fn id(&self) -> WidgetId {
        match self {
            Self::Window(window) => window.id(),
            Self::Label(label) => label.id(),
            Self::Button(button) => button.id(),
        }
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        match self {
            Self::Window(window) => window.bounds(),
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
            Self::Label(label) => label.draw(surface, parent_origin, clip, surface_origin),
            Self::Button(button) => button.draw(surface, parent_origin, clip, surface_origin, focused),
        }
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        match self {
            Self::Window(window) => window.collect_focusable_ids(ids),
            Self::Label(_) => {}
            Self::Button(button) => ids.push(button.id()),
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> Option<CommandId> {
        match self {
            Self::Window(window) => window.route_event_to(target, event),
            Self::Label(_) => None,
            Self::Button(button) => button.route_event_to(target, event),
        }
    }
}

impl From<Window> for WidgetNode {
    fn from(value: Window) -> Self {
        Self::Window(value)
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
}

impl Root {
    #[must_use]
    pub fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            children: Vec::new(),
            background: Cell::default(),
            focused: None,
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
    /// For now we support focus traversal and targeted delivery to the focused
    /// widget. That is enough to establish the runtime model before pointer and
    /// broadcast-style routing are added.
    pub fn handle_event(&mut self, event: &Event) -> Option<CommandId> {
        self.ensure_focus();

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

        let direction = match key.code {
            KeyCode::Tab if !key.modifiers.shift => 1,
            KeyCode::BackTab => -1,
            KeyCode::Tab if key.modifiers.shift => -1,
            _ => return false,
        };

        self.move_focus(direction);
        true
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

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self
            .bounds
            .translate(parent_origin.x, parent_origin.y);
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
    style: Style,
    focused_style: Style,
}

impl Button {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, label: impl Into<String>, command: CommandId) -> Self {
        Self {
            id,
            bounds,
            label: label.into(),
            command,
            style: Style::new(Color::Default, Color::Default),
            focused_style: Style::new(Color::Default, Color::Default).with_reverse(true),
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
    pub const fn with_style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    #[must_use]
    pub const fn with_focused_style(mut self, style: Style) -> Self {
        self.focused_style = style;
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

        let style = if focused == Some(self.id) {
            self.focused_style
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
            Event::Key(KeyEvent {
                code: KeyCode::Enter | KeyCode::Char(' '),
                ..
            }) => Some(self.command),
            _ => None,
        }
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
    frame_style: Style,
    title_style: Style,
    children: Vec<WidgetNode>,
}

impl Window {
    #[must_use]
    pub fn new(id: WidgetId, title: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id,
            title: title.into(),
            bounds,
            frame_style: Style::new(Color::Default, Color::Default),
            title_style: Style::new(Color::Default, Color::Default).with_bold(true),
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

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let absolute_bounds = self
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return;
        };

        surface.draw_frame(absolute_bounds, self.frame_style, surface_origin, window_clip);

        // Titles are drawn into the top border now. This is enough to exercise
        // clipping and z-order before we have a richer frame/title model.
        surface.write_text(
            absolute_bounds.origin.offset(2, 0),
            &self.title,
            self.title_style,
            surface_origin,
            window_clip,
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

        for child in &self.children {
            child.draw(surface, content_origin, content_clip, surface_origin, focused);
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

        assert_eq!(surface.get(1, 1).unwrap().symbol, "+");
        assert_eq!(surface.get(12, 1).unwrap().symbol, "+");
        assert_eq!(surface.get(3, 1).unwrap().symbol, "M");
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
        assert_eq!(surface.get(7, 2).unwrap().symbol, "|");
    }

    #[test]
    fn tabs_focus_between_buttons_in_tree_order() {
        let mut root = Root::new(Rect::new(0, 0, 30, 10));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6))
            .with_child(
                Button::new(WidgetId::new(2), Rect::new(1, 1, 6, 1), "One", CommandId::new(10))
                    .into(),
            )
            .with_child(
                Button::new(WidgetId::new(3), Rect::new(1, 2, 6, 1), "Two", CommandId::new(20))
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
            Button::new(WidgetId::new(2), Rect::new(1, 1, 5, 1), "Run", CommandId::new(42))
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
            Button::new(WidgetId::new(2), Rect::new(1, 1, 5, 1), "Run", CommandId::new(42))
                .into(),
        );

        root.push_child(window.into());
        let surface = root.render();

        assert_eq!(surface.get(3, 3).unwrap().symbol, "[");
        assert!(surface.get(3, 3).unwrap().style.reverse);
    }
}
