use crate::core::{
    AxisConstraints, CommandId, ControlThemeContext, ControlThemeSet, Event, KeyEvent,
    LayoutChildOptions, LayoutDirection, LayoutInvalidation, MeasureContext, MouseEvent, Point,
    Rect, SizeConstraints, Surface, Theme,
};

use super::commands::{CommandContext, is_editor_command, is_file_editor_command};
use super::events::{EventResult, Feedback, FeedbackUpdate};
use super::history::{DropDownPopupData, HistorySpec};
use super::identity::{ButtonRole, HelpContext, WidgetId};
use super::{
    ArrowGauge, BarGauge, BorderBox, BrowseButton, BrowseInputLine, Button, ChangeDirectoryDialog,
    CheckBoxes, ClockView, ColorDialog, ColoredText, CommandCheckBoxes, CommandIcon,
    CommandPalette, CommandRadioButtons, Dialog, DropDown, EditWindow, EditableListBox, Editor,
    EditorTabInput, FileDialog, FileEditor, FileInfoPane, FilterInput, Gauge, History, InputLine,
    IntegerInput, Label, ListBox, ListDialog, ModalInputLine, MultiCheckBoxes, ParamText,
    ParamTextArg, PercentGauge, ProgressBar, RadioButtons, ScrollArea, Scroller, SpecialCharDialog,
    SpinnerGauge, StaticText, StatusText, Tab, TimedDialog, TimedDialogText, TimedMessageBox,
    TreeView, TreeViewNode, Window, marked_text_width,
};

/// The current retained widget tree.
///
/// This starts as an enum because it keeps the first rendering path simple
/// while we are still learning what abstraction the runtime really wants.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum WidgetNode {
    Window(Window),
    Dialog(Dialog),
    TimedDialog(TimedDialog),
    Tab(Tab),
    BorderBox(BorderBox),
    ScrollArea(ScrollArea),
    Editor(Editor),
    FileEditor(FileEditor),
    EditWindow(EditWindow),
    ListDialog(ListDialog),
    CommandPalette(CommandPalette),
    ColorDialog(ColorDialog),
    SpecialCharDialog(SpecialCharDialog),
    FileDialog(FileDialog),
    ChangeDirectoryDialog(ChangeDirectoryDialog),
    Scroller(Scroller),
    StaticText(StaticText),
    ParamText(ParamText),
    TimedDialogText(TimedDialogText),
    ColoredText(ColoredText),
    FileInfoPane(FileInfoPane),
    StatusText(StatusText),
    ClockView(ClockView),
    Label(Label),
    History(History),
    BrowseInputLine(BrowseInputLine),
    FilterInput(FilterInput),
    BrowseButton(BrowseButton),
    DropDown(DropDown),
    ProgressBar(ProgressBar),
    Gauge(Gauge),
    PercentGauge(PercentGauge),
    BarGauge(BarGauge),
    ArrowGauge(ArrowGauge),
    SpinnerGauge(SpinnerGauge),
    IntegerInput(IntegerInput),
    InputLine(InputLine),
    ModalInputLine(ModalInputLine),
    ListBox(ListBox),
    EditableListBox(EditableListBox),
    TreeView(TreeView),
    CommandRadioButtons(CommandRadioButtons),
    CommandCheckBoxes(CommandCheckBoxes),
    CommandIcon(CommandIcon),
    RadioButtons(RadioButtons),
    CheckBoxes(CheckBoxes),
    MultiCheckBoxes(MultiCheckBoxes),
    Button(Button),
}

pub(super) enum ListMutation {
    Insert { index: usize, item: String },
    Remove { index: usize },
    Replace { index: usize, item: String },
    Move { from: usize, to: usize },
}

pub(super) enum TreeMutation {
    Insert {
        parent: Vec<usize>,
        index: usize,
        node: TreeViewNode,
    },
    Remove {
        parent: Vec<usize>,
        index: usize,
    },
    Replace {
        path: Vec<usize>,
        node: TreeViewNode,
    },
    Move {
        parent: Vec<usize>,
        from: usize,
        to: usize,
    },
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum RetainedMutationProbe {
    WindowTitle,
    StaticText,
    ButtonLabel,
    InputText,
    DropDownSelection(usize),
    RadioSelection(usize),
    ClusterValue,
    ListSelection(usize),
    ListItems,
    TreeRoot,
    ProgressValue,
    GaugeValue,
    TabPage(usize),
    LayoutChild(WidgetId),
}

pub(in crate::widgets) fn child_index_containing(
    children: &[WidgetNode],
    target: WidgetId,
) -> Option<usize> {
    children
        .iter()
        .position(|child| child_contains_target(child, target))
}

pub(in crate::widgets) fn child_contains_target(child: &WidgetNode, target: WidgetId) -> bool {
    child.id() == target || child.contains_id(target)
}

impl WidgetNode {
    pub(crate) fn accepts_retained_mutation(
        &self,
        target: WidgetId,
        probe: RetainedMutationProbe,
    ) -> bool {
        if self.id() == target {
            return match (self, probe) {
                (
                    Self::Window(_) | Self::Dialog(_) | Self::TimedDialog(_),
                    RetainedMutationProbe::WindowTitle,
                ) => true,
                (Self::StaticText(_), RetainedMutationProbe::StaticText) => true,
                (
                    Self::Button(_) | Self::BrowseButton(_) | Self::CommandIcon(_),
                    RetainedMutationProbe::ButtonLabel,
                ) => true,
                (
                    Self::IntegerInput(_)
                    | Self::InputLine(_)
                    | Self::BrowseInputLine(_)
                    | Self::FilterInput(_)
                    | Self::ModalInputLine(_)
                    | Self::Editor(_)
                    | Self::FileEditor(_),
                    RetainedMutationProbe::InputText,
                ) => true,
                (Self::DropDown(drop_down), RetainedMutationProbe::DropDownSelection(index)) => {
                    index < drop_down.items().len()
                }
                (Self::RadioButtons(radio), RetainedMutationProbe::RadioSelection(index)) => {
                    radio.can_select(index)
                }
                (
                    Self::CheckBoxes(_) | Self::CommandCheckBoxes(_) | Self::MultiCheckBoxes(_),
                    RetainedMutationProbe::ClusterValue,
                ) => true,
                (Self::ListBox(list), RetainedMutationProbe::ListSelection(index)) => {
                    index < list.items().len()
                }
                (Self::EditableListBox(list), RetainedMutationProbe::ListSelection(index)) => {
                    index < list.items().len()
                }
                (Self::ListBox(_), RetainedMutationProbe::ListItems) => true,
                (Self::TreeView(_), RetainedMutationProbe::TreeRoot) => true,
                (Self::ProgressBar(_), RetainedMutationProbe::ProgressValue) => true,
                (
                    Self::Gauge(_)
                    | Self::PercentGauge(_)
                    | Self::BarGauge(_)
                    | Self::ArrowGauge(_)
                    | Self::SpinnerGauge(_),
                    RetainedMutationProbe::GaugeValue,
                ) => true,
                (Self::Tab(tab), RetainedMutationProbe::TabPage(index)) => {
                    tab.can_activate_page(index)
                }
                (Self::BorderBox(layout), RetainedMutationProbe::LayoutChild(child)) => layout
                    .children
                    .iter()
                    .any(|candidate| candidate.id() == child),
                _ => false,
            };
        }

        match self {
            Self::Window(window) => window
                .children
                .iter()
                .any(|child| child.accepts_retained_mutation(target, probe)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .any(|child| child.accepts_retained_mutation(target, probe)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .any(|child| child.accepts_retained_mutation(target, probe)),
            Self::Tab(tab) => tab.pages.iter().any(|page| {
                page.children
                    .iter()
                    .any(|child| child.accepts_retained_mutation(target, probe))
            }),
            Self::BorderBox(layout) => layout
                .children
                .iter()
                .any(|child| child.accepts_retained_mutation(target, probe)),
            Self::ScrollArea(area) => area
                .children
                .iter()
                .any(|child| child.accepts_retained_mutation(target, probe)),
            Self::EditWindow(window) => window
                .window
                .children
                .iter()
                .any(|child| child.accepts_retained_mutation(target, probe)),
            _ => false,
        }
    }

    pub(super) fn set_layout_child_options(
        &mut self,
        container: WidgetId,
        child: WidgetId,
        options: LayoutChildOptions,
    ) -> Option<LayoutInvalidation> {
        match self {
            Self::BorderBox(layout) if layout.id() == container => {
                Some(layout.set_child_layout_options(child, options))
            }
            Self::Window(window) => window
                .children
                .iter_mut()
                .find_map(|node| node.set_layout_child_options(container, child, options)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .find_map(|node| node.set_layout_child_options(container, child, options)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .find_map(|node| node.set_layout_child_options(container, child, options)),
            Self::Tab(tab) => tab
                .pages
                .iter_mut()
                .flat_map(|page| page.children.iter_mut())
                .find_map(|node| node.set_layout_child_options(container, child, options)),
            Self::BorderBox(layout) => layout
                .children
                .iter_mut()
                .find_map(|node| node.set_layout_child_options(container, child, options)),
            Self::ScrollArea(area) => area
                .children
                .iter_mut()
                .find_map(|node| node.set_layout_child_options(container, child, options)),
            Self::EditWindow(window) => window
                .window
                .children
                .iter_mut()
                .find_map(|node| node.set_layout_child_options(container, child, options)),
            _ => None,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        match self {
            Self::Window(window) => window.id(),
            Self::Dialog(dialog) => dialog.id(),
            Self::TimedDialog(dialog) => dialog.id(),
            Self::Tab(tab) => tab.id(),
            Self::BorderBox(border_box) => border_box.id(),
            Self::ScrollArea(scroll_area) => scroll_area.id(),
            Self::Editor(editor) => editor.id(),
            Self::FileEditor(file_editor) => file_editor.id(),
            Self::EditWindow(edit_window) => edit_window.id(),
            Self::ListDialog(list_dialog) => list_dialog.id(),
            Self::CommandPalette(command_palette) => command_palette.id(),
            Self::ColorDialog(color_dialog) => color_dialog.id(),
            Self::SpecialCharDialog(dialog) => dialog.id(),
            Self::FileDialog(file_dialog) => file_dialog.id(),
            Self::ChangeDirectoryDialog(change_directory_dialog) => change_directory_dialog.id(),
            Self::Scroller(scroller) => scroller.id(),
            Self::StaticText(text) => text.id(),
            Self::ParamText(text) => text.id(),
            Self::TimedDialogText(text) => text.id(),
            Self::ColoredText(text) => text.id(),
            Self::FileInfoPane(pane) => pane.id(),
            Self::StatusText(text) => text.id(),
            Self::ClockView(clock) => clock.id(),
            Self::Label(label) => label.id(),
            Self::History(history) => history.id(),
            Self::BrowseInputLine(input_line) => input_line.id(),
            Self::FilterInput(input_line) => input_line.id(),
            Self::BrowseButton(button) => button.id(),
            Self::DropDown(drop_down) => drop_down.id(),
            Self::ProgressBar(progress_bar) => progress_bar.id(),
            Self::Gauge(gauge) => gauge.id(),
            Self::PercentGauge(gauge) => gauge.id(),
            Self::BarGauge(gauge) => gauge.id(),
            Self::ArrowGauge(gauge) => gauge.id(),
            Self::SpinnerGauge(gauge) => gauge.id(),
            Self::IntegerInput(integer_input) => integer_input.id(),
            Self::InputLine(input_line) => input_line.id(),
            Self::ModalInputLine(input_line) => input_line.id(),
            Self::ListBox(list_box) => list_box.id(),
            Self::EditableListBox(editable_list_box) => editable_list_box.id(),
            Self::TreeView(outline) => outline.id(),
            Self::CommandRadioButtons(radio_buttons) => radio_buttons.id(),
            Self::CommandCheckBoxes(check_boxes) => check_boxes.id(),
            Self::CommandIcon(icon) => icon.id(),
            Self::RadioButtons(radio_buttons) => radio_buttons.id(),
            Self::CheckBoxes(check_boxes) => check_boxes.id(),
            Self::MultiCheckBoxes(multi_check_boxes) => multi_check_boxes.id(),
            Self::Button(button) => button.id(),
        }
    }

    pub(super) const fn is_dialog_shell(&self) -> bool {
        matches!(
            self,
            Self::Dialog(_)
                | Self::TimedDialog(_)
                | Self::ListDialog(_)
                | Self::CommandPalette(_)
                | Self::ColorDialog(_)
                | Self::SpecialCharDialog(_)
                | Self::FileDialog(_)
                | Self::ChangeDirectoryDialog(_)
        )
    }

    pub(super) const fn is_tileable_window_shell(&self) -> bool {
        matches!(self, Self::Window(_) | Self::EditWindow(_))
    }

    pub(super) const fn is_hidden_window_shell(&self) -> bool {
        match self {
            Self::Window(window) => window.is_hidden(),
            Self::EditWindow(edit_window) => edit_window.is_hidden(),
            _ => false,
        }
    }

    pub(super) const fn is_visible_window_shell(&self) -> bool {
        self.is_tileable_window_shell() && !self.is_hidden_window_shell()
    }

    pub(super) fn hide_window_shell(&mut self) -> bool {
        match self {
            Self::Window(window) => window.hide(),
            Self::EditWindow(edit_window) => edit_window.hide(),
            _ => false,
        }
    }

    pub(super) fn show_window_shell(&mut self) -> bool {
        match self {
            Self::Window(window) => window.show(),
            Self::EditWindow(edit_window) => edit_window.show(),
            _ => false,
        }
    }

    pub(super) fn locate_tileable_window(&mut self, bounds: Rect) {
        match self {
            Self::Window(window) => window.locate(bounds),
            Self::EditWindow(edit_window) => edit_window.locate(bounds),
            _ => {}
        }
    }

    pub(super) fn window_list_title(&self) -> Option<&str> {
        match self {
            Self::Window(window) => Some(window.title()),
            Self::EditWindow(edit_window) => Some(edit_window.title()),
            _ => None,
        }
    }

    pub(super) const fn window_number(&self) -> u16 {
        match self {
            Self::Window(window) => window.number(),
            Self::EditWindow(edit_window) => edit_window.number(),
            _ => 0,
        }
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        match self {
            Self::Window(window) => window.bounds(),
            Self::Dialog(dialog) => dialog.bounds(),
            Self::TimedDialog(dialog) => dialog.bounds(),
            Self::Tab(tab) => tab.bounds(),
            Self::BorderBox(border_box) => border_box.bounds(),
            Self::ScrollArea(scroll_area) => scroll_area.bounds(),
            Self::Editor(editor) => editor.bounds(),
            Self::FileEditor(file_editor) => file_editor.bounds(),
            Self::EditWindow(edit_window) => edit_window.bounds(),
            Self::ListDialog(list_dialog) => list_dialog.bounds(),
            Self::CommandPalette(command_palette) => command_palette.bounds(),
            Self::ColorDialog(color_dialog) => color_dialog.bounds(),
            Self::SpecialCharDialog(special_char_dialog) => special_char_dialog.bounds(),
            Self::FileDialog(file_dialog) => file_dialog.bounds(),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.bounds()
            }
            Self::Scroller(scroller) => scroller.bounds(),
            Self::StaticText(text) => text.bounds(),
            Self::ParamText(text) => text.bounds(),
            Self::TimedDialogText(text) => text.bounds(),
            Self::ColoredText(text) => text.bounds(),
            Self::FileInfoPane(pane) => pane.bounds(),
            Self::StatusText(text) => text.bounds(),
            Self::ClockView(clock) => clock.bounds(),
            Self::Label(label) => label.bounds(),
            Self::History(history) => history.bounds(),
            Self::BrowseInputLine(input_line) => input_line.bounds(),
            Self::FilterInput(input_line) => input_line.bounds(),
            Self::BrowseButton(button) => button.bounds(),
            Self::DropDown(drop_down) => drop_down.bounds(),
            Self::ProgressBar(progress_bar) => progress_bar.bounds(),
            Self::Gauge(gauge) => gauge.bounds(),
            Self::PercentGauge(gauge) => gauge.bounds(),
            Self::BarGauge(gauge) => gauge.bounds(),
            Self::ArrowGauge(gauge) => gauge.bounds(),
            Self::SpinnerGauge(gauge) => gauge.bounds(),
            Self::IntegerInput(integer_input) => integer_input.bounds(),
            Self::InputLine(input_line) => input_line.bounds(),
            Self::ModalInputLine(input_line) => input_line.bounds(),
            Self::ListBox(list_box) => list_box.bounds(),
            Self::EditableListBox(editable_list_box) => editable_list_box.bounds(),
            Self::TreeView(outline) => outline.bounds(),
            Self::CommandRadioButtons(radio_buttons) => radio_buttons.bounds(),
            Self::CommandCheckBoxes(check_boxes) => check_boxes.bounds(),
            Self::CommandIcon(icon) => icon.bounds(),
            Self::RadioButtons(radio_buttons) => radio_buttons.bounds(),
            Self::CheckBoxes(check_boxes) => check_boxes.bounds(),
            Self::MultiCheckBoxes(multi_check_boxes) => multi_check_boxes.bounds(),
            Self::Button(button) => button.bounds(),
        }
    }

    /// Reports the widget's intrinsic constraints for retained layout.
    ///
    /// Existing constructor bounds remain the preferred size during migration;
    /// semantic control families define whether either axis may stretch.
    #[must_use]
    pub fn measure(&self, context: MeasureContext) -> SizeConstraints {
        let size = self.bounds().size;
        let fixed_width = AxisConstraints::fixed(size.width);
        let fixed_height = AxisConstraints::fixed(size.height);
        let horizontal = AxisConstraints::new(size.width.min(4), size.width, None).with_stretch(1);
        let vertical = AxisConstraints::new(size.height.min(2), size.height, None).with_stretch(1);

        match self {
            Self::StaticText(text) => text.layout_constraints(context),
            Self::Label(label) => {
                let width = marked_text_width(label.text()).min(u16::MAX as usize) as u16;
                SizeConstraints::new(
                    AxisConstraints::fixed(width),
                    AxisConstraints::fixed(size.height.max(1)),
                )
            }
            Self::Button(button) => {
                let width = marked_text_width(button.label())
                    .saturating_add(4)
                    .min(u16::MAX as usize) as u16;
                SizeConstraints::new(
                    AxisConstraints::fixed(width),
                    AxisConstraints::fixed(button.intrinsic_height()),
                )
            }
            Self::BrowseButton(button) => {
                let width = marked_text_width(button.button.label())
                    .saturating_add(4)
                    .min(u16::MAX as usize) as u16;
                SizeConstraints::new(
                    AxisConstraints::fixed(width),
                    AxisConstraints::fixed(size.height.max(1)),
                )
            }
            Self::CommandRadioButtons(buttons) => {
                buttons.radio_buttons.cluster.layout_constraints()
            }
            Self::CommandCheckBoxes(boxes) => boxes.check_boxes.cluster.layout_constraints(),
            Self::RadioButtons(buttons) => buttons.cluster.layout_constraints(),
            Self::CheckBoxes(boxes) => boxes.cluster.layout_constraints(),
            Self::MultiCheckBoxes(boxes) => boxes.cluster.layout_constraints(),
            Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::DropDown(_) => SizeConstraints::new(horizontal, fixed_height),
            Self::ScrollArea(_)
            | Self::Editor(_)
            | Self::FileEditor(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_) => SizeConstraints::new(horizontal, vertical),
            Self::Tab(tab) => tab.layout_constraints(context),
            Self::BorderBox(border_box) => border_box.measure(context),
            Self::Window(_)
            | Self::Dialog(_)
            | Self::TimedDialog(_)
            | Self::EditWindow(_)
            | Self::ListDialog(_)
            | Self::CommandPalette(_)
            | Self::ColorDialog(_)
            | Self::SpecialCharDialog(_)
            | Self::FileDialog(_)
            | Self::ChangeDirectoryDialog(_) => SizeConstraints::new(horizontal, vertical),
            _ => SizeConstraints::new(fixed_width, fixed_height),
        }
    }

    pub(super) const fn trailing_layout_reserve(&self, direction: LayoutDirection) -> u16 {
        match (direction, self) {
            (LayoutDirection::Row, Self::Button(_) | Self::BrowseButton(_)) => 1,
            _ => 0,
        }
    }

    /// Assigns the local rectangle produced by a retained layout container.
    pub(super) fn set_layout_bounds(&mut self, bounds: Rect) {
        match self {
            Self::Window(window) => window.locate(bounds),
            Self::Dialog(dialog) => dialog.window.locate(bounds),
            Self::TimedDialog(dialog) => dialog.dialog.window.locate(bounds),
            Self::Tab(tab) => tab.arrange(bounds),
            Self::BorderBox(border_box) => border_box.arrange(bounds),
            Self::ScrollArea(scroll_area) => scroll_area.bounds = bounds,
            Self::Editor(editor) => editor.bounds = bounds,
            Self::FileEditor(file_editor) => file_editor.editor.bounds = bounds,
            Self::EditWindow(edit_window) => edit_window.window.locate(bounds),
            Self::ListDialog(list_dialog) => list_dialog.window.locate(bounds),
            Self::CommandPalette(command_palette) => command_palette.window.locate(bounds),
            Self::ColorDialog(color_dialog) => color_dialog.window.locate(bounds),
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.window.locate(bounds);
            }
            Self::FileDialog(file_dialog) => file_dialog.window.locate(bounds),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.window.locate(bounds)
            }
            Self::Scroller(scroller) => scroller.bounds = bounds,
            Self::StaticText(text) => text.bounds = bounds,
            Self::ParamText(text) => text.bounds = bounds,
            Self::TimedDialogText(text) => text.bounds = bounds,
            Self::ColoredText(text) => text.bounds = bounds,
            Self::FileInfoPane(pane) => pane.bounds = bounds,
            Self::StatusText(text) => text.bounds = bounds,
            Self::ClockView(clock) => clock.bounds = bounds,
            Self::Label(label) => label.bounds = bounds,
            Self::History(history) => history.bounds = bounds,
            Self::BrowseInputLine(input_line) => input_line.input_line.bounds = bounds,
            Self::FilterInput(input_line) => input_line.input_line.bounds = bounds,
            Self::BrowseButton(button) => button.button.bounds = bounds,
            Self::DropDown(drop_down) => drop_down.bounds = bounds,
            Self::ProgressBar(progress_bar) => progress_bar.bounds = bounds,
            Self::Gauge(gauge) => gauge.state.bounds = bounds,
            Self::PercentGauge(gauge) => gauge.state.bounds = bounds,
            Self::BarGauge(gauge) => gauge.state.bounds = bounds,
            Self::ArrowGauge(gauge) => gauge.state.bounds = bounds,
            Self::SpinnerGauge(gauge) => gauge.state.bounds = bounds,
            Self::IntegerInput(integer_input) => integer_input.input_line.bounds = bounds,
            Self::InputLine(input_line) => input_line.bounds = bounds,
            Self::ModalInputLine(input_line) => input_line.input_line.bounds = bounds,
            Self::ListBox(list_box) => list_box.bounds = bounds,
            Self::EditableListBox(editable_list_box) => editable_list_box.list_box.bounds = bounds,
            Self::TreeView(outline) => outline.bounds = bounds,
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.radio_buttons.cluster.bounds = bounds;
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.check_boxes.cluster.bounds = bounds;
            }
            Self::CommandIcon(icon) => icon.text.bounds = bounds,
            Self::RadioButtons(radio_buttons) => radio_buttons.cluster.bounds = bounds,
            Self::CheckBoxes(check_boxes) => check_boxes.cluster.bounds = bounds,
            Self::MultiCheckBoxes(multi_check_boxes) => multi_check_boxes.cluster.bounds = bounds,
            Self::Button(button) => button.bounds = bounds,
        }
    }

    pub(super) fn arrange_layout_root(&mut self, bounds: Rect) -> bool {
        match self {
            Self::BorderBox(layout) if layout.is_layout() => {
                layout.arrange(bounds);
                true
            }
            _ => false,
        }
    }

    pub(super) fn layout_root_constraints(
        &self,
        context: MeasureContext,
    ) -> Option<SizeConstraints> {
        match self {
            Self::BorderBox(layout) if layout.is_layout() => Some(layout.measure(context)),
            _ => None,
        }
    }

    pub(super) fn apply_root_resize(&mut self, desktop_bounds: Rect) {
        match self {
            Self::Window(window) => window.resolve_within(desktop_bounds),
            Self::Dialog(dialog) => dialog.recenter_within(desktop_bounds),
            Self::TimedDialog(dialog) => dialog.recenter_within(desktop_bounds),
            Self::Tab(_)
            | Self::BorderBox(_)
            | Self::ScrollArea(_)
            | Self::Editor(_)
            | Self::FileEditor(_) => {}
            Self::EditWindow(edit_window) => {
                if edit_window.is_responsive() {
                    edit_window.resolve_within(desktop_bounds);
                } else {
                    edit_window.keep_grabbable_within(desktop_bounds);
                }
            }
            Self::ListDialog(list_dialog) => list_dialog.recenter_within(desktop_bounds),
            Self::CommandPalette(command_palette) => {
                command_palette.recenter_within(desktop_bounds)
            }
            Self::ColorDialog(color_dialog) => color_dialog.recenter_within(desktop_bounds),
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.recenter_within(desktop_bounds)
            }
            Self::FileDialog(file_dialog) => file_dialog.recenter_within(desktop_bounds),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.recenter_within(desktop_bounds)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_) => {}
        }
    }

    pub(super) fn apply_mount_layout(&mut self, desktop_bounds: Rect) {
        match self {
            Self::Window(window) if window.is_responsive() => window.resolve_within(desktop_bounds),
            Self::Dialog(dialog) if dialog.is_responsive() => dialog.resolve_within(desktop_bounds),
            Self::EditWindow(edit_window) if edit_window.is_responsive() => {
                edit_window.resolve_within(desktop_bounds)
            }
            _ => {}
        }
    }

    pub(super) fn refresh_retained_layout(&mut self) -> bool {
        match self {
            Self::BorderBox(layout) => layout.refresh_retained_layout(),
            Self::Window(window) => {
                let mut changed = false;
                for child in &mut window.children {
                    changed |= child.refresh_retained_layout();
                }
                if changed {
                    window.arrange_layout_children();
                }
                changed
            }
            Self::Dialog(dialog) => {
                let mut changed = false;
                for child in &mut dialog.window.children {
                    changed |= child.refresh_retained_layout();
                }
                if changed {
                    dialog.resolve_within(dialog.window.desktop_bounds);
                }
                changed
            }
            _ => false,
        }
    }

    pub(super) fn update_desktop_bounds(&mut self, desktop_bounds: Rect) {
        match self {
            Self::Window(window) => window.set_desktop_bounds(desktop_bounds),
            Self::Dialog(dialog) => dialog.window.set_desktop_bounds(desktop_bounds),
            Self::TimedDialog(dialog) => dialog.dialog.window.set_desktop_bounds(desktop_bounds),
            Self::Tab(_)
            | Self::BorderBox(_)
            | Self::ScrollArea(_)
            | Self::Editor(_)
            | Self::FileEditor(_) => {}
            Self::EditWindow(edit_window) => edit_window.set_desktop_bounds(desktop_bounds),
            Self::ListDialog(list_dialog) => list_dialog.window.set_desktop_bounds(desktop_bounds),
            Self::CommandPalette(command_palette) => {
                command_palette.window.set_desktop_bounds(desktop_bounds)
            }
            Self::ColorDialog(color_dialog) => {
                color_dialog.window.set_desktop_bounds(desktop_bounds)
            }
            Self::SpecialCharDialog(special_char_dialog) => special_char_dialog
                .window
                .set_desktop_bounds(desktop_bounds),
            Self::FileDialog(file_dialog) => file_dialog.window.set_desktop_bounds(desktop_bounds),
            Self::ChangeDirectoryDialog(change_directory_dialog) => change_directory_dialog
                .window
                .set_desktop_bounds(desktop_bounds),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_) => {}
        }
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        self.apply_theme_in_context(theme, ControlThemeContext::Desktop);
    }

    pub(super) fn apply_theme_with_controls(
        &mut self,
        theme: &Theme,
        context: ControlThemeContext,
        controls: &ControlThemeSet,
    ) {
        match self {
            Self::Window(window) => window.apply_theme(theme),
            Self::Dialog(dialog) => dialog.apply_theme(theme),
            Self::TimedDialog(dialog) => dialog.apply_theme(theme),
            Self::Tab(tab) => tab.apply_theme_with_controls(theme, context, *controls),
            Self::BorderBox(border_box) => {
                border_box.apply_theme_with_controls(theme, context, *controls)
            }
            Self::ScrollArea(scroll_area) => {
                scroll_area.apply_theme_with_controls(theme, context, *controls)
            }
            Self::Editor(editor) => editor.apply_theme_in_context(theme, context, controls),
            Self::FileEditor(file_editor) => {
                file_editor.apply_theme_in_context(theme, context, controls)
            }
            Self::EditWindow(edit_window) => edit_window.apply_theme(theme),
            Self::ListDialog(list_dialog) => list_dialog.apply_theme(theme),
            Self::CommandPalette(command_palette) => command_palette.apply_theme(theme),
            Self::ColorDialog(color_dialog) => color_dialog.apply_theme(theme),
            Self::SpecialCharDialog(special_char_dialog) => special_char_dialog.apply_theme(theme),
            Self::FileDialog(file_dialog) => file_dialog.apply_theme(theme),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.apply_theme(theme)
            }
            Self::Scroller(scroller) => scroller.apply_control_theme(controls),
            Self::StaticText(text) => text.apply_control_theme(controls),
            Self::ParamText(text) => text.apply_control_theme(controls),
            Self::TimedDialogText(text) => text.apply_control_theme(controls),
            Self::ColoredText(text) => text.apply_theme(theme, controls),
            Self::FileInfoPane(pane) => pane.apply_theme(controls),
            Self::StatusText(text) => text.apply_control_theme(controls),
            Self::ClockView(clock) => clock.apply_control_theme(controls),
            Self::Label(label) => label.apply_control_theme(controls),
            Self::History(history) => history.apply_control_theme(controls),
            Self::BrowseInputLine(input_line) => input_line.apply_control_theme(controls),
            Self::FilterInput(input_line) => input_line.apply_control_theme(controls),
            Self::BrowseButton(button) => button.apply_control_theme(controls),
            Self::DropDown(drop_down) => drop_down.apply_control_theme(controls),
            Self::ProgressBar(progress_bar) => progress_bar.apply_control_theme(controls),
            Self::Gauge(gauge) => gauge.apply_control_theme(controls),
            Self::PercentGauge(gauge) => gauge.apply_control_theme(controls),
            Self::BarGauge(gauge) => gauge.apply_control_theme(controls),
            Self::ArrowGauge(gauge) => gauge.apply_control_theme(controls),
            Self::SpinnerGauge(gauge) => gauge.apply_control_theme(controls),
            Self::IntegerInput(integer_input) => integer_input.apply_control_theme(controls),
            Self::InputLine(input_line) => input_line.apply_control_theme(controls),
            Self::ModalInputLine(input_line) => input_line.apply_control_theme(controls),
            Self::ListBox(list_box) => list_box.apply_theme_in_context(theme, context, controls),
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.apply_theme_in_context(theme, context, controls)
            }
            Self::TreeView(outline) => outline.apply_theme_in_context(theme, context, controls),
            Self::CommandRadioButtons(radio_buttons) => radio_buttons.apply_control_theme(controls),
            Self::CommandCheckBoxes(check_boxes) => check_boxes.apply_control_theme(controls),
            Self::CommandIcon(icon) => icon.apply_control_theme(controls),
            Self::RadioButtons(radio_buttons) => radio_buttons.apply_control_theme(controls),
            Self::CheckBoxes(check_boxes) => check_boxes.apply_control_theme(controls),
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.apply_control_theme(controls)
            }
            Self::Button(button) => button.apply_control_theme(controls),
        }
    }

    pub(super) fn apply_theme_in_context(&mut self, theme: &Theme, context: ControlThemeContext) {
        let controls = theme.control_themes(context);
        match self {
            Self::Window(window) => window.apply_theme(theme),
            Self::Dialog(dialog) => dialog.apply_theme(theme),
            Self::TimedDialog(dialog) => dialog.apply_theme(theme),
            Self::Tab(tab) => tab.apply_theme(theme, context),
            Self::BorderBox(border_box) => border_box.apply_theme(theme, context),
            Self::ScrollArea(scroll_area) => scroll_area.apply_theme(theme, context),
            Self::Editor(editor) => editor.apply_theme_in_context(theme, context, &controls),
            Self::FileEditor(file_editor) => {
                file_editor.apply_theme_in_context(theme, context, &controls)
            }
            Self::EditWindow(edit_window) => edit_window.apply_theme(theme),
            Self::ListDialog(list_dialog) => list_dialog.apply_theme(theme),
            Self::CommandPalette(command_palette) => command_palette.apply_theme(theme),
            Self::ColorDialog(color_dialog) => color_dialog.apply_theme(theme),
            Self::SpecialCharDialog(special_char_dialog) => special_char_dialog.apply_theme(theme),
            Self::FileDialog(file_dialog) => file_dialog.apply_theme(theme),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.apply_theme(theme)
            }
            Self::Scroller(scroller) => scroller.apply_control_theme(&controls),
            Self::StaticText(text) => text.apply_control_theme(&controls),
            Self::ParamText(text) => text.apply_control_theme(&controls),
            Self::TimedDialogText(text) => text.apply_control_theme(&controls),
            Self::ColoredText(text) => text.apply_theme(theme, &controls),
            Self::FileInfoPane(pane) => pane.apply_theme(&controls),
            Self::StatusText(text) => text.apply_control_theme(&controls),
            Self::ClockView(clock) => clock.apply_control_theme(&controls),
            Self::Label(label) => label.apply_control_theme(&controls),
            Self::History(history) => history.apply_control_theme(&controls),
            Self::BrowseInputLine(input_line) => input_line.apply_control_theme(&controls),
            Self::FilterInput(input_line) => input_line.apply_control_theme(&controls),
            Self::BrowseButton(button) => button.apply_control_theme(&controls),
            Self::DropDown(drop_down) => drop_down.apply_control_theme(&controls),
            Self::ProgressBar(progress_bar) => progress_bar.apply_control_theme(&controls),
            Self::Gauge(gauge) => gauge.apply_control_theme(&controls),
            Self::PercentGauge(gauge) => gauge.apply_control_theme(&controls),
            Self::BarGauge(gauge) => gauge.apply_control_theme(&controls),
            Self::ArrowGauge(gauge) => gauge.apply_control_theme(&controls),
            Self::SpinnerGauge(gauge) => gauge.apply_control_theme(&controls),
            Self::IntegerInput(integer_input) => integer_input.apply_control_theme(&controls),
            Self::InputLine(input_line) => input_line.apply_control_theme(&controls),
            Self::ModalInputLine(input_line) => input_line.apply_control_theme(&controls),
            Self::ListBox(list_box) => list_box.apply_theme_in_context(theme, context, &controls),
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.apply_theme_in_context(theme, context, &controls)
            }
            Self::TreeView(outline) => outline.apply_theme_in_context(theme, context, &controls),
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.apply_control_theme(&controls)
            }
            Self::CommandCheckBoxes(check_boxes) => check_boxes.apply_control_theme(&controls),
            Self::CommandIcon(icon) => icon.apply_control_theme(&controls),
            Self::RadioButtons(radio_buttons) => radio_buttons.apply_control_theme(&controls),
            Self::CheckBoxes(check_boxes) => check_boxes.apply_control_theme(&controls),
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.apply_control_theme(&controls)
            }
            Self::Button(button) => button.apply_control_theme(&controls),
        }
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.draw_with_default_button_visuals(
            surface,
            parent_origin,
            clip,
            surface_origin,
            focused,
            true,
        );
    }

    pub(super) fn draw_with_default_button_visuals(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
        show_default_button_visuals: bool,
    ) {
        match self {
            Self::Window(window) => {
                window.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Dialog(dialog) => {
                dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::TimedDialog(dialog) => {
                dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Tab(tab) => {
                tab.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::BorderBox(border_box) => {
                border_box.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ScrollArea(scroll_area) => {
                scroll_area.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Editor(editor) => {
                editor.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::FileEditor(file_editor) => {
                file_editor.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::EditWindow(edit_window) => {
                edit_window.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ListDialog(list_dialog) => {
                list_dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::CommandPalette(command_palette) => {
                command_palette.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ColorDialog(color_dialog) => {
                color_dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Scroller(scroller) => {
                scroller.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::StaticText(text) => {
                text.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::ParamText(text) => {
                text.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::TimedDialogText(text) => {
                text.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::ColoredText(text) => {
                text.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::FileInfoPane(pane) => {
                pane.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::StatusText(text) => {
                text.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::ClockView(clock) => {
                clock.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::Label(label) => label.draw(surface, parent_origin, clip, surface_origin, focused),
            Self::History(history) => {
                history.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::BrowseInputLine(input_line) => {
                input_line.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::FilterInput(input_line) => {
                input_line.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::BrowseButton(button) => {
                button.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::DropDown(drop_down) => {
                drop_down.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ProgressBar(progress_bar) => {
                progress_bar.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::Gauge(gauge) => gauge.draw(surface, parent_origin, clip, surface_origin),
            Self::PercentGauge(gauge) => gauge.draw(surface, parent_origin, clip, surface_origin),
            Self::BarGauge(gauge) => gauge.draw(surface, parent_origin, clip, surface_origin),
            Self::ArrowGauge(gauge) => gauge.draw(surface, parent_origin, clip, surface_origin),
            Self::SpinnerGauge(gauge) => gauge.draw(surface, parent_origin, clip, surface_origin),
            Self::IntegerInput(integer_input) => {
                integer_input.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::InputLine(input_line) => {
                input_line.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ModalInputLine(input_line) => {
                input_line.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ListBox(list_box) => {
                list_box.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::TreeView(outline) => {
                outline.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::CommandIcon(icon) => {
                icon.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::RadioButtons(radio_buttons) => {
                radio_buttons.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::CheckBoxes(check_boxes) => {
                check_boxes.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Button(button) => {
                button.draw_with_default_visuals(
                    surface,
                    parent_origin,
                    clip,
                    surface_origin,
                    focused,
                    show_default_button_visuals,
                );
            }
        }
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        match self {
            Self::Window(window) => window.collect_focusable_ids(ids),
            Self::Dialog(dialog) => dialog.collect_focusable_ids(ids),
            Self::TimedDialog(dialog) => dialog.collect_focusable_ids(ids),
            Self::Tab(tab) => tab.collect_focusable_ids(ids),
            Self::BorderBox(border_box) => border_box.collect_focusable_ids(ids),
            Self::ScrollArea(scroll_area) => scroll_area.collect_focusable_ids(ids),
            Self::Editor(editor) => ids.push(editor.id()),
            Self::FileEditor(file_editor) => ids.push(file_editor.id()),
            Self::EditWindow(edit_window) => edit_window.collect_focusable_ids(ids),
            Self::ListDialog(list_dialog) => list_dialog.collect_focusable_ids(ids),
            Self::CommandPalette(command_palette) => command_palette.collect_focusable_ids(ids),
            Self::ColorDialog(color_dialog) => color_dialog.collect_focusable_ids(ids),
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.collect_focusable_ids(ids)
            }
            Self::FileDialog(file_dialog) => file_dialog.collect_focusable_ids(ids),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.collect_focusable_ids(ids)
            }
            Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => {}
            Self::DropDown(drop_down) => ids.push(drop_down.id()),
            Self::Scroller(scroller) => ids.push(scroller.id()),
            Self::IntegerInput(integer_input) => ids.push(integer_input.id()),
            Self::InputLine(input_line) => ids.push(input_line.id()),
            Self::BrowseInputLine(input_line) => ids.push(input_line.id()),
            Self::ModalInputLine(input_line) => ids.push(input_line.id()),
            Self::ListBox(list_box) => {
                if list_box.is_focusable() {
                    ids.push(list_box.id());
                }
            }
            Self::EditableListBox(editable_list_box) => {
                if editable_list_box.is_focusable() {
                    ids.push(editable_list_box.id());
                }
            }
            Self::TreeView(outline) => {
                if outline.is_focusable() {
                    ids.push(outline.id());
                }
            }
            Self::CommandRadioButtons(radio_buttons) => {
                if radio_buttons.is_focusable() {
                    ids.push(radio_buttons.id());
                }
            }
            Self::CommandCheckBoxes(check_boxes) => {
                if check_boxes.is_focusable() {
                    ids.push(check_boxes.id());
                }
            }
            Self::CommandIcon(_) => {}
            Self::RadioButtons(radio_buttons) => {
                if radio_buttons.is_focusable() {
                    ids.push(radio_buttons.id());
                }
            }
            Self::CheckBoxes(check_boxes) => {
                if check_boxes.is_focusable() {
                    ids.push(check_boxes.id());
                }
            }
            Self::MultiCheckBoxes(multi_check_boxes) => {
                if multi_check_boxes.is_focusable() {
                    ids.push(multi_check_boxes.id());
                }
            }
            Self::FilterInput(input_line) => ids.push(input_line.id()),
            Self::BrowseButton(button) => ids.push(button.id()),
            Self::Button(button) => ids.push(button.id()),
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        match self {
            Self::Window(window) => window.route_event_to(target, event),
            Self::Dialog(dialog) => dialog.route_event_to(target, event),
            Self::TimedDialog(dialog) => dialog.route_event_to(target, event),
            Self::Tab(tab) => tab.route_event_to(target, event),
            Self::BorderBox(border_box) => border_box.route_event_to(target, event),
            Self::ScrollArea(scroll_area) => scroll_area.route_event_to(target, event),
            Self::Editor(editor) => editor.route_event_to(target, event),
            Self::FileEditor(file_editor) => file_editor.route_event_to(target, event),
            Self::EditWindow(edit_window) => edit_window.route_event_to(target, event),
            Self::ListDialog(list_dialog) => list_dialog.route_event_to(target, event),
            Self::CommandPalette(command_palette) => command_palette.route_event_to(target, event),
            Self::ColorDialog(color_dialog) => color_dialog.route_event_to(target, event),
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.route_event_to(target, event)
            }
            Self::FileDialog(file_dialog) => file_dialog.route_event_to(target, event),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.route_event_to(target, event)
            }
            Self::Scroller(scroller) => scroller.route_event_to(target, event),
            Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => EventResult::ignored(),
            Self::History(history) => history.route_event_to(target, event),
            Self::BrowseInputLine(input_line) => input_line.route_event_to(target, event),
            Self::FilterInput(input_line) => input_line.route_event_to(target, event),
            Self::BrowseButton(button) => button.route_event_to(target, event),
            Self::DropDown(drop_down) => drop_down.route_event_to(target, event),
            Self::IntegerInput(integer_input) => integer_input.route_event_to(target, event),
            Self::InputLine(input_line) => input_line.route_event_to(target, event),
            Self::ModalInputLine(input_line) => input_line.route_event_to(target, event),
            Self::ListBox(list_box) => list_box.route_event_to(target, event),
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.route_event_to(target, event)
            }
            Self::TreeView(outline) => outline.route_event_to(target, event),
            Self::CommandRadioButtons(radio_buttons) => radio_buttons.route_event_to(target, event),
            Self::CommandCheckBoxes(check_boxes) => check_boxes.route_event_to(target, event),
            Self::CommandIcon(icon) => icon.route_event_to(target, event),
            Self::RadioButtons(radio_buttons) => radio_buttons.route_event_to(target, event),
            Self::CheckBoxes(check_boxes) => check_boxes.route_event_to(target, event),
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.route_event_to(target, event)
            }
            Self::Button(button) => button.route_event_to(target, event),
        }
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        match self {
            Self::Window(window) => window.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::Dialog(dialog) => dialog.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::TimedDialog(dialog) => {
                dialog.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::Tab(tab) => tab.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::BorderBox(border_box) => {
                border_box.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ScrollArea(scroll_area) => {
                scroll_area.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::Editor(editor) => editor.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::FileEditor(file_editor) => {
                file_editor.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::EditWindow(edit_window) => {
                edit_window.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ListDialog(list_dialog) => {
                list_dialog.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::CommandPalette(command_palette) => {
                command_palette.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ColorDialog(color_dialog) => {
                color_dialog.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::Scroller(scroller) => {
                scroller.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_) => EventResult::ignored(),
            Self::Label(label) => label.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::History(history) => {
                history.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::BrowseInputLine(input_line) => {
                input_line.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::FilterInput(input_line) => {
                input_line.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::BrowseButton(button) => {
                button.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::DropDown(drop_down) => {
                drop_down.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => EventResult::ignored(),
            Self::IntegerInput(integer_input) => {
                integer_input.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::InputLine(input_line) => {
                input_line.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ModalInputLine(input_line) => {
                input_line.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ListBox(list_box) => {
                list_box.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::TreeView(outline) => {
                outline.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::CommandIcon(icon) => {
                icon.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::RadioButtons(radio_buttons) => {
                radio_buttons.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::CheckBoxes(check_boxes) => {
                check_boxes.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::Button(button) => button.route_mouse_event_to(target, mouse, parent_origin, clip),
        }
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.hit_test(point, parent_origin, clip),
            Self::Dialog(dialog) => dialog.hit_test(point, parent_origin, clip),
            Self::TimedDialog(dialog) => dialog.hit_test(point, parent_origin, clip),
            Self::Tab(tab) => tab.hit_test(point, parent_origin, clip),
            Self::BorderBox(border_box) => border_box.hit_test(point, parent_origin, clip),
            Self::ScrollArea(scroll_area) => scroll_area.hit_test(point, parent_origin, clip),
            Self::Editor(editor) => editor.hit_test(point, parent_origin, clip),
            Self::FileEditor(file_editor) => file_editor.hit_test(point, parent_origin, clip),
            Self::EditWindow(edit_window) => edit_window.hit_test(point, parent_origin, clip),
            Self::ListDialog(list_dialog) => list_dialog.hit_test(point, parent_origin, clip),
            Self::CommandPalette(command_palette) => {
                command_palette.hit_test(point, parent_origin, clip)
            }
            Self::ColorDialog(color_dialog) => color_dialog.hit_test(point, parent_origin, clip),
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.hit_test(point, parent_origin, clip)
            }
            Self::FileDialog(file_dialog) => file_dialog.hit_test(point, parent_origin, clip),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.hit_test(point, parent_origin, clip)
            }
            Self::Scroller(scroller) => scroller.hit_test(point, parent_origin, clip),
            Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_) => None,
            Self::Label(label) => label.hit_test(point, parent_origin, clip),
            Self::History(history) => history.hit_test(point, parent_origin, clip),
            Self::BrowseInputLine(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::FilterInput(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::BrowseButton(button) => button.hit_test(point, parent_origin, clip),
            Self::DropDown(drop_down) => drop_down.hit_test(point, parent_origin, clip),
            Self::ProgressBar(progress_bar) => progress_bar.hit_test(point, parent_origin, clip),
            Self::Gauge(_) => None,
            Self::PercentGauge(_) => None,
            Self::BarGauge(_) => None,
            Self::ArrowGauge(_) => None,
            Self::SpinnerGauge(_) => None,
            Self::IntegerInput(integer_input) => integer_input.hit_test(point, parent_origin, clip),
            Self::InputLine(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::ModalInputLine(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::ListBox(list_box) => list_box.hit_test(point, parent_origin, clip),
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.hit_test(point, parent_origin, clip)
            }
            Self::TreeView(outline) => outline.hit_test(point, parent_origin, clip),
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.hit_test(point, parent_origin, clip)
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.hit_test(point, parent_origin, clip)
            }
            Self::CommandIcon(icon) => icon.hit_test(point, parent_origin, clip),
            Self::RadioButtons(radio_buttons) => radio_buttons.hit_test(point, parent_origin, clip),
            Self::CheckBoxes(check_boxes) => check_boxes.hit_test(point, parent_origin, clip),
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.hit_test(point, parent_origin, clip)
            }
            Self::Button(button) => button.hit_test(point, parent_origin, clip),
        }
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.focus_target_at(point, parent_origin, clip),
            Self::Dialog(dialog) => dialog.focus_target_at(point, parent_origin, clip),
            Self::TimedDialog(dialog) => dialog.focus_target_at(point, parent_origin, clip),
            Self::Tab(tab) => tab.focus_target_at(point, parent_origin, clip),
            Self::BorderBox(border_box) => border_box.focus_target_at(point, parent_origin, clip),
            Self::ScrollArea(scroll_area) => {
                scroll_area.focus_target_at(point, parent_origin, clip)
            }
            Self::Editor(editor) => editor.hit_test(point, parent_origin, clip),
            Self::FileEditor(file_editor) => file_editor.hit_test(point, parent_origin, clip),
            Self::EditWindow(edit_window) => {
                edit_window.focus_target_at(point, parent_origin, clip)
            }
            Self::ListDialog(list_dialog) => {
                list_dialog.focus_target_at(point, parent_origin, clip)
            }
            Self::CommandPalette(command_palette) => {
                command_palette.focus_target_at(point, parent_origin, clip)
            }
            Self::ColorDialog(color_dialog) => {
                color_dialog.focus_target_at(point, parent_origin, clip)
            }
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.focus_target_at(point, parent_origin, clip)
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.focus_target_at(point, parent_origin, clip)
            }
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.focus_target_at(point, parent_origin, clip)
            }
            Self::Scroller(scroller) => scroller.hit_test(point, parent_origin, clip),
            Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => None,
            Self::History(history) => history.focus_target_at(point, parent_origin, clip),
            Self::DropDown(drop_down) => drop_down.focus_target_at(point, parent_origin, clip),
            Self::IntegerInput(integer_input) => {
                integer_input.focus_target_at(point, parent_origin, clip)
            }
            Self::InputLine(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::BrowseInputLine(input_line) => {
                input_line.focus_target_at(point, parent_origin, clip)
            }
            Self::FilterInput(input_line) => input_line.focus_target_at(point, parent_origin, clip),
            Self::ModalInputLine(input_line) => {
                input_line.focus_target_at(point, parent_origin, clip)
            }
            Self::ListBox(list_box) => list_box.hit_test(point, parent_origin, clip),
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.focus_target_at(point, parent_origin, clip)
            }
            Self::TreeView(outline) => outline.hit_test(point, parent_origin, clip),
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.focus_target_at(point, parent_origin, clip)
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.focus_target_at(point, parent_origin, clip)
            }
            Self::CommandIcon(icon) => icon.focus_target_at(point, parent_origin, clip),
            Self::RadioButtons(radio_buttons) => radio_buttons.hit_test(point, parent_origin, clip),
            Self::CheckBoxes(check_boxes) => check_boxes.hit_test(point, parent_origin, clip),
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.hit_test(point, parent_origin, clip)
            }
            Self::BrowseButton(button) => button.hit_test(point, parent_origin, clip),
            Self::Button(button) => button.hit_test(point, parent_origin, clip),
        }
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        match self {
            Self::Window(window) => window.cancel_pointer_interaction(target),
            Self::Dialog(dialog) => dialog.cancel_pointer_interaction(target),
            Self::TimedDialog(dialog) => dialog.cancel_pointer_interaction(target),
            Self::Tab(_) | Self::Editor(_) | Self::FileEditor(_) => false,
            Self::BorderBox(border_box) => border_box.cancel_pointer_interaction(target),
            Self::ScrollArea(_) => false,
            Self::EditWindow(edit_window) => edit_window.cancel_pointer_interaction(target),
            Self::ListDialog(list_dialog) => list_dialog.cancel_pointer_interaction(target),
            Self::CommandPalette(command_palette) => {
                command_palette.cancel_pointer_interaction(target)
            }
            Self::ColorDialog(color_dialog) => color_dialog.cancel_pointer_interaction(target),
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.cancel_pointer_interaction(target)
            }
            Self::FileDialog(file_dialog) => file_dialog.cancel_pointer_interaction(target),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.cancel_pointer_interaction(target)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_) => false,
            Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => false,
            Self::DropDown(drop_down) => drop_down.cancel_pointer_interaction(target),
            Self::IntegerInput(_) => false,
            Self::InputLine(_) => false,
            Self::BrowseInputLine(_) => false,
            Self::FilterInput(_) => false,
            Self::ModalInputLine(_) => false,
            Self::ListBox(list_box) => list_box.cancel_pointer_interaction(target),
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.cancel_pointer_interaction(target)
            }
            Self::TreeView(outline) => outline.cancel_pointer_interaction(target),
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.cancel_pointer_interaction(target)
            }
            Self::CommandCheckBoxes(check_boxes) => check_boxes.cancel_pointer_interaction(target),
            Self::CommandIcon(icon) => icon.cancel_pointer_interaction(target),
            Self::RadioButtons(radio_buttons) => radio_buttons.cancel_pointer_interaction(target),
            Self::CheckBoxes(check_boxes) => check_boxes.cancel_pointer_interaction(target),
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.cancel_pointer_interaction(target)
            }
            Self::BrowseButton(button) => button.cancel_pointer_interaction(target),
            Self::Button(button) => button.cancel_pointer_interaction(target),
        }
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.first_focusable(),
            Self::Dialog(dialog) => dialog.first_focusable(),
            Self::TimedDialog(dialog) => dialog.first_focusable(),
            Self::Tab(tab) => tab.first_focusable(),
            Self::BorderBox(border_box) => border_box.first_focusable(),
            Self::ScrollArea(scroll_area) => scroll_area.first_focusable(),
            Self::Editor(editor) => Some(editor.id()),
            Self::FileEditor(file_editor) => Some(file_editor.id()),
            Self::EditWindow(edit_window) => edit_window.first_focusable(),
            Self::ListDialog(list_dialog) => list_dialog.first_focusable(),
            Self::CommandPalette(command_palette) => command_palette.first_focusable(),
            Self::ColorDialog(color_dialog) => color_dialog.first_focusable(),
            Self::SpecialCharDialog(special_char_dialog) => special_char_dialog.first_focusable(),
            Self::FileDialog(file_dialog) => file_dialog.first_focusable(),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.first_focusable()
            }
            Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => None,
            Self::DropDown(drop_down) => Some(drop_down.id()),
            Self::Scroller(scroller) => Some(scroller.id()),
            Self::IntegerInput(integer_input) => Some(integer_input.id()),
            Self::InputLine(input_line) => Some(input_line.id()),
            Self::BrowseInputLine(input_line) => Some(input_line.id()),
            Self::FilterInput(input_line) => Some(input_line.id()),
            Self::ModalInputLine(input_line) => Some(input_line.id()),
            Self::ListBox(list_box) => list_box.is_focusable().then_some(list_box.id()),
            Self::EditableListBox(editable_list_box) => editable_list_box
                .is_focusable()
                .then_some(editable_list_box.id()),
            Self::TreeView(outline) => outline.is_focusable().then_some(outline.id()),
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.is_focusable().then_some(radio_buttons.id())
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.is_focusable().then_some(check_boxes.id())
            }
            Self::CommandIcon(_) => None,
            Self::RadioButtons(radio_buttons) => {
                radio_buttons.is_focusable().then_some(radio_buttons.id())
            }
            Self::CheckBoxes(check_boxes) => check_boxes.is_focusable().then_some(check_boxes.id()),
            Self::MultiCheckBoxes(multi_check_boxes) => multi_check_boxes
                .is_focusable()
                .then_some(multi_check_boxes.id()),
            Self::BrowseButton(button) => Some(button.id()),
            Self::Button(button) => Some(button.id()),
        }
    }

    pub(super) fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.find_button_by_role(role),
            Self::Dialog(dialog) => dialog.find_button_by_role(role),
            Self::TimedDialog(dialog) => dialog.find_button_by_role(role),
            Self::Tab(_) | Self::Editor(_) | Self::FileEditor(_) => None,
            Self::BorderBox(border_box) => border_box.find_button_by_role(role),
            Self::ScrollArea(scroll_area) => scroll_area.find_button_by_role(role),
            Self::EditWindow(edit_window) => edit_window.find_button_by_role(role),
            Self::ListDialog(list_dialog) => list_dialog.find_button_by_role(role),
            Self::CommandPalette(command_palette) => command_palette.find_button_by_role(role),
            Self::ColorDialog(color_dialog) => color_dialog.find_button_by_role(role),
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.find_button_by_role(role)
            }
            Self::FileDialog(file_dialog) => file_dialog.find_button_by_role(role),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.find_button_by_role(role)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => None,
            Self::Button(button) => (button.role() == role).then_some(button.id()),
        }
    }

    pub(super) fn button_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.button_hotkey_target(key),
            Self::Dialog(dialog) => dialog.button_hotkey_target(key),
            Self::TimedDialog(dialog) => dialog.button_hotkey_target(key),
            Self::Tab(tab) => tab.button_hotkey_target(key),
            Self::BorderBox(border_box) => border_box.button_hotkey_target(key),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.button_hotkey_target(key)),
            Self::ListDialog(list_dialog) => list_dialog.button_hotkey_target(key),
            Self::CommandPalette(command_palette) => command_palette.button_hotkey_target(key),
            Self::ColorDialog(color_dialog) => color_dialog.button_hotkey_target(key),
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.button_hotkey_target(key)
            }
            Self::BrowseButton(button) => button.matches_mnemonic(key).then_some(button.id()),
            Self::Button(button) => button.matches_mnemonic(key).then_some(button.id()),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::FileDialog(_)
            | Self::ChangeDirectoryDialog(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => None,
        }
    }

    pub(super) fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        match self {
            Self::Window(window) => window.command_for(target),
            Self::Dialog(dialog) => dialog.command_for(target),
            Self::TimedDialog(dialog) => dialog.command_for(target),
            Self::Tab(tab) => tab.command_for(target),
            Self::BorderBox(border_box) => border_box.command_for(target),
            Self::ScrollArea(scroll_area) => scroll_area.command_for(target),
            Self::Editor(_) => None,
            Self::FileEditor(_) => None,
            Self::EditWindow(edit_window) => edit_window.command_for(target),
            Self::ListDialog(list_dialog) => list_dialog.command_for(target),
            Self::CommandPalette(command_palette) => command_palette.command_for(target),
            Self::ColorDialog(color_dialog) => color_dialog.command_for(target),
            Self::SpecialCharDialog(special_char_dialog) => special_char_dialog.command_for(target),
            Self::FileDialog(file_dialog) => file_dialog.command_for(target),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.command_for(target)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => None,
            Self::CommandIcon(icon) => (icon.id() == target).then_some(icon.command()),
            Self::BrowseButton(button) => (button.id() == target).then_some(button.command()),
            Self::Button(button) => (button.id() == target).then_some(button.command()),
        }
    }

    pub(super) fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        match self {
            Self::Window(window) => window.role_for(target),
            Self::Dialog(dialog) => dialog.role_for(target),
            Self::TimedDialog(dialog) => dialog.role_for(target),
            Self::Tab(_) | Self::Editor(_) | Self::FileEditor(_) => None,
            Self::BorderBox(border_box) => border_box.role_for(target),
            Self::ScrollArea(scroll_area) => scroll_area.role_for(target),
            Self::EditWindow(edit_window) => edit_window.role_for(target),
            Self::ListDialog(list_dialog) => list_dialog.role_for(target),
            Self::CommandPalette(command_palette) => command_palette.role_for(target),
            Self::ColorDialog(color_dialog) => color_dialog.role_for(target),
            Self::SpecialCharDialog(special_char_dialog) => special_char_dialog.role_for(target),
            Self::FileDialog(file_dialog) => file_dialog.role_for(target),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.role_for(target)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => None,
            Self::Button(button) => (button.id() == target).then_some(button.role()),
        }
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.first_invalid(),
            Self::Dialog(dialog) => dialog.first_invalid(),
            Self::TimedDialog(dialog) => dialog.first_invalid(),
            Self::Tab(tab) => tab.first_invalid(),
            Self::BorderBox(border_box) => border_box.first_invalid(),
            Self::ScrollArea(scroll_area) => scroll_area.first_invalid(),
            Self::Editor(_) => None,
            Self::FileEditor(_) => None,
            Self::EditWindow(edit_window) => edit_window.first_invalid(),
            Self::ListDialog(_) => None,
            Self::CommandPalette(_) => None,
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::FileDialog(file_dialog) => file_dialog.first_invalid(),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.first_invalid()
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::RadioButtons(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => None,
            Self::IntegerInput(integer_input) => integer_input.first_invalid(),
            Self::InputLine(input_line) => input_line.first_invalid(),
            Self::BrowseInputLine(input_line) => input_line.first_invalid(),
            Self::FilterInput(input_line) => input_line.first_invalid(),
            Self::ModalInputLine(input_line) => input_line.first_invalid(),
        }
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        match self {
            Self::Window(window) => window.feedback_for(target),
            Self::Dialog(dialog) => dialog.feedback_for(target),
            Self::TimedDialog(dialog) => dialog.feedback_for(target),
            Self::Tab(tab) => tab.feedback_for(target),
            Self::BorderBox(border_box) => border_box.feedback_for(target),
            Self::ScrollArea(scroll_area) => scroll_area.feedback_for(target),
            Self::Editor(_) => None,
            Self::FileEditor(_) => None,
            Self::EditWindow(edit_window) => edit_window.feedback_for(target),
            Self::ListDialog(_) => None,
            Self::CommandPalette(command_palette) => command_palette.feedback_for(target),
            Self::ColorDialog(color_dialog) => color_dialog.feedback_for(target),
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.feedback_for(target)
            }
            Self::FileDialog(file_dialog) => file_dialog.feedback_for(target),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.feedback_for(target)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => None,
            Self::IntegerInput(integer_input) => integer_input.feedback_for(target),
            Self::InputLine(input_line) => input_line.feedback_for(target),
            Self::BrowseInputLine(input_line) => input_line.feedback_for(target),
            Self::FilterInput(input_line) => input_line.feedback_for(target),
            Self::ModalInputLine(input_line) => input_line.feedback_for(target),
            Self::ListBox(_) => None,
            Self::EditableListBox(editable_list_box) => editable_list_box.feedback_for(target),
            Self::TreeView(_) => None,
        }
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        match self {
            Self::Window(window) => window.help_ctx_for(target),
            Self::Dialog(dialog) => dialog.help_ctx_for(target),
            Self::TimedDialog(dialog) => dialog.help_ctx_for(target),
            Self::Tab(tab) => tab.help_ctx_for(target),
            Self::BorderBox(border_box) => border_box.help_ctx_for(target),
            Self::ScrollArea(scroll_area) => scroll_area.help_ctx_for(target),
            Self::Editor(editor) => (editor.id() == target).then_some(editor.help_ctx()),
            Self::FileEditor(file_editor) => {
                (file_editor.id() == target).then_some(file_editor.help_ctx())
            }
            Self::EditWindow(edit_window) => edit_window.help_ctx_for(target),
            Self::ListDialog(list_dialog) => list_dialog.help_ctx_for(target),
            Self::CommandPalette(command_palette) => command_palette.help_ctx_for(target),
            Self::ColorDialog(color_dialog) => color_dialog.help_ctx_for(target),
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.help_ctx_for(target)
            }
            Self::FileDialog(file_dialog) => file_dialog.help_ctx_for(target),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.help_ctx_for(target)
            }
            Self::Scroller(scroller) => (scroller.id() == target).then_some(scroller.help_ctx()),
            Self::StaticText(text) => (text.id() == target).then_some(text.help_ctx()),
            Self::ParamText(text) => (text.id() == target).then_some(text.help_ctx()),
            Self::TimedDialogText(text) => (text.id() == target).then_some(text.help_ctx()),
            Self::ColoredText(text) => (text.id() == target).then_some(text.help_ctx()),
            Self::FileInfoPane(pane) => (pane.id() == target).then_some(pane.help_ctx()),
            Self::StatusText(text) => (text.id() == target).then_some(text.help_ctx()),
            Self::ClockView(clock) => (clock.id() == target).then_some(clock.help_ctx()),
            Self::Label(label) => (label.id() == target).then_some(label.help_ctx()),
            Self::History(history) => (history.id() == target).then_some(history.help_ctx()),
            Self::BrowseInputLine(input_line) => {
                (input_line.id() == target).then_some(input_line.help_ctx())
            }
            Self::FilterInput(input_line) => {
                (input_line.id() == target).then_some(input_line.help_ctx())
            }
            Self::BrowseButton(button) => (button.id() == target).then_some(button.help_ctx()),
            Self::DropDown(drop_down) => (drop_down.id() == target).then_some(drop_down.help_ctx()),
            Self::ProgressBar(progress_bar) => {
                (progress_bar.id() == target).then_some(progress_bar.help_ctx())
            }
            Self::Gauge(gauge) => (gauge.id() == target).then_some(gauge.help_ctx()),
            Self::PercentGauge(gauge) => (gauge.id() == target).then_some(gauge.help_ctx()),
            Self::BarGauge(gauge) => (gauge.id() == target).then_some(gauge.help_ctx()),
            Self::ArrowGauge(gauge) => (gauge.id() == target).then_some(gauge.help_ctx()),
            Self::SpinnerGauge(gauge) => (gauge.id() == target).then_some(gauge.help_ctx()),
            Self::IntegerInput(integer_input) => {
                (integer_input.id() == target).then_some(integer_input.help_ctx())
            }
            Self::InputLine(input_line) => {
                (input_line.id() == target).then_some(input_line.help_ctx())
            }
            Self::ModalInputLine(input_line) => {
                (input_line.id() == target).then_some(input_line.help_ctx())
            }
            Self::ListBox(list_box) => (list_box.id() == target).then_some(list_box.help_ctx()),
            Self::EditableListBox(editable_list_box) => {
                (editable_list_box.id() == target).then_some(editable_list_box.help_ctx())
            }
            Self::TreeView(outline) => (outline.id() == target).then_some(outline.help_ctx()),
            Self::CommandRadioButtons(radio_buttons) => {
                (radio_buttons.id() == target).then_some(radio_buttons.help_ctx())
            }
            Self::CommandCheckBoxes(check_boxes) => {
                (check_boxes.id() == target).then_some(check_boxes.help_ctx())
            }
            Self::CommandIcon(icon) => (icon.id() == target).then_some(icon.help_ctx()),
            Self::RadioButtons(radio_buttons) => {
                (radio_buttons.id() == target).then_some(radio_buttons.help_ctx())
            }
            Self::CheckBoxes(check_boxes) => {
                (check_boxes.id() == target).then_some(check_boxes.help_ctx())
            }
            Self::MultiCheckBoxes(multi_check_boxes) => {
                (multi_check_boxes.id() == target).then_some(multi_check_boxes.help_ctx())
            }
            Self::Button(button) => (button.id() == target).then_some(button.help_ctx()),
        }
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        match self {
            Self::Window(window) => window.text_cursor_position(parent_origin, clip, focused),
            Self::Dialog(dialog) => dialog.text_cursor_position(parent_origin, clip, focused),
            Self::TimedDialog(dialog) => dialog.text_cursor_position(parent_origin, clip, focused),
            Self::Tab(tab) => tab.text_cursor_position(parent_origin, clip, focused),
            Self::BorderBox(border_box) => {
                border_box.text_cursor_position(parent_origin, clip, focused)
            }
            Self::ScrollArea(scroll_area) => {
                scroll_area.text_cursor_position(parent_origin, clip, focused)
            }
            Self::Editor(editor) => editor.text_cursor_position(parent_origin, clip, focused),
            Self::FileEditor(file_editor) => {
                file_editor.text_cursor_position(parent_origin, clip, focused)
            }
            Self::EditWindow(edit_window) => {
                edit_window.text_cursor_position(parent_origin, clip, focused)
            }
            Self::ListDialog(list_dialog) => {
                list_dialog.text_cursor_position(parent_origin, clip, focused)
            }
            Self::CommandPalette(command_palette) => {
                command_palette.text_cursor_position(parent_origin, clip, focused)
            }
            Self::ColorDialog(color_dialog) => {
                color_dialog.text_cursor_position(parent_origin, clip, focused)
            }
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.text_cursor_position(parent_origin, clip, focused)
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.text_cursor_position(parent_origin, clip, focused)
            }
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.text_cursor_position(parent_origin, clip, focused)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::ListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_) => None,
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.text_cursor_position(parent_origin, clip, focused)
            }
            Self::IntegerInput(integer_input) => {
                integer_input.text_cursor_position(parent_origin, clip, focused)
            }
            Self::InputLine(input_line) => {
                input_line.text_cursor_position(parent_origin, clip, focused)
            }
            Self::BrowseInputLine(input_line) => {
                input_line.text_cursor_position(parent_origin, clip, focused)
            }
            Self::FilterInput(input_line) => {
                input_line.text_cursor_position(parent_origin, clip, focused)
            }
            Self::ModalInputLine(input_line) => {
                input_line.text_cursor_position(parent_origin, clip, focused)
            }
        }
    }

    pub(super) fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.label_hotkey_target(key),
            Self::Dialog(dialog) => dialog.label_hotkey_target(key),
            Self::TimedDialog(dialog) => dialog.label_hotkey_target(key),
            Self::Tab(tab) => tab.label_hotkey_target(key),
            Self::BorderBox(border_box) => border_box.label_hotkey_target(key),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.label_hotkey_target(key)),
            Self::Editor(_) | Self::FileEditor(_) => None,
            Self::EditWindow(edit_window) => edit_window.label_hotkey_target(key),
            Self::ListDialog(list_dialog) => list_dialog.label_hotkey_target(key),
            Self::CommandPalette(_) => None,
            Self::ColorDialog(_) => None,
            Self::FileDialog(file_dialog) => file_dialog.label_hotkey_target(key),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.label_hotkey_target(key)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => None,
            Self::Label(label) => label.matches_mnemonic(key),
            Self::History(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::BrowseInputLine(_) => None,
            Self::FilterInput(_) => None,
            Self::BrowseButton(_) => None,
            Self::DropDown(_) => None,
            Self::IntegerInput(_) => None,
            Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_) => None,
        }
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        match self {
            Self::Window(window) => window.route_command_to(target, command, clipboard),
            Self::Dialog(dialog) => dialog.route_command_to(target, command, clipboard),
            Self::TimedDialog(dialog) => dialog.route_command_to(target, command, clipboard),
            Self::Tab(tab) => tab.route_command_to(target, command, clipboard),
            Self::BorderBox(border_box) => border_box.route_command_to(target, command, clipboard),
            Self::ScrollArea(scroll_area) => {
                scroll_area.route_command_to(target, command, clipboard)
            }
            Self::Editor(editor) => {
                if editor.id() == target {
                    editor.handle_command(command, clipboard)
                } else {
                    EventResult::ignored()
                }
            }
            Self::FileEditor(file_editor) => {
                if file_editor.id() == target {
                    file_editor.handle_command(command, clipboard)
                } else {
                    EventResult::ignored()
                }
            }
            Self::EditWindow(edit_window) => {
                edit_window.route_command_to(target, command, clipboard)
            }
            Self::ListDialog(list_dialog) => {
                list_dialog.route_command_to(target, command, clipboard)
            }
            Self::CommandPalette(command_palette) => {
                command_palette.route_command_to(target, command, clipboard)
            }
            Self::ColorDialog(color_dialog) => {
                color_dialog.route_command_to(target, command, clipboard)
            }
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.route_command_to(target, command, clipboard)
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.route_command_to(target, command, clipboard)
            }
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.route_command_to(target, command, clipboard)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => EventResult::ignored(),
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.route_command_to(target, command, clipboard)
            }
            Self::Button(_) => EventResult::ignored(),
        }
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        match self {
            Self::Window(window) => {
                window.command_enabled_for(target, command, clipboard_available)
            }
            Self::Dialog(dialog) => {
                dialog.command_enabled_for(target, command, clipboard_available)
            }
            Self::TimedDialog(dialog) => {
                dialog.command_enabled_for(target, command, clipboard_available)
            }
            Self::Tab(tab) => tab.command_enabled_for(target, command, clipboard_available),
            Self::BorderBox(border_box) => {
                border_box.command_enabled_for(target, command, clipboard_available)
            }
            Self::ScrollArea(scroll_area) => {
                scroll_area.command_enabled_for(target, command, clipboard_available)
            }
            Self::Editor(editor) => (editor.id() == target && is_editor_command(command))
                .then_some(editor.command_enabled_for(command, clipboard_available)),
            Self::FileEditor(file_editor) => (file_editor.id() == target
                && (is_editor_command(command) || is_file_editor_command(command)))
            .then_some(file_editor.command_enabled_for(command, clipboard_available)),
            Self::EditWindow(edit_window) => {
                edit_window.command_enabled_for(target, command, clipboard_available)
            }
            Self::ListDialog(list_dialog) => {
                list_dialog.command_enabled_for(target, command, clipboard_available)
            }
            Self::CommandPalette(command_palette) => {
                command_palette.command_enabled_for(target, command, clipboard_available)
            }
            Self::ColorDialog(color_dialog) => {
                color_dialog.command_enabled_for(target, command, clipboard_available)
            }
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.command_enabled_for(target, command, clipboard_available)
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.command_enabled_for(target, command, clipboard_available)
            }
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.command_enabled_for(target, command, clipboard_available)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => None,
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.command_enabled_for(target, command, clipboard_available)
            }
            Self::Button(_) => None,
        }
    }

    pub(super) fn as_scroller_mut(&mut self) -> Option<&mut Scroller> {
        match self {
            Self::Scroller(scroller) => Some(scroller),
            _ => None,
        }
    }

    pub(super) fn history_spec_for_linked_input(
        &self,
        linked_input: WidgetId,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<HistorySpec> {
        match self {
            Self::Window(window) => {
                let origin = window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    window.bounds.size.width.saturating_sub(2),
                    window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                window.children.iter().find_map(|child| {
                    child.history_spec_for_linked_input(linked_input, origin, child_clip)
                })
            }
            Self::Dialog(dialog) => {
                let origin = dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                dialog.window.children.iter().find_map(|child| {
                    child.history_spec_for_linked_input(linked_input, origin, child_clip)
                })
            }
            Self::TimedDialog(dialog) => {
                let origin = dialog
                    .dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                dialog.dialog.window.children.iter().find_map(|child| {
                    child.history_spec_for_linked_input(linked_input, origin, child_clip)
                })
            }
            Self::Tab(tab) => {
                let (origin, child_clip) = tab.child_origin_and_clip(parent_origin, clip)?;
                tab.active_page_ref()?.children.iter().find_map(|child| {
                    child.history_spec_for_linked_input(linked_input, origin, child_clip)
                })
            }
            Self::BorderBox(border_box) => {
                let (origin, child_clip) = border_box.child_origin_and_clip(parent_origin, clip)?;
                border_box.children.iter().find_map(|child| {
                    child.history_spec_for_linked_input(linked_input, origin, child_clip)
                })
            }
            Self::ScrollArea(scroll_area) => {
                let (origin, child_clip) =
                    scroll_area.child_origin_and_clip(parent_origin, clip)?;
                scroll_area.children.iter().find_map(|child| {
                    child.history_spec_for_linked_input(linked_input, origin, child_clip)
                })
            }
            Self::ListDialog(_) => None,
            Self::CommandPalette(_) => None,
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::FileDialog(file_dialog)
                if file_dialog.file_history.linked_to() == linked_input =>
            {
                let content_origin = file_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                let absolute_bounds = file_dialog
                    .file_history
                    .bounds()
                    .translate(content_origin.x, content_origin.y);
                absolute_bounds.intersect(clip).map(|_| HistorySpec {
                    widget_id: file_dialog.file_history.id(),
                    linked_input,
                    history_id: file_dialog.file_history.history_id(),
                    help_ctx: file_dialog.file_history.help_ctx(),
                })
            }
            Self::ChangeDirectoryDialog(change_directory_dialog)
                if change_directory_dialog.dir_history.linked_to() == linked_input =>
            {
                let content_origin = change_directory_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                let absolute_bounds = change_directory_dialog
                    .dir_history
                    .bounds()
                    .translate(content_origin.x, content_origin.y);
                absolute_bounds.intersect(clip).map(|_| HistorySpec {
                    widget_id: change_directory_dialog.dir_history.id(),
                    linked_input,
                    history_id: change_directory_dialog.dir_history.history_id(),
                    help_ctx: change_directory_dialog.dir_history.help_ctx(),
                })
            }
            Self::FileDialog(_) => None,
            Self::ChangeDirectoryDialog(_) => None,
            Self::History(history) if history.linked_to() == linked_input => {
                let absolute_bounds = history.bounds().translate(parent_origin.x, parent_origin.y);
                absolute_bounds.intersect(clip).map(|_| HistorySpec {
                    widget_id: history.id(),
                    linked_input,
                    history_id: history.history_id(),
                    help_ctx: history.help_ctx(),
                })
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::IntegerInput(_)
            | Self::History(_) => None,
        }
    }

    pub(super) fn collect_history_specs(
        &self,
        specs: &mut Vec<HistorySpec>,
        parent_origin: Point,
        clip: Rect,
    ) {
        match self {
            Self::Window(window) => {
                let origin = window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let Some(child_clip) = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    window.bounds.size.width.saturating_sub(2),
                    window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip) else {
                    return;
                };
                for child in &window.children {
                    child.collect_history_specs(specs, origin, child_clip);
                }
            }
            Self::Dialog(dialog) => {
                let origin = dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let Some(child_clip) = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip) else {
                    return;
                };
                for child in &dialog.window.children {
                    child.collect_history_specs(specs, origin, child_clip);
                }
            }
            Self::TimedDialog(dialog) => {
                let origin = dialog
                    .dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let Some(child_clip) = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip) else {
                    return;
                };
                for child in &dialog.dialog.window.children {
                    child.collect_history_specs(specs, origin, child_clip);
                }
            }
            Self::Tab(tab) => {
                let Some((origin, child_clip)) = tab.child_origin_and_clip(parent_origin, clip)
                else {
                    return;
                };
                if let Some(page) = tab.active_page_ref() {
                    for child in &page.children {
                        child.collect_history_specs(specs, origin, child_clip);
                    }
                }
            }
            Self::BorderBox(border_box) => {
                let Some((origin, child_clip)) =
                    border_box.child_origin_and_clip(parent_origin, clip)
                else {
                    return;
                };
                for child in &border_box.children {
                    child.collect_history_specs(specs, origin, child_clip);
                }
            }
            Self::ScrollArea(scroll_area) => {
                let Some((origin, child_clip)) =
                    scroll_area.child_origin_and_clip(parent_origin, clip)
                else {
                    return;
                };
                for child in &scroll_area.children {
                    child.collect_history_specs(specs, origin, child_clip);
                }
            }
            Self::ListDialog(_) => {}
            Self::CommandPalette(_) => {}
            Self::ColorDialog(_) => {}
            Self::SpecialCharDialog(_) => {}
            Self::FileDialog(file_dialog) => {
                let content_origin = file_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                let absolute_bounds = file_dialog
                    .file_history
                    .bounds()
                    .translate(content_origin.x, content_origin.y);
                if absolute_bounds.intersect(clip).is_some() {
                    specs.push(HistorySpec {
                        widget_id: file_dialog.file_history.id(),
                        linked_input: file_dialog.file_history.linked_to(),
                        history_id: file_dialog.file_history.history_id(),
                        help_ctx: file_dialog.file_history.help_ctx(),
                    });
                }
            }
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                let content_origin = change_directory_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                let absolute_bounds = change_directory_dialog
                    .dir_history
                    .bounds()
                    .translate(content_origin.x, content_origin.y);
                if absolute_bounds.intersect(clip).is_some() {
                    specs.push(HistorySpec {
                        widget_id: change_directory_dialog.dir_history.id(),
                        linked_input: change_directory_dialog.dir_history.linked_to(),
                        history_id: change_directory_dialog.dir_history.history_id(),
                        help_ctx: change_directory_dialog.dir_history.help_ctx(),
                    });
                }
            }
            Self::History(history) => {
                let absolute_bounds = history.bounds().translate(parent_origin.x, parent_origin.y);
                if absolute_bounds.intersect(clip).is_some() {
                    specs.push(HistorySpec {
                        widget_id: history.id(),
                        linked_input: history.linked_to(),
                        history_id: history.history_id(),
                        help_ctx: history.help_ctx(),
                    });
                }
            }
            Self::BrowseInputLine(input_line) => {
                let absolute_bounds = input_line
                    .bounds()
                    .translate(parent_origin.x, parent_origin.y);
                if absolute_bounds.intersect(clip).is_some() {
                    specs.push(HistorySpec {
                        widget_id: input_line.id(),
                        linked_input: input_line.id(),
                        history_id: input_line.history_id(),
                        help_ctx: input_line.help_ctx(),
                    });
                }
            }
            Self::FilterInput(_) => {}
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => {}
        }
    }

    pub(super) fn drop_down_popup_data(
        &self,
        target: WidgetId,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<DropDownPopupData> {
        match self {
            Self::Window(window) => {
                let origin = window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    window.bounds.size.width.saturating_sub(2),
                    window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                window
                    .children
                    .iter()
                    .find_map(|child| child.drop_down_popup_data(target, origin, child_clip))
            }
            Self::Dialog(dialog) => {
                let origin = dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                dialog
                    .window
                    .children
                    .iter()
                    .find_map(|child| child.drop_down_popup_data(target, origin, child_clip))
            }
            Self::TimedDialog(dialog) => {
                let origin = dialog
                    .dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                dialog
                    .dialog
                    .window
                    .children
                    .iter()
                    .find_map(|child| child.drop_down_popup_data(target, origin, child_clip))
            }
            Self::Tab(tab) => {
                let (origin, child_clip) = tab.child_origin_and_clip(parent_origin, clip)?;
                tab.active_page_ref()?
                    .children
                    .iter()
                    .find_map(|child| child.drop_down_popup_data(target, origin, child_clip))
            }
            Self::BorderBox(border_box) => {
                let (origin, child_clip) = border_box.child_origin_and_clip(parent_origin, clip)?;
                border_box
                    .children
                    .iter()
                    .find_map(|child| child.drop_down_popup_data(target, origin, child_clip))
            }
            Self::ScrollArea(scroll_area) => {
                let (origin, child_clip) =
                    scroll_area.child_origin_and_clip(parent_origin, clip)?;
                scroll_area
                    .children
                    .iter()
                    .find_map(|child| child.drop_down_popup_data(target, origin, child_clip))
            }
            Self::ListDialog(_) => None,
            Self::CommandPalette(_) => None,
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::FileDialog(_) => None,
            Self::ChangeDirectoryDialog(_) => None,
            Self::DropDown(drop_down) if drop_down.id() == target => drop_down
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip)
                .map(|bounds| DropDownPopupData {
                    widget_id: drop_down.id(),
                    bounds,
                    help_ctx: drop_down.help_ctx(),
                    items: drop_down.items().to_vec(),
                    selected: drop_down.selected_index(),
                }),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_)
            | Self::DropDown(_) => None,
        }
    }

    pub(super) fn input_line_bounds_for(
        &self,
        target: WidgetId,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<Rect> {
        match self {
            Self::Window(window) => {
                let origin = window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    window.bounds.size.width.saturating_sub(2),
                    window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                window
                    .children
                    .iter()
                    .find_map(|child| child.input_line_bounds_for(target, origin, child_clip))
            }
            Self::Dialog(dialog) => {
                let origin = dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                dialog
                    .window
                    .children
                    .iter()
                    .find_map(|child| child.input_line_bounds_for(target, origin, child_clip))
            }
            Self::TimedDialog(dialog) => {
                let origin = dialog
                    .dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                dialog
                    .dialog
                    .window
                    .children
                    .iter()
                    .find_map(|child| child.input_line_bounds_for(target, origin, child_clip))
            }
            Self::Tab(tab) => {
                let (origin, child_clip) = tab.child_origin_and_clip(parent_origin, clip)?;
                tab.active_page_ref()?
                    .children
                    .iter()
                    .find_map(|child| child.input_line_bounds_for(target, origin, child_clip))
            }
            Self::BorderBox(border_box) => {
                let (origin, child_clip) = border_box.child_origin_and_clip(parent_origin, clip)?;
                border_box
                    .children
                    .iter()
                    .find_map(|child| child.input_line_bounds_for(target, origin, child_clip))
            }
            Self::ScrollArea(scroll_area) => {
                let (origin, child_clip) =
                    scroll_area.child_origin_and_clip(parent_origin, clip)?;
                scroll_area
                    .children
                    .iter()
                    .find_map(|child| child.input_line_bounds_for(target, origin, child_clip))
            }
            Self::ListDialog(_) => None,
            Self::CommandPalette(command_palette) if command_palette.filter.id() == target => {
                let content_origin = command_palette
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                command_palette
                    .filter
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::CommandPalette(_) => None,
            Self::ColorDialog(color_dialog) if color_dialog.fg_r.id() == target => {
                let content_origin = color_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                color_dialog
                    .fg_r
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::ColorDialog(color_dialog) if color_dialog.fg_g.id() == target => {
                let content_origin = color_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                color_dialog
                    .fg_g
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::ColorDialog(color_dialog) if color_dialog.fg_b.id() == target => {
                let content_origin = color_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                color_dialog
                    .fg_b
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::ColorDialog(color_dialog) if color_dialog.bg_r.id() == target => {
                let content_origin = color_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                color_dialog
                    .bg_r
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::ColorDialog(color_dialog) if color_dialog.bg_g.id() == target => {
                let content_origin = color_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                color_dialog
                    .bg_g
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::ColorDialog(color_dialog) if color_dialog.bg_b.id() == target => {
                let content_origin = color_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                color_dialog
                    .bg_b
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::FileDialog(file_dialog) if file_dialog.file_name.id() == target => {
                let content_origin = file_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                file_dialog
                    .file_name
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::FileDialog(_) => None,
            Self::ChangeDirectoryDialog(change_directory_dialog)
                if change_directory_dialog.dir_input.id() == target =>
            {
                let content_origin = change_directory_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                change_directory_dialog
                    .dir_input
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::ChangeDirectoryDialog(_) => None,
            Self::IntegerInput(integer_input) if integer_input.id() == target => integer_input
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::InputLine(input_line) if input_line.id() == target => input_line
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::BrowseInputLine(input_line) if input_line.id() == target => input_line
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::FilterInput(input_line) if input_line.id() == target => input_line
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::ModalInputLine(input_line) if input_line.id() == target => input_line
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::EditableListBox(editable_list_box) if editable_list_box.id() == target => {
                editable_list_box
                    .bounds()
                    .translate(parent_origin.x, parent_origin.y)
                    .intersect(clip)
            }
            Self::DropDown(drop_down) if drop_down.id() == target => drop_down
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::History(_) => None,
        }
    }

    pub(super) fn input_line_text_owned(&self, target: WidgetId) -> Option<String> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.input_line_text_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.input_line_text_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.input_line_text_owned(target)),
            Self::Tab(tab) => tab
                .pages
                .iter()
                .flat_map(|page| page.children.iter())
                .find_map(|child| child.input_line_text_owned(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.input_line_text_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.input_line_text_owned(target)),
            Self::ListDialog(list_dialog) if list_dialog.id() == target => {
                list_dialog.selected_text().map(str::to_string)
            }
            Self::ListDialog(_) => None,
            Self::CommandPalette(command_palette) if command_palette.filter.id() == target => {
                Some(command_palette.filter.text().to_string())
            }
            Self::CommandPalette(_) => None,
            Self::ColorDialog(color_dialog) if color_dialog.fg_r.id() == target => {
                Some(color_dialog.fg_r.text().to_string())
            }
            Self::ColorDialog(color_dialog) if color_dialog.fg_g.id() == target => {
                Some(color_dialog.fg_g.text().to_string())
            }
            Self::ColorDialog(color_dialog) if color_dialog.fg_b.id() == target => {
                Some(color_dialog.fg_b.text().to_string())
            }
            Self::ColorDialog(color_dialog) if color_dialog.bg_r.id() == target => {
                Some(color_dialog.bg_r.text().to_string())
            }
            Self::ColorDialog(color_dialog) if color_dialog.bg_g.id() == target => {
                Some(color_dialog.bg_g.text().to_string())
            }
            Self::ColorDialog(color_dialog) if color_dialog.bg_b.id() == target => {
                Some(color_dialog.bg_b.text().to_string())
            }
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::FileDialog(file_dialog) if file_dialog.file_name.id() == target => {
                Some(file_dialog.file_name.text().to_string())
            }
            Self::FileDialog(_) => None,
            Self::ChangeDirectoryDialog(change_directory_dialog)
                if change_directory_dialog.dir_input.id() == target =>
            {
                Some(change_directory_dialog.dir_input.text().to_string())
            }
            Self::ChangeDirectoryDialog(_) => None,
            Self::IntegerInput(integer_input) if integer_input.id() == target => {
                Some(integer_input.text().to_string())
            }
            Self::InputLine(input_line) if input_line.id() == target => {
                Some(input_line.text().to_string())
            }
            Self::BrowseInputLine(input_line) if input_line.id() == target => {
                Some(input_line.text().to_string())
            }
            Self::FilterInput(input_line) if input_line.id() == target => {
                Some(input_line.text().to_string())
            }
            Self::ModalInputLine(input_line) if input_line.id() == target => {
                Some(input_line.text().to_string())
            }
            Self::EditableListBox(editable_list_box) if editable_list_box.id() == target => {
                editable_list_box.selected_text().map(str::to_string)
            }
            Self::DropDown(drop_down) if drop_down.id() == target => {
                Some(drop_down.selected_text().unwrap_or_default().to_string())
            }
            Self::Editor(editor) if editor.id() == target => Some(editor.text()),
            Self::FileEditor(file_editor) if file_editor.id() == target => Some(file_editor.text()),
            Self::EditWindow(edit_window)
                if edit_window.id() == target || edit_window.editor_id() == target =>
            {
                Some(edit_window.body.text())
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::ListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => None,
            Self::EditableListBox(_) => None,
            Self::DropDown(_) => None,
            Self::IntegerInput(_) => None,
            Self::InputLine(_) => None,
            Self::BrowseInputLine(_) => None,
            Self::FilterInput(_) => None,
            Self::ModalInputLine(_) => None,
        }
    }

    pub(super) fn radio_buttons_selected_owned(&self, target: WidgetId) -> Option<usize> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.radio_buttons_selected_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.radio_buttons_selected_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.radio_buttons_selected_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.radio_buttons_selected_owned(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.radio_buttons_selected_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.radio_buttons_selected_owned(target)),
            Self::ListDialog(_) => None,
            Self::CommandPalette(_) => None,
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::CommandRadioButtons(radio_buttons) if radio_buttons.id() == target => {
                radio_buttons.selected()
            }
            Self::RadioButtons(radio_buttons) if radio_buttons.id() == target => {
                radio_buttons.selected()
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::FileDialog(_)
            | Self::ChangeDirectoryDialog(_) => None,
            Self::CommandRadioButtons(_) | Self::RadioButtons(_) => None,
        }
    }

    pub(super) fn drop_down_selected_owned(&self, target: WidgetId) -> Option<usize> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.drop_down_selected_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.drop_down_selected_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.drop_down_selected_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.drop_down_selected_owned(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.drop_down_selected_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.drop_down_selected_owned(target)),
            Self::DropDown(drop_down) if drop_down.id() == target => {
                Some(drop_down.selected_index())
            }
            Self::ListDialog(_)
            | Self::CommandPalette(_)
            | Self::ColorDialog(_)
            | Self::SpecialCharDialog(_)
            | Self::CommandRadioButtons(_)
            | Self::RadioButtons(_)
            | Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::FileDialog(_)
            | Self::ChangeDirectoryDialog(_)
            | Self::DropDown(_) => None,
        }
    }

    pub(super) fn check_boxes_checked_mask_owned(&self, target: WidgetId) -> Option<u32> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.check_boxes_checked_mask_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.check_boxes_checked_mask_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.check_boxes_checked_mask_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.check_boxes_checked_mask_owned(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.check_boxes_checked_mask_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.check_boxes_checked_mask_owned(target)),
            Self::ListDialog(_) => None,
            Self::CommandPalette(_) => None,
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::CommandCheckBoxes(check_boxes) if check_boxes.id() == target => {
                Some(check_boxes.checked_mask())
            }
            Self::CheckBoxes(check_boxes) if check_boxes.id() == target => {
                Some(check_boxes.checked_mask())
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::RadioButtons(_)
            | Self::CommandRadioButtons(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_)
            | Self::CommandIcon(_)
            | Self::FileDialog(_)
            | Self::ChangeDirectoryDialog(_) => None,
            Self::CommandCheckBoxes(_) | Self::CheckBoxes(_) => None,
        }
    }

    pub(super) fn cluster_value_owned(&self, target: WidgetId) -> Option<u32> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.cluster_value_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.cluster_value_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.cluster_value_owned(target)),
            Self::Tab(tab) => tab
                .pages
                .iter()
                .flat_map(|page| page.children.iter())
                .find_map(|child| child.cluster_value_owned(target)),
            Self::BorderBox(box_) => box_
                .children
                .iter()
                .find_map(|child| child.cluster_value_owned(target)),
            Self::ScrollArea(area) => area
                .children
                .iter()
                .find_map(|child| child.cluster_value_owned(target)),
            Self::RadioButtons(radio) if radio.id() == target => {
                radio.selected().and_then(|value| u32::try_from(value).ok())
            }
            Self::CheckBoxes(checks) if checks.id() == target => Some(checks.checked_mask()),
            Self::CommandCheckBoxes(checks) if checks.id() == target => Some(checks.checked_mask()),
            Self::MultiCheckBoxes(checks) if checks.id() == target => Some(checks.value()),
            _ => None,
        }
    }

    pub(super) fn file_dialog_selected_path_owned(&self, target: WidgetId) -> Option<String> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.file_dialog_selected_path_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.file_dialog_selected_path_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.file_dialog_selected_path_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.file_dialog_selected_path_owned(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.file_dialog_selected_path_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.file_dialog_selected_path_owned(target)),
            Self::ListDialog(_) => None,
            Self::CommandPalette(_) => None,
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::FileDialog(file_dialog) if file_dialog.id() == target => {
                Some(file_dialog.selected_path())
            }
            Self::ChangeDirectoryDialog(change_directory_dialog)
                if change_directory_dialog.id() == target =>
            {
                Some(change_directory_dialog.selected_directory())
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::FileDialog(_)
            | Self::ChangeDirectoryDialog(_) => None,
        }
    }

    pub(super) fn change_directory_dialog_selected_directory_owned(
        &self,
        target: WidgetId,
    ) -> Option<String> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.change_directory_dialog_selected_directory_owned(target)),
            Self::Dialog(dialog) => {
                dialog.window.children.iter().find_map(|child| {
                    child.change_directory_dialog_selected_directory_owned(target)
                })
            }
            Self::TimedDialog(dialog) => {
                dialog.dialog.window.children.iter().find_map(|child| {
                    child.change_directory_dialog_selected_directory_owned(target)
                })
            }
            Self::Tab(tab) => {
                tab.active_page_ref()?.children.iter().find_map(|child| {
                    child.change_directory_dialog_selected_directory_owned(target)
                })
            }
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.change_directory_dialog_selected_directory_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.change_directory_dialog_selected_directory_owned(target)),
            Self::ListDialog(_) => None,
            Self::CommandPalette(_) => None,
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::ChangeDirectoryDialog(change_directory_dialog)
                if change_directory_dialog.id() == target =>
            {
                Some(change_directory_dialog.selected_directory())
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::FileDialog(_)
            | Self::ChangeDirectoryDialog(_) => None,
        }
    }

    pub(super) fn list_dialog_items_owned(&self, target: WidgetId) -> Option<Vec<String>> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.list_dialog_items_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.list_dialog_items_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.list_dialog_items_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.list_dialog_items_owned(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.list_dialog_items_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.list_dialog_items_owned(target)),
            Self::ListDialog(list_dialog) if list_dialog.id() == target => {
                Some(list_dialog.items().to_vec())
            }
            _ => None,
        }
    }

    pub(super) fn list_dialog_selected_owned(&self, target: WidgetId) -> Option<usize> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.list_dialog_selected_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.list_dialog_selected_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.list_dialog_selected_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.list_dialog_selected_owned(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.list_dialog_selected_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.list_dialog_selected_owned(target)),
            Self::ListDialog(list_dialog) if list_dialog.id() == target => list_dialog.selected(),
            _ => None,
        }
    }

    pub(super) fn color_dialog_theme_owned(&self, target: WidgetId) -> Option<Theme> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.color_dialog_theme_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.color_dialog_theme_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.color_dialog_theme_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.color_dialog_theme_owned(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.color_dialog_theme_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.color_dialog_theme_owned(target)),
            Self::ColorDialog(color_dialog) if color_dialog.id() == target => {
                Some(color_dialog.theme())
            }
            _ => None,
        }
    }

    pub(super) fn command_palette_selected_command_owned(
        &self,
        target: WidgetId,
    ) -> Option<CommandId> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.command_palette_selected_command_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.command_palette_selected_command_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.command_palette_selected_command_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.command_palette_selected_command_owned(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.command_palette_selected_command_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.command_palette_selected_command_owned(target)),
            Self::CommandPalette(command_palette) if command_palette.id() == target => {
                command_palette.selected_command()
            }
            _ => None,
        }
    }

    pub(super) fn special_char_dialog_selected_owned(&self, target: WidgetId) -> Option<String> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.special_char_dialog_selected_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.special_char_dialog_selected_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.special_char_dialog_selected_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.special_char_dialog_selected_owned(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.special_char_dialog_selected_owned(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.special_char_dialog_selected_owned(target)),
            Self::SpecialCharDialog(dialog) if dialog.id() == target => dialog.selected_text(),
            _ => None,
        }
    }

    pub(in crate::widgets) fn set_input_line_text(
        &mut self,
        target: WidgetId,
        text: &str,
    ) -> Option<Option<FeedbackUpdate>> {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .find_map(|child| child.set_input_line_text(target, text)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .find_map(|child| child.set_input_line_text(target, text)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .find_map(|child| child.set_input_line_text(target, text)),
            Self::Tab(tab) => tab
                .pages
                .iter_mut()
                .flat_map(|page| page.children.iter_mut())
                .find_map(|child| child.set_input_line_text(target, text)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .find_map(|child| child.set_input_line_text(target, text)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .find_map(|child| child.set_input_line_text(target, text)),
            Self::ListDialog(_) => None,
            Self::CommandPalette(command_palette) if command_palette.filter.id() == target => {
                Some(command_palette.filter.set_text_content(text))
            }
            Self::CommandPalette(_) => None,
            Self::ColorDialog(color_dialog) if color_dialog.fg_r.id() == target => {
                Some(color_dialog.fg_r.set_text_content(text))
            }
            Self::ColorDialog(color_dialog) if color_dialog.fg_g.id() == target => {
                Some(color_dialog.fg_g.set_text_content(text))
            }
            Self::ColorDialog(color_dialog) if color_dialog.fg_b.id() == target => {
                Some(color_dialog.fg_b.set_text_content(text))
            }
            Self::ColorDialog(color_dialog) if color_dialog.bg_r.id() == target => {
                Some(color_dialog.bg_r.set_text_content(text))
            }
            Self::ColorDialog(color_dialog) if color_dialog.bg_g.id() == target => {
                Some(color_dialog.bg_g.set_text_content(text))
            }
            Self::ColorDialog(color_dialog) if color_dialog.bg_b.id() == target => {
                Some(color_dialog.bg_b.set_text_content(text))
            }
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::FileDialog(file_dialog) if file_dialog.file_name.id() == target => {
                Some(file_dialog.file_name.set_text_content(text))
            }
            Self::FileDialog(_) => None,
            Self::ChangeDirectoryDialog(change_directory_dialog)
                if change_directory_dialog.dir_input.id() == target =>
            {
                Some(change_directory_dialog.dir_input.set_text_content(text))
            }
            Self::ChangeDirectoryDialog(_) => None,
            Self::IntegerInput(integer_input) if integer_input.id() == target => {
                Some(integer_input.set_text_content(text))
            }
            Self::InputLine(input_line) if input_line.id() == target => {
                Some(input_line.set_text_content(text))
            }
            Self::BrowseInputLine(input_line) if input_line.id() == target => {
                Some(input_line.set_text_content(text))
            }
            Self::FilterInput(input_line) if input_line.id() == target => {
                Some(input_line.set_text_content(text))
            }
            Self::ModalInputLine(input_line) if input_line.id() == target => {
                Some(input_line.set_text_content(text))
            }
            Self::EditableListBox(_) => None,
            Self::DropDown(drop_down) if drop_down.id() == target => {
                Some(Some(drop_down.set_text_selection(text)))
            }
            Self::Editor(editor) if editor.id() == target => {
                editor.set_text_content(text);
                Some(None)
            }
            Self::FileEditor(file_editor) if file_editor.id() == target => {
                file_editor.set_text_content(text);
                Some(None)
            }
            Self::EditWindow(edit_window)
                if edit_window.id() == target || edit_window.editor_id() == target =>
            {
                edit_window.body.set_text_content(text);
                Some(None)
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::ListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => None,
            Self::DropDown(_) => None,
            Self::IntegerInput(_) => None,
            Self::InputLine(_) => None,
            Self::BrowseInputLine(_) => None,
            Self::FilterInput(_) => None,
            Self::ModalInputLine(_) => None,
        }
    }

    pub(super) fn set_editor_tab_input(
        &mut self,
        target: WidgetId,
        tab_input: EditorTabInput,
    ) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_editor_tab_input(target, tab_input)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_editor_tab_input(target, tab_input)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_editor_tab_input(target, tab_input)),
            Self::Tab(tab) => tab.active_page_mut().is_some_and(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_editor_tab_input(target, tab_input))
            }),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .any(|child| child.set_editor_tab_input(target, tab_input)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .any(|child| child.set_editor_tab_input(target, tab_input)),
            Self::Editor(editor) if editor.id() == target => {
                editor.set_tab_input(tab_input);
                true
            }
            Self::FileEditor(file_editor) if file_editor.id() == target => {
                file_editor.set_tab_input(tab_input);
                true
            }
            Self::EditWindow(edit_window)
                if edit_window.id() == target || edit_window.editor_id() == target =>
            {
                edit_window.set_tab_input(tab_input);
                true
            }
            Self::ListDialog(_)
            | Self::CommandPalette(_)
            | Self::ColorDialog(_)
            | Self::SpecialCharDialog(_)
            | Self::FileDialog(_)
            | Self::ChangeDirectoryDialog(_)
            | Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_) => false,
        }
    }

    pub(super) fn set_drop_down_selected(&mut self, target: WidgetId, index: usize) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_drop_down_selected(target, index)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_drop_down_selected(target, index)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_drop_down_selected(target, index)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_drop_down_selected(target, index))
            }),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .any(|child| child.set_drop_down_selected(target, index)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .any(|child| child.set_drop_down_selected(target, index)),
            Self::ListDialog(_) => false,
            Self::CommandPalette(_) => false,
            Self::ColorDialog(_) => false,
            Self::SpecialCharDialog(_) => false,
            Self::FileDialog(_) => false,
            Self::ChangeDirectoryDialog(_) => false,
            Self::DropDown(drop_down) if drop_down.id() == target => drop_down.set_selected(index),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::DropDown(_) => false,
            _ => false,
        }
    }

    pub(super) fn set_cluster_value(&mut self, target: WidgetId, value: u32) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_cluster_value(target, value)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_cluster_value(target, value)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_cluster_value(target, value)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_cluster_value(target, value))
            }),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .any(|child| child.set_cluster_value(target, value)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .any(|child| child.set_cluster_value(target, value)),
            Self::RadioButtons(radio) if radio.id() == target => {
                radio.set_selected(value as usize);
                true
            }
            Self::CheckBoxes(checks) if checks.id() == target => {
                checks.set_checked_mask(value);
                true
            }
            Self::CommandCheckBoxes(checks) if checks.id() == target => {
                checks.check_boxes.set_checked_mask(value);
                true
            }
            Self::MultiCheckBoxes(checks) if checks.id() == target => {
                checks.set_value(value);
                true
            }
            _ => false,
        }
    }

    pub(super) fn set_list_selected(&mut self, target: WidgetId, index: usize) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_list_selected(target, index)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_list_selected(target, index)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_list_selected(target, index)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_list_selected(target, index))
            }),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .any(|child| child.set_list_selected(target, index)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .any(|child| child.set_list_selected(target, index)),
            Self::ListBox(list) if list.id() == target => list.set_selected(index),
            Self::EditableListBox(list) if list.id() == target => list.list_box.set_selected(index),
            _ => false,
        }
    }

    pub(super) fn set_list_items(&mut self, target: WidgetId, items: &[String]) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_list_items(target, items)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_list_items(target, items)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_list_items(target, items)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_list_items(target, items))
            }),
            Self::BorderBox(box_) => box_
                .children
                .iter_mut()
                .any(|child| child.set_list_items(target, items)),
            Self::ScrollArea(area) => area
                .children
                .iter_mut()
                .any(|child| child.set_list_items(target, items)),
            Self::ListBox(list) if list.id() == target => {
                list.set_items(items.iter().cloned());
                true
            }
            _ => false,
        }
    }

    pub(super) fn apply_list_mutation(
        &mut self,
        target: WidgetId,
        mutation: &ListMutation,
    ) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.apply_list_mutation(target, mutation)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.apply_list_mutation(target, mutation)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.apply_list_mutation(target, mutation)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.apply_list_mutation(target, mutation))
            }),
            Self::BorderBox(box_) => box_
                .children
                .iter_mut()
                .any(|child| child.apply_list_mutation(target, mutation)),
            Self::ScrollArea(area) => area
                .children
                .iter_mut()
                .any(|child| child.apply_list_mutation(target, mutation)),
            Self::ListBox(list) if list.id() == target => apply_list_mutation(list, mutation),
            Self::EditableListBox(list) if list.id() == target => {
                apply_list_mutation(&mut list.list_box, mutation)
            }
            _ => false,
        }
    }

    pub(super) fn list_items_owned(&self, target: WidgetId) -> Option<Vec<String>> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.list_items_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.list_items_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.list_items_owned(target)),
            Self::Tab(tab) => tab
                .pages
                .iter()
                .flat_map(|page| page.children.iter())
                .find_map(|child| child.list_items_owned(target)),
            Self::BorderBox(box_) => box_
                .children
                .iter()
                .find_map(|child| child.list_items_owned(target)),
            Self::ScrollArea(area) => area
                .children
                .iter()
                .find_map(|child| child.list_items_owned(target)),
            Self::ListBox(list) if list.id() == target => Some(list.items().to_vec()),
            _ => None,
        }
    }

    pub(super) fn list_selected_owned(&self, target: WidgetId) -> Option<usize> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.list_selected_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.list_selected_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.list_selected_owned(target)),
            Self::Tab(tab) => tab
                .pages
                .iter()
                .flat_map(|page| page.children.iter())
                .find_map(|child| child.list_selected_owned(target)),
            Self::BorderBox(box_) => box_
                .children
                .iter()
                .find_map(|child| child.list_selected_owned(target)),
            Self::ScrollArea(area) => area
                .children
                .iter()
                .find_map(|child| child.list_selected_owned(target)),
            Self::ListBox(list) if list.id() == target => list.selected(),
            Self::EditableListBox(list) if list.id() == target => list.selected(),
            _ => None,
        }
    }

    pub(super) fn set_tree_root(&mut self, target: WidgetId, root: &TreeViewNode) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_tree_root(target, root)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_tree_root(target, root)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_tree_root(target, root)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_tree_root(target, root))
            }),
            Self::BorderBox(box_) => box_
                .children
                .iter_mut()
                .any(|child| child.set_tree_root(target, root)),
            Self::ScrollArea(area) => area
                .children
                .iter_mut()
                .any(|child| child.set_tree_root(target, root)),
            Self::TreeView(tree) if tree.id() == target => {
                tree.set_root(root.clone());
                true
            }
            _ => false,
        }
    }

    pub(super) fn apply_tree_mutation(
        &mut self,
        target: WidgetId,
        mutation: &TreeMutation,
    ) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.apply_tree_mutation(target, mutation)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.apply_tree_mutation(target, mutation)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.apply_tree_mutation(target, mutation)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.apply_tree_mutation(target, mutation))
            }),
            Self::BorderBox(box_) => box_
                .children
                .iter_mut()
                .any(|child| child.apply_tree_mutation(target, mutation)),
            Self::ScrollArea(area) => area
                .children
                .iter_mut()
                .any(|child| child.apply_tree_mutation(target, mutation)),
            Self::TreeView(tree) if tree.id() == target => match mutation {
                TreeMutation::Insert {
                    parent,
                    index,
                    node,
                } => tree.insert_node(parent, *index, node.clone()),
                TreeMutation::Remove { parent, index } => tree.remove_node(parent, *index),
                TreeMutation::Replace { path, node } => tree.replace_node(path, node.clone()),
                TreeMutation::Move { parent, from, to } => tree.move_node(parent, *from, *to),
            },
            _ => false,
        }
    }

    pub(super) fn tree_selected_key_owned(&self, target: WidgetId) -> Option<String> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.tree_selected_key_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.tree_selected_key_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.tree_selected_key_owned(target)),
            Self::Tab(tab) => tab
                .pages
                .iter()
                .flat_map(|page| page.children.iter())
                .find_map(|child| child.tree_selected_key_owned(target)),
            Self::BorderBox(box_) => box_
                .children
                .iter()
                .find_map(|child| child.tree_selected_key_owned(target)),
            Self::ScrollArea(area) => area
                .children
                .iter()
                .find_map(|child| child.tree_selected_key_owned(target)),
            Self::TreeView(tree) if tree.id() == target => tree.selected_key().map(str::to_owned),
            _ => None,
        }
    }

    pub(super) fn tree_key_expanded(&self, target: WidgetId, key: &str) -> Option<bool> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.tree_key_expanded(target, key)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.tree_key_expanded(target, key)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.tree_key_expanded(target, key)),
            Self::Tab(tab) => tab
                .pages
                .iter()
                .flat_map(|page| page.children.iter())
                .find_map(|child| child.tree_key_expanded(target, key)),
            Self::BorderBox(box_) => box_
                .children
                .iter()
                .find_map(|child| child.tree_key_expanded(target, key)),
            Self::ScrollArea(area) => area
                .children
                .iter()
                .find_map(|child| child.tree_key_expanded(target, key)),
            Self::TreeView(tree) if tree.id() == target => tree.is_expanded_key(key),
            _ => None,
        }
    }

    pub(super) fn set_tree_selected_key(&mut self, target: WidgetId, key: &str) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_tree_selected_key(target, key)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_tree_selected_key(target, key)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_tree_selected_key(target, key)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_tree_selected_key(target, key))
            }),
            Self::BorderBox(box_) => box_
                .children
                .iter_mut()
                .any(|child| child.set_tree_selected_key(target, key)),
            Self::ScrollArea(area) => area
                .children
                .iter_mut()
                .any(|child| child.set_tree_selected_key(target, key)),
            Self::TreeView(tree) if tree.id() == target => tree.set_selected_key(key),
            _ => false,
        }
    }

    pub(super) fn set_tree_key_expanded(
        &mut self,
        target: WidgetId,
        key: &str,
        expanded: bool,
    ) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_tree_key_expanded(target, key, expanded)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_tree_key_expanded(target, key, expanded)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_tree_key_expanded(target, key, expanded)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_tree_key_expanded(target, key, expanded))
            }),
            Self::BorderBox(box_) => box_
                .children
                .iter_mut()
                .any(|child| child.set_tree_key_expanded(target, key, expanded)),
            Self::ScrollArea(area) => area
                .children
                .iter_mut()
                .any(|child| child.set_tree_key_expanded(target, key, expanded)),
            Self::TreeView(tree) if tree.id() == target => tree.set_expanded_key(key, expanded),
            _ => false,
        }
    }

    pub(super) fn set_status_text(&mut self, target: WidgetId, text: &str) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_status_text(target, text)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_status_text(target, text)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_status_text(target, text)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_status_text(target, text))
            }),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .any(|child| child.set_status_text(target, text)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .any(|child| child.set_status_text(target, text)),
            Self::ListDialog(_) => false,
            Self::CommandPalette(_) => false,
            Self::ColorDialog(_) => false,
            Self::SpecialCharDialog(_) => false,
            Self::FileDialog(_) => false,
            Self::ChangeDirectoryDialog(_) => false,
            Self::StatusText(status) if status.id() == target => status.set_text_content(text),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => false,
        }
    }

    pub(super) fn set_static_text(&mut self, target: WidgetId, text: &str) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_static_text(target, text)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_static_text(target, text)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_static_text(target, text)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_static_text(target, text))
            }),
            Self::BorderBox(layout) => layout
                .children
                .iter_mut()
                .any(|child| child.set_static_text(target, text)),
            Self::ScrollArea(area) => area
                .children
                .iter_mut()
                .any(|child| child.set_static_text(target, text)),
            Self::StaticText(static_text) if static_text.id() == target => {
                static_text.set_text(text)
            }
            _ => false,
        }
    }

    pub(super) fn static_text_owned(&self, target: WidgetId) -> Option<String> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.static_text_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.static_text_owned(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.static_text_owned(target)),
            Self::Tab(tab) => tab
                .pages
                .iter()
                .flat_map(|page| page.children.iter())
                .find_map(|child| child.static_text_owned(target)),
            Self::BorderBox(layout) => layout
                .children
                .iter()
                .find_map(|child| child.static_text_owned(target)),
            Self::ScrollArea(area) => area
                .children
                .iter()
                .find_map(|child| child.static_text_owned(target)),
            Self::StaticText(static_text) if static_text.id() == target => {
                Some(static_text.text().to_owned())
            }
            _ => None,
        }
    }

    pub(super) fn set_window_title(&mut self, target: WidgetId, title: &str) -> bool {
        match self {
            Self::Window(window) if window.id() == target => window.set_title(title),
            Self::Dialog(dialog) if dialog.id() == target => dialog.window.set_title(title),
            Self::TimedDialog(dialog) if dialog.id() == target => {
                dialog.dialog.window.set_title(title)
            }
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_window_title(target, title)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_window_title(target, title)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_window_title(target, title)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_window_title(target, title))
            }),
            Self::BorderBox(box_) => box_
                .children
                .iter_mut()
                .any(|child| child.set_window_title(target, title)),
            Self::ScrollArea(area) => area
                .children
                .iter_mut()
                .any(|child| child.set_window_title(target, title)),
            _ => false,
        }
    }

    pub(super) fn set_button_label(&mut self, target: WidgetId, label: &str) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_button_label(target, label)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_button_label(target, label)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_button_label(target, label)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_button_label(target, label))
            }),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .any(|child| child.set_button_label(target, label)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .any(|child| child.set_button_label(target, label)),
            Self::Button(button) if button.id() == target => button.set_label(label),
            Self::BrowseButton(button) if button.id() == target => button.button.set_label(label),
            Self::CommandIcon(icon) if icon.id() == target => icon.text.set_text(label),
            _ => false,
        }
    }

    pub(super) fn tab_active_page(&self, target: WidgetId) -> Option<usize> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.tab_active_page(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.tab_active_page(target)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .find_map(|child| child.tab_active_page(target)),
            Self::Tab(tab) if tab.id() == target => Some(tab.active_page()),
            Self::Tab(tab) => tab
                .pages
                .iter()
                .flat_map(|page| page.children.iter())
                .find_map(|child| child.tab_active_page(target)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(|child| child.tab_active_page(target)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(|child| child.tab_active_page(target)),
            _ => None,
        }
    }

    pub(super) fn set_tab_active_page(
        &mut self,
        target: WidgetId,
        page: usize,
    ) -> Option<Option<WidgetId>> {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .find_map(|child| child.set_tab_active_page(target, page)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .find_map(|child| child.set_tab_active_page(target, page)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .find_map(|child| child.set_tab_active_page(target, page)),
            Self::Tab(tab) if tab.id() == target => {
                if tab.active_page() == page {
                    Some(None)
                } else {
                    tab.set_active_page(page).map(Some)
                }
            }
            Self::Tab(tab) => tab
                .pages
                .iter_mut()
                .flat_map(|page| page.children.iter_mut())
                .find_map(|child| child.set_tab_active_page(target, page)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .find_map(|child| child.set_tab_active_page(target, page)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .find_map(|child| child.set_tab_active_page(target, page)),
            _ => None,
        }
    }

    #[cfg(test)]
    pub(super) fn absolute_bounds_for(
        &self,
        target: WidgetId,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<Rect> {
        self.absolute_bounds_for_impl(target, parent_origin, clip, false)
    }

    pub(super) fn absolute_damage_bounds_for(
        &self,
        target: WidgetId,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<Rect> {
        self.absolute_bounds_for_impl(target, parent_origin, clip, true)
    }

    fn absolute_bounds_for_impl(
        &self,
        target: WidgetId,
        parent_origin: Point,
        clip: Rect,
        include_visual_overflow: bool,
    ) -> Option<Rect> {
        let absolute = self.bounds().translate(parent_origin.x, parent_origin.y);
        if self.id() == target {
            let damage = if include_visual_overflow && let Self::Button(button) = self {
                button.visual_damage_bounds(absolute)
            } else {
                absolute
            };
            return damage.intersect(clip);
        }
        let clipped = absolute.intersect(clip)?;

        match self {
            Self::Window(window) => {
                let child_origin = absolute.origin.offset(1, 1);
                let child_clip = Rect::new(
                    child_origin.x,
                    child_origin.y,
                    window.bounds().size.width.saturating_sub(2),
                    window.bounds().size.height.saturating_sub(2),
                )
                .intersect(clipped)?;
                window.children.iter().find_map(|child| {
                    child.absolute_bounds_for_impl(
                        target,
                        child_origin,
                        child_clip,
                        include_visual_overflow,
                    )
                })
            }
            Self::Dialog(dialog) => {
                let child_origin = absolute.origin.offset(1, 1);
                let child_clip = Rect::new(
                    child_origin.x,
                    child_origin.y,
                    dialog.bounds().size.width.saturating_sub(2),
                    dialog.bounds().size.height.saturating_sub(2),
                )
                .intersect(clipped)?;
                dialog.window.children.iter().find_map(|child| {
                    child.absolute_bounds_for_impl(
                        target,
                        child_origin,
                        child_clip,
                        include_visual_overflow,
                    )
                })
            }
            Self::TimedDialog(dialog) => {
                let child_origin = absolute.origin.offset(1, 1);
                let child_clip = Rect::new(
                    child_origin.x,
                    child_origin.y,
                    dialog.bounds().size.width.saturating_sub(2),
                    dialog.bounds().size.height.saturating_sub(2),
                )
                .intersect(clipped)?;
                dialog.dialog.window.children.iter().find_map(|child| {
                    child.absolute_bounds_for_impl(
                        target,
                        child_origin,
                        child_clip,
                        include_visual_overflow,
                    )
                })
            }
            Self::Tab(tab) => {
                let (child_origin, child_clip) = tab.child_origin_and_clip(parent_origin, clip)?;
                tab.active_page_ref()?.children.iter().find_map(|child| {
                    child.absolute_bounds_for_impl(
                        target,
                        child_origin,
                        child_clip,
                        include_visual_overflow,
                    )
                })
            }
            Self::BorderBox(border_box) => {
                let (child_origin, child_clip) =
                    border_box.child_origin_and_clip(parent_origin, clip)?;
                border_box.children.iter().find_map(|child| {
                    child.absolute_bounds_for_impl(
                        target,
                        child_origin,
                        child_clip,
                        include_visual_overflow,
                    )
                })
            }
            Self::ScrollArea(scroll_area) => {
                let (child_origin, child_clip) =
                    scroll_area.child_origin_and_clip(parent_origin, clip)?;
                scroll_area.children.iter().find_map(|child| {
                    child.absolute_bounds_for_impl(
                        target,
                        child_origin,
                        child_clip,
                        include_visual_overflow,
                    )
                })
            }
            _ => None,
        }
    }

    pub(super) fn set_param_text_args(
        &mut self,
        target: WidgetId,
        params: &[ParamTextArg],
    ) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_param_text_args(target, params)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_param_text_args(target, params)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_param_text_args(target, params)),
            Self::Tab(tab) => tab.active_page_mut().is_some_and(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_param_text_args(target, params))
            }),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .any(|child| child.set_param_text_args(target, params)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .any(|child| child.set_param_text_args(target, params)),
            Self::ListDialog(_) => false,
            Self::CommandPalette(_) => false,
            Self::ColorDialog(_) => false,
            Self::SpecialCharDialog(_) => false,
            Self::FileDialog(_) => false,
            Self::ChangeDirectoryDialog(_) => false,
            Self::ParamText(text) if text.id() == target => text.set_params(params.iter().cloned()),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => false,
        }
    }

    pub(super) fn set_progress_bar_position(&mut self, target: WidgetId, position: u32) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_progress_bar_position(target, position)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_progress_bar_position(target, position)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_progress_bar_position(target, position)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_progress_bar_position(target, position))
            }),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .any(|child| child.set_progress_bar_position(target, position)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .any(|child| child.set_progress_bar_position(target, position)),
            Self::ListDialog(_) => false,
            Self::CommandPalette(_) => false,
            Self::ColorDialog(_) => false,
            Self::SpecialCharDialog(_) => false,
            Self::FileDialog(_) => false,
            Self::ChangeDirectoryDialog(_) => false,
            Self::ProgressBar(progress_bar) if progress_bar.id() == target => {
                progress_bar.set_position(position)
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => false,
            _ => false,
        }
    }

    pub(super) fn set_gauge_current(&mut self, target: WidgetId, current: u32) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_gauge_current(target, current)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_gauge_current(target, current)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_gauge_current(target, current)),
            Self::Tab(tab) => tab.pages.iter_mut().any(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_gauge_current(target, current))
            }),
            Self::BorderBox(border_box) => border_box
                .children
                .iter_mut()
                .any(|child| child.set_gauge_current(target, current)),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter_mut()
                .any(|child| child.set_gauge_current(target, current)),
            Self::ListDialog(_) => false,
            Self::CommandPalette(_) => false,
            Self::ColorDialog(_) => false,
            Self::SpecialCharDialog(_) => false,
            Self::FileDialog(_) => false,
            Self::ChangeDirectoryDialog(_) => false,
            Self::Gauge(gauge) if gauge.id() == target => gauge.set_current(current),
            Self::PercentGauge(gauge) if gauge.id() == target => gauge.set_current(current),
            Self::BarGauge(gauge) if gauge.id() == target => gauge.set_current(current),
            Self::ArrowGauge(gauge) if gauge.id() == target => gauge.set_current(current),
            Self::SpinnerGauge(gauge) if gauge.id() == target => gauge.set_current(current),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => false,
        }
    }

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        match self {
            Self::Window(window) => {
                for child in &mut window.children {
                    child.apply_focus_change(previous, current);
                }
            }
            Self::Dialog(dialog) => {
                for child in &mut dialog.window.children {
                    child.apply_focus_change(previous, current);
                }
            }
            Self::TimedDialog(dialog) => {
                dialog.apply_focus_change(previous, current);
            }
            Self::Tab(tab) => {
                tab.apply_focus_change(previous, current);
            }
            Self::BorderBox(border_box) => {
                border_box.apply_focus_change(previous, current);
            }
            Self::ScrollArea(scroll_area) => {
                scroll_area.apply_focus_change(previous, current);
            }
            Self::ListDialog(list_dialog) => {
                list_dialog.apply_focus_change(previous, current);
            }
            Self::CommandPalette(command_palette) => {
                command_palette.apply_focus_change(previous, current);
            }
            Self::ColorDialog(color_dialog) => {
                color_dialog.apply_focus_change(previous, current);
            }
            Self::SpecialCharDialog(special_char_dialog) => {
                special_char_dialog.apply_focus_change(previous, current);
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.apply_focus_change(previous, current);
            }
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.apply_focus_change(previous, current);
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_) => {}
            Self::ParamText(_) => {}
            Self::TreeView(_) => {}
            Self::CommandRadioButtons(_) | Self::CommandCheckBoxes(_) | Self::CommandIcon(_) => {}
            Self::IntegerInput(integer_input) => {
                if previous == Some(integer_input.id()) {
                    integer_input.set_focus_state(false);
                }
                if current == Some(integer_input.id()) {
                    integer_input.set_focus_state(true);
                }
            }
            Self::InputLine(input_line) => {
                if previous == Some(input_line.id()) {
                    input_line.set_focus_state(false);
                }
                if current == Some(input_line.id()) {
                    input_line.set_focus_state(true);
                }
            }
            Self::BrowseInputLine(input_line) => {
                if previous == Some(input_line.id()) {
                    input_line.set_focus_state(false);
                }
                if current == Some(input_line.id()) {
                    input_line.set_focus_state(true);
                }
            }
            Self::FilterInput(input_line) => {
                if previous == Some(input_line.id()) {
                    input_line.set_focus_state(false);
                }
                if current == Some(input_line.id()) {
                    input_line.set_focus_state(true);
                }
            }
            Self::ModalInputLine(input_line) => {
                if previous == Some(input_line.id()) {
                    input_line.set_focus_state(false);
                }
                if current == Some(input_line.id()) {
                    input_line.set_focus_state(true);
                }
            }
            Self::ListBox(_) => {}
            Self::EditableListBox(editable_list_box) => {
                editable_list_box.apply_focus_change(previous, current);
            }
            Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => {}
        }
    }
}

fn apply_list_mutation(list: &mut ListBox, mutation: &ListMutation) -> bool {
    match mutation {
        ListMutation::Insert { index, item } => list.insert_item(*index, item),
        ListMutation::Remove { index } => list.remove_item(*index),
        ListMutation::Replace { index, item } => list.replace_item(*index, item),
        ListMutation::Move { from, to } => list.move_item(*from, *to),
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

impl From<TimedDialog> for WidgetNode {
    fn from(value: TimedDialog) -> Self {
        Self::TimedDialog(value)
    }
}

impl From<TimedDialogText> for WidgetNode {
    fn from(value: TimedDialogText) -> Self {
        Self::TimedDialogText(value)
    }
}

impl From<TimedMessageBox> for WidgetNode {
    fn from(value: TimedMessageBox) -> Self {
        Self::TimedDialog(value.dialog)
    }
}

impl From<CommandPalette> for WidgetNode {
    fn from(value: CommandPalette) -> Self {
        Self::CommandPalette(value)
    }
}

impl From<ColorDialog> for WidgetNode {
    fn from(value: ColorDialog) -> Self {
        Self::ColorDialog(value)
    }
}

impl From<SpecialCharDialog> for WidgetNode {
    fn from(value: SpecialCharDialog) -> Self {
        Self::SpecialCharDialog(value)
    }
}

impl From<Tab> for WidgetNode {
    fn from(value: Tab) -> Self {
        Self::Tab(value)
    }
}

impl From<BorderBox> for WidgetNode {
    fn from(value: BorderBox) -> Self {
        Self::BorderBox(value)
    }
}

impl From<ScrollArea> for WidgetNode {
    fn from(value: ScrollArea) -> Self {
        Self::ScrollArea(value)
    }
}

impl From<Editor> for WidgetNode {
    fn from(value: Editor) -> Self {
        Self::Editor(value)
    }
}

impl From<FileEditor> for WidgetNode {
    fn from(value: FileEditor) -> Self {
        Self::FileEditor(value)
    }
}

impl From<ListDialog> for WidgetNode {
    fn from(value: ListDialog) -> Self {
        Self::ListDialog(value)
    }
}

impl From<FileDialog> for WidgetNode {
    fn from(value: FileDialog) -> Self {
        Self::FileDialog(value)
    }
}

impl From<ChangeDirectoryDialog> for WidgetNode {
    fn from(value: ChangeDirectoryDialog) -> Self {
        Self::ChangeDirectoryDialog(value)
    }
}

impl From<EditWindow> for WidgetNode {
    fn from(value: EditWindow) -> Self {
        Self::EditWindow(value)
    }
}

impl From<StaticText> for WidgetNode {
    fn from(value: StaticText) -> Self {
        Self::StaticText(value)
    }
}

impl From<ParamText> for WidgetNode {
    fn from(value: ParamText) -> Self {
        Self::ParamText(value)
    }
}

impl From<ColoredText> for WidgetNode {
    fn from(value: ColoredText) -> Self {
        Self::ColoredText(value)
    }
}

impl From<FileInfoPane> for WidgetNode {
    fn from(value: FileInfoPane) -> Self {
        Self::FileInfoPane(value)
    }
}

impl From<StatusText> for WidgetNode {
    fn from(value: StatusText) -> Self {
        Self::StatusText(value)
    }
}

impl From<ClockView> for WidgetNode {
    fn from(value: ClockView) -> Self {
        Self::ClockView(value)
    }
}

impl From<Scroller> for WidgetNode {
    fn from(value: Scroller) -> Self {
        Self::Scroller(value)
    }
}

impl From<Label> for WidgetNode {
    fn from(value: Label) -> Self {
        Self::Label(value)
    }
}

impl From<History> for WidgetNode {
    fn from(value: History) -> Self {
        Self::History(value)
    }
}

impl From<BrowseInputLine> for WidgetNode {
    fn from(value: BrowseInputLine) -> Self {
        Self::BrowseInputLine(value)
    }
}

impl From<FilterInput> for WidgetNode {
    fn from(value: FilterInput) -> Self {
        Self::FilterInput(value)
    }
}

impl From<BrowseButton> for WidgetNode {
    fn from(value: BrowseButton) -> Self {
        Self::BrowseButton(value)
    }
}

impl From<DropDown> for WidgetNode {
    fn from(value: DropDown) -> Self {
        Self::DropDown(value)
    }
}

impl From<ProgressBar> for WidgetNode {
    fn from(value: ProgressBar) -> Self {
        Self::ProgressBar(value)
    }
}

impl From<Gauge> for WidgetNode {
    fn from(value: Gauge) -> Self {
        Self::Gauge(value)
    }
}

impl From<PercentGauge> for WidgetNode {
    fn from(value: PercentGauge) -> Self {
        Self::PercentGauge(value)
    }
}

impl From<BarGauge> for WidgetNode {
    fn from(value: BarGauge) -> Self {
        Self::BarGauge(value)
    }
}

impl From<ArrowGauge> for WidgetNode {
    fn from(value: ArrowGauge) -> Self {
        Self::ArrowGauge(value)
    }
}

impl From<SpinnerGauge> for WidgetNode {
    fn from(value: SpinnerGauge) -> Self {
        Self::SpinnerGauge(value)
    }
}

impl From<IntegerInput> for WidgetNode {
    fn from(value: IntegerInput) -> Self {
        Self::IntegerInput(value)
    }
}

impl From<InputLine> for WidgetNode {
    fn from(value: InputLine) -> Self {
        Self::InputLine(value)
    }
}

impl From<ModalInputLine> for WidgetNode {
    fn from(value: ModalInputLine) -> Self {
        Self::ModalInputLine(value)
    }
}

impl From<ListBox> for WidgetNode {
    fn from(value: ListBox) -> Self {
        Self::ListBox(value)
    }
}

impl From<EditableListBox> for WidgetNode {
    fn from(value: EditableListBox) -> Self {
        Self::EditableListBox(value)
    }
}

impl From<TreeView> for WidgetNode {
    fn from(value: TreeView) -> Self {
        Self::TreeView(value)
    }
}

impl From<CommandRadioButtons> for WidgetNode {
    fn from(value: CommandRadioButtons) -> Self {
        Self::CommandRadioButtons(value)
    }
}

impl From<CommandCheckBoxes> for WidgetNode {
    fn from(value: CommandCheckBoxes) -> Self {
        Self::CommandCheckBoxes(value)
    }
}

impl From<CommandIcon> for WidgetNode {
    fn from(value: CommandIcon) -> Self {
        Self::CommandIcon(value)
    }
}

impl From<RadioButtons> for WidgetNode {
    fn from(value: RadioButtons) -> Self {
        Self::RadioButtons(value)
    }
}

impl From<CheckBoxes> for WidgetNode {
    fn from(value: CheckBoxes) -> Self {
        Self::CheckBoxes(value)
    }
}

impl From<MultiCheckBoxes> for WidgetNode {
    fn from(value: MultiCheckBoxes) -> Self {
        Self::MultiCheckBoxes(value)
    }
}

impl From<Button> for WidgetNode {
    fn from(value: Button) -> Self {
        Self::Button(value)
    }
}

fn dialog_button_enabled_states(
    buttons: &[Button],
    commands: CommandContext<'_>,
    mut command_enabled_for: impl FnMut(WidgetId, CommandId, bool) -> Option<bool>,
) -> Vec<bool> {
    buttons
        .iter()
        .map(|button| {
            commands.contains(button.command())
                && command_enabled_for(
                    button.id(),
                    button.command(),
                    commands.clipboard_available(),
                )
                .unwrap_or(true)
        })
        .collect()
}

fn sync_dialog_buttons(buttons: &mut [Button], enabled_states: Vec<bool>) {
    for (button, enabled) in buttons.iter_mut().zip(enabled_states) {
        button.set_disabled(!enabled);
    }
}

impl WidgetNode {
    pub(super) fn sync_button_disabled_states(&mut self, commands: CommandContext<'_>) {
        match self {
            Self::Window(window) => {
                for child in &mut window.children {
                    child.sync_button_disabled_states(commands);
                }
            }
            Self::Dialog(dialog) => {
                for child in &mut dialog.window.children {
                    child.sync_button_disabled_states(commands);
                }
            }
            Self::TimedDialog(dialog) => {
                for child in &mut dialog.dialog.window.children {
                    child.sync_button_disabled_states(commands);
                }
            }
            Self::Tab(tab) => {
                for page in &mut tab.pages {
                    for child in &mut page.children {
                        child.sync_button_disabled_states(commands);
                    }
                }
            }
            Self::BorderBox(border_box) => {
                for child in &mut border_box.children {
                    child.sync_button_disabled_states(commands);
                }
            }
            Self::ScrollArea(scroll_area) => {
                for child in &mut scroll_area.children {
                    child.sync_button_disabled_states(commands);
                }
            }
            Self::ListDialog(list_dialog) => {
                let enabled_states = dialog_button_enabled_states(
                    &list_dialog.buttons,
                    commands,
                    |id, command, clip| list_dialog.command_enabled_for(id, command, clip),
                );
                sync_dialog_buttons(&mut list_dialog.buttons, enabled_states);
            }
            Self::CommandPalette(command_palette) => {
                let enabled_states = dialog_button_enabled_states(
                    &command_palette.buttons,
                    commands,
                    |id, command, clip| command_palette.command_enabled_for(id, command, clip),
                );
                sync_dialog_buttons(&mut command_palette.buttons, enabled_states);
            }
            Self::ColorDialog(color_dialog) => {
                let enabled_states = dialog_button_enabled_states(
                    &color_dialog.buttons,
                    commands,
                    |id, command, clip| color_dialog.command_enabled_for(id, command, clip),
                );
                sync_dialog_buttons(&mut color_dialog.buttons, enabled_states);
            }
            Self::SpecialCharDialog(special_char_dialog) => {
                let enabled_states = dialog_button_enabled_states(
                    &special_char_dialog.buttons,
                    commands,
                    |id, command, clip| special_char_dialog.command_enabled_for(id, command, clip),
                );
                sync_dialog_buttons(&mut special_char_dialog.buttons, enabled_states);
            }
            Self::FileDialog(file_dialog) => {
                let enabled_states = dialog_button_enabled_states(
                    &file_dialog.buttons,
                    commands,
                    |id, command, clip| file_dialog.command_enabled_for(id, command, clip),
                );
                sync_dialog_buttons(&mut file_dialog.buttons, enabled_states);
            }
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                let enabled_states = dialog_button_enabled_states(
                    &change_directory_dialog.buttons,
                    commands,
                    |id, command, clip| {
                        change_directory_dialog.command_enabled_for(id, command, clip)
                    },
                );
                sync_dialog_buttons(&mut change_directory_dialog.buttons, enabled_states);
            }
            Self::BrowseButton(button) => button.set_disabled(!commands.contains(button.command())),
            Self::Button(button) => button.set_disabled(!commands.contains(button.command())),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => {}
        }
    }

    pub(super) fn contains_clock_view(&self) -> bool {
        match self {
            Self::ClockView(_) => true,
            Self::Window(window) => window.children.iter().any(WidgetNode::contains_clock_view),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .any(WidgetNode::contains_clock_view),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .any(WidgetNode::contains_clock_view),
            Self::Tab(tab) => tab
                .active_page_ref()
                .is_some_and(|page| page.children.iter().any(WidgetNode::contains_clock_view)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .any(WidgetNode::contains_clock_view),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .any(WidgetNode::contains_clock_view),
            Self::ListDialog(_) => false,
            Self::CommandPalette(_) => false,
            Self::ColorDialog(_) => false,
            Self::SpecialCharDialog(_) => false,
            Self::FileDialog(_) => false,
            Self::ChangeDirectoryDialog(_) => false,
            Self::Editor(_) | Self::FileEditor(_) | Self::EditWindow(_) => false,
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => false,
        }
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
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
            Self::TimedDialog(dialog) => dialog.contains_id(id),
            Self::Tab(tab) => tab.contains_id(id),
            Self::BorderBox(border_box) => border_box.contains_id(id),
            Self::ScrollArea(scroll_area) => scroll_area.contains_id(id),
            Self::ListDialog(list_dialog) => list_dialog.contains_id(id),
            Self::CommandPalette(command_palette) => command_palette.contains_id(id),
            Self::ColorDialog(color_dialog) => color_dialog.contains_id(id),
            Self::SpecialCharDialog(special_char_dialog) => special_char_dialog.contains_id(id),
            Self::FileDialog(file_dialog) => file_dialog.contains_id(id),
            Self::ChangeDirectoryDialog(change_directory_dialog) => {
                change_directory_dialog.contains_id(id)
            }
            Self::Editor(_) | Self::FileEditor(_) => false,
            Self::EditWindow(edit_window) => edit_window.contains_id(id),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::TimedDialogText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => false,
        }
    }

    pub(super) fn contains_active_id(&self, id: WidgetId) -> bool {
        if self.is_hidden_window_shell() {
            return false;
        }
        if self.id() == id {
            return true;
        }
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .any(|child| child.contains_active_id(id)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .any(|child| child.contains_active_id(id)),
            Self::TimedDialog(dialog) => dialog
                .dialog
                .window
                .children
                .iter()
                .any(|child| child.contains_active_id(id)),
            Self::Tab(tab) => tab.active_page_ref().is_some_and(|page| {
                page.children
                    .iter()
                    .any(|child| child.contains_active_id(id))
            }),
            Self::BorderBox(box_) => box_
                .children
                .iter()
                .any(|child| child.contains_active_id(id)),
            Self::ScrollArea(area) => area
                .children
                .iter()
                .any(|child| child.contains_active_id(id)),
            _ => self.contains_id(id),
        }
    }

    pub(super) fn contains_live_timer(&self) -> bool {
        match self {
            Self::TimedDialog(dialog) => dialog.has_live_timer(),
            Self::TimedDialogText(text) => text.has_live_timer(),
            Self::Window(window) => window.children.iter().any(WidgetNode::contains_live_timer),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .any(WidgetNode::contains_live_timer),
            Self::Tab(tab) => tab
                .active_page_ref()
                .is_some_and(|page| page.children.iter().any(WidgetNode::contains_live_timer)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .any(WidgetNode::contains_live_timer),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .any(WidgetNode::contains_live_timer),
            Self::ListDialog(_) => false,
            Self::CommandPalette(_) => false,
            Self::ColorDialog(_) => false,
            Self::SpecialCharDialog(_) => false,
            Self::FileDialog(_) | Self::ChangeDirectoryDialog(_) => false,
            Self::Editor(_) | Self::FileEditor(_) | Self::EditWindow(_) => false,
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => false,
        }
    }

    pub(super) fn periodic_command(&self) -> Option<CommandId> {
        match self {
            Self::TimedDialog(dialog) => dialog.periodic_command(),
            Self::Window(window) => window
                .children
                .iter()
                .find_map(WidgetNode::periodic_command),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(WidgetNode::periodic_command),
            Self::Tab(tab) => tab
                .active_page_ref()
                .and_then(|page| page.children.iter().find_map(WidgetNode::periodic_command)),
            Self::BorderBox(border_box) => border_box
                .children
                .iter()
                .find_map(WidgetNode::periodic_command),
            Self::ScrollArea(scroll_area) => scroll_area
                .children
                .iter()
                .find_map(WidgetNode::periodic_command),
            Self::ListDialog(_) => None,
            Self::CommandPalette(_) => None,
            Self::ColorDialog(_) => None,
            Self::SpecialCharDialog(_) => None,
            Self::TimedDialogText(_)
            | Self::FileDialog(_)
            | Self::ChangeDirectoryDialog(_)
            | Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::ParamText(_)
            | Self::ColoredText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::IntegerInput(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::FilterInput(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditableListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => None,
        }
    }
}
