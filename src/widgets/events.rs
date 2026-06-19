use std::borrow::Cow;

use crate::core::CommandId;

use super::WidgetId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum EventResult {
    Ignored,
    Handled {
        focus: Option<WidgetId>,
        feedback: Option<FeedbackUpdate>,
        damage: Option<WidgetId>,
    },
    Command {
        command: CommandId,
        focus: Option<WidgetId>,
        feedback: Option<FeedbackUpdate>,
        damage: Option<WidgetId>,
        record_history: bool,
    },
}

impl EventResult {
    pub(super) const fn ignored() -> Self {
        Self::Ignored
    }

    pub(super) const fn handled() -> Self {
        Self::Handled {
            focus: None,
            feedback: None,
            damage: None,
        }
    }

    pub(super) const fn command(command: CommandId) -> Self {
        Self::Command {
            command,
            focus: None,
            feedback: None,
            damage: None,
            record_history: false,
        }
    }

    pub(super) fn with_record_history(self) -> Self {
        match self {
            Self::Command {
                command,
                focus,
                feedback,
                damage,
                ..
            } => Self::Command {
                command,
                focus,
                feedback,
                damage,
                record_history: true,
            },
            other => other,
        }
    }

    pub(super) fn with_focus(self, target: WidgetId) -> Self {
        match self {
            Self::Ignored => Self::Handled {
                focus: Some(target),
                feedback: None,
                damage: None,
            },
            Self::Handled {
                feedback, damage, ..
            } => Self::Handled {
                focus: Some(target),
                feedback,
                damage,
            },
            Self::Command {
                command,
                feedback,
                damage,
                record_history,
                ..
            } => Self::Command {
                command,
                focus: Some(target),
                feedback,
                damage,
                record_history,
            },
        }
    }

    pub(super) fn with_feedback(self, feedback: FeedbackUpdate) -> Self {
        match self {
            Self::Ignored => Self::Handled {
                focus: None,
                feedback: Some(feedback),
                damage: None,
            },
            Self::Handled { focus, damage, .. } => Self::Handled {
                focus,
                feedback: Some(feedback),
                damage,
            },
            Self::Command {
                command,
                focus,
                damage,
                record_history,
                ..
            } => Self::Command {
                command,
                focus,
                feedback: Some(feedback),
                damage,
                record_history,
            },
        }
    }

    pub(super) fn with_damage(self, target: WidgetId) -> Self {
        match self {
            Self::Ignored => Self::Handled {
                focus: None,
                feedback: None,
                damage: Some(target),
            },
            Self::Handled {
                focus, feedback, ..
            } => Self::Handled {
                focus,
                feedback,
                damage: Some(target),
            },
            Self::Command {
                command,
                focus,
                feedback,
                record_history,
                ..
            } => Self::Command {
                command,
                focus,
                feedback,
                damage: Some(target),
                record_history,
            },
        }
    }

    pub(super) const fn command_id(&self) -> Option<CommandId> {
        match self {
            Self::Command { command, .. } => Some(*command),
            Self::Ignored | Self::Handled { .. } => None,
        }
    }

    pub(super) const fn damage(&self) -> Option<WidgetId> {
        match self {
            Self::Handled { damage, .. } | Self::Command { damage, .. } => *damage,
            Self::Ignored => None,
        }
    }

    pub(super) const fn is_handled(&self) -> bool {
        !matches!(self, Self::Ignored)
    }

    pub(super) const fn focus(&self) -> Option<WidgetId> {
        match self {
            Self::Handled { focus, .. } | Self::Command { focus, .. } => *focus,
            Self::Ignored => None,
        }
    }

    pub(super) const fn feedback(&self) -> Option<&FeedbackUpdate> {
        match self {
            Self::Handled { feedback, .. } | Self::Command { feedback, .. } => feedback.as_ref(),
            Self::Ignored => None,
        }
    }

    pub(super) const fn should_record_history(&self) -> bool {
        match self {
            Self::Command { record_history, .. } => *record_history,
            Self::Ignored | Self::Handled { .. } => false,
        }
    }
}

/// Severity for generic application feedback.
///
/// This is kept separate from any one widget so the same signal can later
/// drive a status line, menu bar styling, dialogs, or logging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackLevel {
    Info,
    Warning,
    Error,
}

/// A generic feedback message emitted by widgets or containers.
///
/// The optional source lets the runtime clear stale feedback when the same
/// control becomes valid again, without assuming there is only one producer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feedback {
    source: Option<WidgetId>,
    level: FeedbackLevel,
    message: Cow<'static, str>,
}

impl Feedback {
    #[must_use]
    pub fn error(message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            source: None,
            level: FeedbackLevel::Error,
            message: message.into(),
        }
    }

    #[must_use]
    pub fn with_source(mut self, source: WidgetId) -> Self {
        self.source = Some(source);
        self
    }

    #[must_use]
    pub const fn source(&self) -> Option<WidgetId> {
        self.source
    }

    #[must_use]
    pub const fn level(&self) -> FeedbackLevel {
        self.level
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FeedbackUpdate {
    Set(Feedback),
    ClearFrom(WidgetId),
}
