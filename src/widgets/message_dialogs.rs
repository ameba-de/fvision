//! Standard message and input dialog builders.

use crate::core::{CM_CANCEL, CM_NO, CM_OK, CM_YES, CommandId, PaletteFamily, Rect};

use super::text::marked_text_width;
use super::{
    Button, ButtonRole, Dialog, HelpContext, InputLine, Label, MF_CANCEL_BUTTON, MF_CONFIRMATION,
    MF_ERROR, MF_INFORMATION, MF_NO_BUTTON, MF_OK_BUTTON, MF_YES_BUTTON, MessageBoxOptions,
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
            bits if bits == MF_ERROR.bits() => &self.error_title,
            bits if bits == MF_INFORMATION.bits() => &self.information_title,
            bits if bits == MF_CONFIRMATION.bits() => &self.confirmation_title,
            _ => &self.warning_title,
        }
    }
}

pub(super) fn message_box_buttons(
    options: MessageBoxOptions,
    captions: &MessageBoxCaptions,
) -> Vec<(String, CommandId, ButtonRole)> {
    let mut buttons = Vec::new();
    if (options & MF_YES_BUTTON) != 0 {
        buttons.push((captions.yes.clone(), CM_YES, ButtonRole::Normal));
    }
    if (options & MF_NO_BUTTON) != 0 {
        buttons.push((captions.no.clone(), CM_NO, ButtonRole::Normal));
    }
    if (options & MF_OK_BUTTON) != 0 {
        buttons.push((captions.ok.clone(), CM_OK, ButtonRole::Normal));
    }
    if (options & MF_CANCEL_BUTTON) != 0 {
        buttons.push((captions.cancel.clone(), CM_CANCEL, ButtonRole::Cancel));
    }
    buttons
}

pub(super) fn centered_button_row_start<T>(dialog_width: u16, button_labels: &[T]) -> i32 {
    let total_width = button_labels.iter().map(|_| 10_i32).sum::<i32>()
        + ((button_labels.len().saturating_sub(1)) as i32 * 2);
    (dialog_width as i32 - total_width).max(0) / 2
}

/// A builder-style wrapper for FV's standard `MessageBox` dialogs.
///
/// Rust keeps this as a dialog wrapper rather than a global function so
/// applications can insert it into the retained tree using the same modal
/// command flow as the rest of the toolkit.
#[derive(Debug, Clone)]
pub struct MessageBox {
    dialog: Dialog,
    options: MessageBoxOptions,
}

impl MessageBox {
    const MESSAGE_OFFSET: u64 = 1;
    const BUTTON_BASE_OFFSET: u64 = 10;

    #[must_use]
    pub fn new(id: WidgetId, message: impl Into<String>, options: MessageBoxOptions) -> Self {
        Self::with_bounds(id, Rect::new(0, 0, 40, 9), message, options)
    }

    #[must_use]
    pub fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        message: impl Into<String>,
        options: MessageBoxOptions,
    ) -> Self {
        Self::with_widget_ids(
            id,
            bounds,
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
        Self::with_widget_ids(
            id,
            Rect::new(0, 0, 40, 9),
            message_id,
            button_id_base,
            message,
            options,
        )
    }

    #[must_use]
    pub fn with_widget_ids(
        id: WidgetId,
        bounds: Rect,
        message_id: WidgetId,
        button_id_base: WidgetId,
        message: impl Into<String>,
        options: MessageBoxOptions,
    ) -> Self {
        let captions = MessageBoxCaptions::default();
        let mut dialog = Dialog::new(id, captions.title_for(options), bounds);
        let message_bounds = Rect::new(
            3,
            2,
            bounds.size.width.saturating_sub(5),
            bounds.size.height.saturating_sub(5),
        );
        dialog.push_child(StaticText::new(message_id, message_bounds, message).into());

        let buttons = message_box_buttons(options, &captions);
        // Child coordinates are relative to the inner dialog content area, so
        // the FV helper row must sit one line higher than the raw Pascal
        // `Size.Y - 3` formula to keep the full button body and shadow visible.
        let button_y = bounds.size.height as i32 - 4;
        let button_labels = buttons
            .iter()
            .map(|(label, _, _)| label.as_str())
            .collect::<Vec<_>>();
        let mut button_x = centered_button_row_start(bounds.size.width, &button_labels);
        for (index, (label, command, role)) in buttons.into_iter().enumerate() {
            let id = WidgetId::new(button_id_base.0 + index as u64);
            let mut button = Button::new(id, Rect::new(button_x, button_y, 10, 2), label, command)
                .with_role(role);
            if role == ButtonRole::Cancel {
                button = button.cancel();
            }
            dialog.push_child(button.into());
            button_x += 12;
        }

        Self { dialog, options }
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
        for child in &mut self.dialog.window.children {
            if let WidgetNode::Button(button) = child {
                match button.command() {
                    CM_YES => button.label = captions.yes.clone(),
                    CM_NO => button.label = captions.no.clone(),
                    CM_OK => button.label = captions.ok.clone(),
                    CM_CANCEL => button.label = captions.cancel.clone(),
                    _ => {}
                }
            }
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

/// A builder-style wrapper for FV's standard `InputBox` helper.
///
/// This keeps the Pascal "quick prompt dialog" convenience while still using
/// the ordinary `Dialog`, `InputLine`, and `Button` widgets underneath.
#[derive(Debug, Clone)]
pub struct InputBox {
    dialog: Dialog,
    input_id: WidgetId,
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
        Self::with_bounds(id, Rect::new(0, 0, 60, 8), title, label, limit)
    }

    #[must_use]
    pub fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        title: impl Into<String>,
        label: impl Into<String>,
        limit: usize,
    ) -> Self {
        Self::with_widget_ids(
            id,
            bounds,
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
        Self::with_widget_ids(
            id,
            Rect::new(0, 0, 60, 8),
            label_id,
            input_id,
            button_id_base,
            title,
            label,
            limit,
        )
    }

    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn with_widget_ids(
        id: WidgetId,
        bounds: Rect,
        label_id: WidgetId,
        input_id: WidgetId,
        button_id_base: WidgetId,
        title: impl Into<String>,
        label: impl Into<String>,
        limit: usize,
    ) -> Self {
        let title = title.into();
        let label = label.into();
        let label_width = marked_text_width(&label) as i32;
        let mut dialog = Dialog::new(id, title, bounds);

        let input = InputLine::new(
            input_id,
            Rect::new(
                4 + label_width,
                2,
                bounds
                    .size
                    .width
                    .saturating_sub((7 + label_width.max(0)) as u16),
                1,
            ),
            limit,
        );
        dialog.push_child(input.into());
        dialog.push_child(
            Label::new(
                label_id,
                Rect::new(2, 2, (1 + label_width.max(0)) as u16, 1),
                label,
            )
            .with_link(input_id)
            .into(),
        );

        let button_y = bounds.size.height as i32 - 4;
        let captions = InputBoxCaptions::default();
        dialog.push_child(
            Button::new(
                button_id_base,
                Rect::new(bounds.size.width as i32 - 25, button_y, 10, 2),
                captions.ok.clone(),
                CM_OK,
            )
            .default()
            .into(),
        );
        dialog.push_child(
            Button::new(
                WidgetId::new(button_id_base.0 + 1),
                Rect::new(bounds.size.width as i32 - 13, button_y, 10, 2),
                captions.cancel.clone(),
                CM_CANCEL,
            )
            .cancel()
            .into(),
        );

        Self { dialog, input_id }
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
            if let WidgetNode::Button(button) = child {
                match button.command() {
                    CM_OK => button.label = captions.ok.clone(),
                    CM_CANCEL => button.label = captions.cancel.clone(),
                    _ => {}
                }
            }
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
