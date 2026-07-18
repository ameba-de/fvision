use crate::core::{AxisSizePolicy, AxisSizeTarget, CommandId, LayoutInsets, PaletteFamily, Rect};

use super::{
    BorderBox, Button, ButtonRole, Dialog, HelpContext, StaticText, StatusDialogFlags, WidgetId,
    WidgetNode,
};

/// Translatable built-in button captions for FVision status dialogs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusDialogCaptions {
    pub cancel: String,
    pub pause: String,
    pub resume: String,
}

impl Default for StatusDialogCaptions {
    fn default() -> Self {
        Self {
            cancel: "Cancel".into(),
            pause: "~P~ause".into(),
            resume: "~R~esume".into(),
        }
    }
}

impl StatusDialogCaptions {
    #[must_use]
    pub fn with_cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }

    #[must_use]
    pub fn with_pause(mut self, label: impl Into<String>) -> Self {
        self.pause = label.into();
        self
    }

    #[must_use]
    pub fn with_resume(mut self, label: impl Into<String>) -> Self {
        self.resume = label.into();
        self
    }
}

/// A builder-style wrapper for FVision status dialogs.
///
/// This is a convenience constructor around [`Dialog`] rather than a separate
/// retained-tree primitive. Its buttons emit the standard FVision status
/// commands for command-oriented application workflows.
#[derive(Debug, Clone)]
pub struct StatusDialog {
    pub(super) dialog: Dialog,
    button_ids: Vec<(WidgetId, crate::core::CommandId)>,
    has_button_row: bool,
}

impl StatusDialog {
    const BUTTON_BASE_OFFSET: u64 = 20;

    #[must_use]
    pub fn new(id: WidgetId, title: impl Into<String>, flags: StatusDialogFlags) -> Self {
        Self::with_widget_ids(id, title, id.child(Self::BUTTON_BASE_OFFSET), flags)
    }

    #[must_use]
    pub fn with_widget_ids(
        id: WidgetId,
        title: impl Into<String>,
        button_id_base: WidgetId,
        flags: StatusDialogFlags,
    ) -> Self {
        let (button_row, button_ids) = Self::standard_button_row(
            id.child(101),
            button_id_base,
            flags,
            &StatusDialogCaptions::default(),
        );
        let has_button_row = button_row.is_some();
        let mut content = BorderBox::column(id.child(100))
            .with_padding(LayoutInsets::symmetric(1, 2))
            .with_spacing(1);
        if let Some(row) = button_row {
            content.push_weighted_spacer(id.child(102), 0, 1);
            content.push_child(row);
        }
        let mut dialog = Dialog::responsive(id, title)
            .with_width_policy(
                AxisSizePolicy::new(AxisSizeTarget::Percent(75))
                    .with_minimum(32)
                    .with_maximum(100),
            )
            .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Percent(50)).with_minimum(8))
            .with_viewport_margin(LayoutInsets::all(1))
            .with_child(content);
        dialog.resolve_within(Rect::new(0, 0, 80, 24));
        Self {
            dialog,
            button_ids,
            has_button_row,
        }
    }

    fn standard_button_row(
        row_id: WidgetId,
        button_id_base: WidgetId,
        flags: StatusDialogFlags,
        captions: &StatusDialogCaptions,
    ) -> (Option<BorderBox>, Vec<(WidgetId, crate::core::CommandId)>) {
        let mut labels = Vec::new();
        if (flags & StatusDialogFlags::CANCEL_BUTTON) != 0 {
            labels.push((
                captions.cancel.as_str(),
                CommandId::CANCEL,
                ButtonRole::Cancel,
            ));
        }
        if (flags & StatusDialogFlags::PAUSE_BUTTON) != 0 {
            labels.push((
                captions.pause.as_str(),
                CommandId::STATUS_PAUSE,
                ButtonRole::Normal,
            ));
        }
        if (flags & StatusDialogFlags::RESUME_BUTTON) != 0 {
            labels.push((
                captions.resume.as_str(),
                CommandId::STATUS_RESUME,
                ButtonRole::Normal,
            ));
        }
        if labels.is_empty() {
            return (None, Vec::new());
        }
        let mut row = BorderBox::row(row_id).with_spacing(2);
        row.push_weighted_spacer(row_id.child(1), 0, 1);
        let mut ids = Vec::with_capacity(labels.len());
        for (index, (label, command, role)) in labels.into_iter().enumerate() {
            let id = WidgetId::new(button_id_base.0 + index as u64);
            let mut button = Button::with_bounds(id, Rect::new(0, 0, 10, 2), label, command);
            if role == ButtonRole::Cancel {
                button = button.cancel();
            }
            row.push_child(button);
            ids.push((id, command));
        }
        row.push_weighted_spacer(row_id.child(2), 0, 1);
        (Some(row), ids)
    }

    #[must_use]
    pub fn with_child(mut self, child: impl Into<WidgetNode>) -> Self {
        if let Some(WidgetNode::BorderBox(content)) = self.dialog.window.children.first_mut() {
            let index = content
                .child_count()
                .saturating_sub(usize::from(self.has_button_row) * 2);
            content.insert_child(index, child);
            self.dialog
                .resolve_within(self.dialog.window.desktop_bounds);
        }
        self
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
    pub fn with_captions(mut self, captions: StatusDialogCaptions) -> Self {
        for (id, command) in &self.button_ids {
            let label = match *command {
                CommandId::CANCEL => &captions.cancel,
                CommandId::STATUS_PAUSE => &captions.pause,
                CommandId::STATUS_RESUME => &captions.resume,
                _ => continue,
            };
            for child in &mut self.dialog.window.children {
                child.set_button_label(*id, label);
                child.refresh_retained_layout();
            }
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

impl From<StatusDialog> for WidgetNode {
    fn from(value: StatusDialog) -> Self {
        WidgetNode::Dialog(value.dialog)
    }
}

/// A convenience status dialog with an explanatory static text block.
///
/// It extends [`StatusDialog`] with a message while retaining the ordinary
/// [`Dialog`] primitive underneath.
#[derive(Debug, Clone)]
pub struct StatusMessageDialog {
    pub(super) dialog: StatusDialog,
}

impl StatusMessageDialog {
    const MESSAGE_OFFSET: u64 = 1;

    #[must_use]
    pub fn new(
        id: WidgetId,
        title: impl Into<String>,
        flags: StatusDialogFlags,
        message: impl Into<String>,
    ) -> Self {
        Self::with_widget_ids(
            id,
            title,
            id.child(StatusDialog::BUTTON_BASE_OFFSET),
            flags,
            id.child(Self::MESSAGE_OFFSET),
            message,
        )
    }

    #[must_use]
    pub fn with_widget_ids(
        id: WidgetId,
        title: impl Into<String>,
        button_id_base: WidgetId,
        flags: StatusDialogFlags,
        message_id: WidgetId,
        message: impl Into<String>,
    ) -> Self {
        let dialog = StatusDialog::with_widget_ids(id, title, button_id_base, flags).with_child(
            StaticText::with_bounds(message_id, Rect::default(), message),
        );
        Self { dialog }
    }

    #[must_use]
    pub fn with_child(mut self, child: impl Into<WidgetNode>) -> Self {
        self.dialog = self.dialog.with_child(child);
        self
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
    pub fn with_captions(mut self, captions: StatusDialogCaptions) -> Self {
        self.dialog = self.dialog.with_captions(captions);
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

impl From<StatusMessageDialog> for WidgetNode {
    fn from(value: StatusMessageDialog) -> Self {
        value.dialog.into()
    }
}
