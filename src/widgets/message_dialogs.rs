//! Standard message and input dialog builders.

use crate::core::{
    AxisConstraints, AxisSizePolicy, AxisSizeTarget, CommandId, LayoutChildOptions, LayoutInsets,
    PaletteFamily, Rect, SizeConstraints,
};

use super::{
    BorderBox, Button, ButtonRole, Dialog, HelpContext, InputLine, Label, MessageBoxOptions,
    StaticText, WidgetId, WidgetNode,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageBoxCaptions {
    pub warning_title: String,
    pub error_title: String,
    pub information_title: String,
    pub confirmation_title: String,
    pub yes: String,
    pub no: String,
    pub ok: String,
    pub cancel: String,
}

impl Default for MessageBoxCaptions {
    fn default() -> Self {
        Self {
            warning_title: "Warning".into(),
            error_title: "Error".into(),
            information_title: "Information".into(),
            confirmation_title: "Confirm".into(),
            yes: "~Y~es".into(),
            no: "~N~o".into(),
            ok: "~O~K".into(),
            cancel: "Cancel".into(),
        }
    }
}

impl MessageBoxCaptions {
    #[must_use]
    pub fn with_warning_title(mut self, title: impl Into<String>) -> Self {
        self.warning_title = title.into();
        self
    }

    #[must_use]
    pub fn with_error_title(mut self, title: impl Into<String>) -> Self {
        self.error_title = title.into();
        self
    }

    #[must_use]
    pub fn with_information_title(mut self, title: impl Into<String>) -> Self {
        self.information_title = title.into();
        self
    }

    #[must_use]
    pub fn with_confirmation_title(mut self, title: impl Into<String>) -> Self {
        self.confirmation_title = title.into();
        self
    }

    #[must_use]
    pub fn with_yes(mut self, label: impl Into<String>) -> Self {
        self.yes = label.into();
        self
    }

    #[must_use]
    pub fn with_no(mut self, label: impl Into<String>) -> Self {
        self.no = label.into();
        self
    }

    #[must_use]
    pub fn with_ok(mut self, label: impl Into<String>) -> Self {
        self.ok = label.into();
        self
    }

    #[must_use]
    pub fn with_cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }

    pub(super) fn title_for(&self, options: MessageBoxOptions) -> &str {
        match options.bits() & 0x0003 {
            bits if bits == MessageBoxOptions::ERROR.bits() => &self.error_title,
            bits if bits == MessageBoxOptions::INFORMATION.bits() => &self.information_title,
            bits if bits == MessageBoxOptions::CONFIRMATION.bits() => &self.confirmation_title,
            _ => &self.warning_title,
        }
    }
}

pub(super) fn message_box_buttons(
    options: MessageBoxOptions,
    captions: &MessageBoxCaptions,
) -> Vec<(String, CommandId, ButtonRole)> {
    let mut buttons = Vec::new();
    if (options & MessageBoxOptions::YES_BUTTON) != 0 {
        buttons.push((captions.yes.clone(), CommandId::YES, ButtonRole::Normal));
    }
    if (options & MessageBoxOptions::NO_BUTTON) != 0 {
        buttons.push((captions.no.clone(), CommandId::NO, ButtonRole::Normal));
    }
    if (options & MessageBoxOptions::OK_BUTTON) != 0 {
        buttons.push((captions.ok.clone(), CommandId::OK, ButtonRole::Normal));
    }
    if (options & MessageBoxOptions::CANCEL_BUTTON) != 0 {
        buttons.push((
            captions.cancel.clone(),
            CommandId::CANCEL,
            ButtonRole::Cancel,
        ));
    }
    buttons
}

/// A builder-style wrapper for FVision's standard `MessageBox` dialogs.
///
/// Rust keeps this as a dialog wrapper rather than a global function so
/// applications can insert it into the retained tree using the same modal
/// command flow as the rest of the toolkit.
#[derive(Debug, Clone)]
pub struct MessageBox {
    dialog: Dialog,
    options: MessageBoxOptions,
    button_ids: Vec<(WidgetId, CommandId)>,
}

impl MessageBox {
    const MESSAGE_OFFSET: u64 = 1;
    const BUTTON_BASE_OFFSET: u64 = 10;

    #[must_use]
    pub fn new(id: WidgetId, message: impl Into<String>, options: MessageBoxOptions) -> Self {
        Self::with_widget_ids(
            id,
            id.child(Self::MESSAGE_OFFSET),
            id.child(Self::BUTTON_BASE_OFFSET),
            message,
            options,
        )
    }

    #[must_use]
    pub fn new_with_widget_ids(
        id: WidgetId,
        message_id: WidgetId,
        button_id_base: WidgetId,
        message: impl Into<String>,
        options: MessageBoxOptions,
    ) -> Self {
        Self::with_widget_ids(id, message_id, button_id_base, message, options)
    }

    #[must_use]
    pub fn with_widget_ids(
        id: WidgetId,
        message_id: WidgetId,
        button_id_base: WidgetId,
        message: impl Into<String>,
        options: MessageBoxOptions,
    ) -> Self {
        let captions = MessageBoxCaptions::default();
        let mut content = BorderBox::column(id.child(100))
            .with_padding(LayoutInsets::symmetric(1, 2))
            .with_spacing(1);
        content.push_child(StaticText::with_bounds(
            message_id,
            Rect::default(),
            message,
        ));

        let buttons = message_box_buttons(options, &captions);
        // Child coordinates are relative to the inner dialog content area. The
        // row leaves enough room for the complete button body and shadow.
        let mut row = BorderBox::row(id.child(101)).with_spacing(2);
        row.push_weighted_spacer(id.child(102), 0, 1);
        let mut button_ids = Vec::with_capacity(buttons.len());
        for (index, (label, command, role)) in buttons.into_iter().enumerate() {
            let id = WidgetId::new(button_id_base.0 + index as u64);
            let mut button =
                Button::with_bounds(id, Rect::new(0, 0, 10, 2), label, command).with_role(role);
            if role == ButtonRole::Cancel {
                button = button.cancel();
            }
            row.push_layout_child(
                button,
                LayoutChildOptions::default().with_constraints(SizeConstraints::new(
                    AxisConstraints::fixed(10),
                    AxisConstraints::fixed(2),
                )),
            );
            button_ids.push((id, command));
        }
        row.push_weighted_spacer(id.child(103), 0, 1);
        content.push_child(row);
        let mut dialog = Dialog::responsive(id, captions.title_for(options))
            .with_width_policy(
                AxisSizePolicy::new(AxisSizeTarget::Cells(40))
                    .with_minimum(28)
                    .with_maximum(60),
            )
            .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Content).with_minimum(9))
            .with_viewport_margin(LayoutInsets::all(1))
            .with_child(content);
        dialog.resolve_within(Rect::new(0, 0, 80, 24));

        Self {
            dialog,
            options,
            button_ids,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.dialog.id()
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.dialog.title()
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.dialog = self.dialog.with_title(title);
        self
    }

    #[must_use]
    pub fn with_captions(mut self, captions: MessageBoxCaptions) -> Self {
        self.dialog = self.dialog.with_title(captions.title_for(self.options));
        for (id, command) in &self.button_ids {
            let label = match *command {
                CommandId::YES => &captions.yes,
                CommandId::NO => &captions.no,
                CommandId::OK => &captions.ok,
                CommandId::CANCEL => &captions.cancel,
                _ => continue,
            };
            for child in &mut self.dialog.window.children {
                child.set_button_label(*id, label);
            }
        }
        for child in &mut self.dialog.window.children {
            child.refresh_retained_layout();
        }
        self
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.dialog.bounds()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.dialog = self.dialog.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.dialog = self.dialog.with_palette_family(family);
        self
    }
}

impl From<MessageBox> for WidgetNode {
    fn from(value: MessageBox) -> Self {
        WidgetNode::Dialog(value.dialog)
    }
}

/// A builder-style wrapper for FVision's standard `InputBox` helper.
///
/// It provides a concise prompt flow using ordinary [`Dialog`], [`InputLine`],
/// and [`Button`] widgets underneath.
#[derive(Debug, Clone)]
pub struct InputBox {
    dialog: Dialog,
    input_id: WidgetId,
    ok_id: WidgetId,
    cancel_id: WidgetId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputBoxCaptions {
    pub ok: String,
    pub cancel: String,
}

impl Default for InputBoxCaptions {
    fn default() -> Self {
        Self {
            ok: "~O~K".into(),
            cancel: "Cancel".into(),
        }
    }
}

impl InputBoxCaptions {
    #[must_use]
    pub fn with_ok(mut self, label: impl Into<String>) -> Self {
        self.ok = label.into();
        self
    }

    #[must_use]
    pub fn with_cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }
}

impl InputBox {
    const LABEL_OFFSET: u64 = 1;
    const INPUT_OFFSET: u64 = 2;
    const BUTTON_BASE_OFFSET: u64 = 10;

    #[must_use]
    pub fn new(
        id: WidgetId,
        title: impl Into<String>,
        label: impl Into<String>,
        limit: usize,
    ) -> Self {
        Self::with_widget_ids(
            id,
            id.child(Self::LABEL_OFFSET),
            id.child(Self::INPUT_OFFSET),
            id.child(Self::BUTTON_BASE_OFFSET),
            title,
            label,
            limit,
        )
    }

    #[must_use]
    pub fn new_with_widget_ids(
        id: WidgetId,
        label_id: WidgetId,
        input_id: WidgetId,
        button_id_base: WidgetId,
        title: impl Into<String>,
        label: impl Into<String>,
        limit: usize,
    ) -> Self {
        Self::with_widget_ids(id, label_id, input_id, button_id_base, title, label, limit)
    }

    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn with_widget_ids(
        id: WidgetId,
        label_id: WidgetId,
        input_id: WidgetId,
        button_id_base: WidgetId,
        title: impl Into<String>,
        label: impl Into<String>,
        limit: usize,
    ) -> Self {
        let mut content = BorderBox::column(id.child(100))
            .with_padding(LayoutInsets::symmetric(1, 2))
            .with_spacing(1);
        let mut field_row = BorderBox::row(id.child(101)).with_spacing(1);
        field_row
            .push_child(Label::with_bounds(label_id, Rect::default(), label).with_link(input_id));
        field_row.push_child(InputLine::with_bounds(
            input_id,
            Rect::new(0, 0, 20, 1),
            limit,
        ));
        content.push_child(field_row);

        let captions = InputBoxCaptions::default();
        let ok_id = button_id_base;
        let cancel_id = WidgetId::new(button_id_base.0 + 1);
        let mut button_row = BorderBox::row(id.child(102)).with_spacing(2);
        button_row.push_weighted_spacer(id.child(103), 0, 1);
        button_row.push_child(
            Button::with_bounds(
                ok_id,
                Rect::new(0, 0, 10, 2),
                captions.ok.clone(),
                CommandId::OK,
            )
            .default(),
        );
        button_row.push_child(
            Button::with_bounds(
                cancel_id,
                Rect::new(0, 0, 10, 2),
                captions.cancel.clone(),
                CommandId::CANCEL,
            )
            .cancel(),
        );
        content.push_child(button_row);
        let mut dialog = Dialog::responsive(id, title)
            .with_width_policy(
                AxisSizePolicy::new(AxisSizeTarget::Cells(60))
                    .with_minimum(30)
                    .with_maximum(120),
            )
            .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Content).with_minimum(8))
            .with_viewport_margin(LayoutInsets::all(1))
            .with_child(content);
        dialog.resolve_within(Rect::new(0, 0, 80, 24));

        Self {
            dialog,
            input_id,
            ok_id,
            cancel_id,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.dialog.id()
    }

    #[must_use]
    pub const fn input_id(&self) -> WidgetId {
        self.input_id
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.dialog.title()
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.dialog = self.dialog.with_title(title);
        self
    }

    #[must_use]
    pub fn with_captions(mut self, captions: InputBoxCaptions) -> Self {
        for child in &mut self.dialog.window.children {
            child.set_button_label(self.ok_id, &captions.ok);
            child.set_button_label(self.cancel_id, &captions.cancel);
            child.refresh_retained_layout();
        }
        self
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.dialog.bounds()
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        for child in &mut self.dialog.window.children {
            let _ = child.set_input_line_text(self.input_id, &text);
        }
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.dialog = self.dialog.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.dialog = self.dialog.with_palette_family(family);
        self
    }
}

impl From<InputBox> for WidgetNode {
    fn from(value: InputBox) -> Self {
        WidgetNode::Dialog(value.dialog)
    }
}
