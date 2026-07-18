use crate::core::CommandId;

fn command_set_slot(command: CommandId) -> (usize, u32) {
    let index = command.0 as usize;
    (index / 32, 1u32 << (index % 32))
}

pub(super) fn command_set_contains(
    command_set: &[u32],
    default_enabled: bool,
    command: CommandId,
) -> bool {
    let (word, mask) = command_set_slot(command);
    command_set
        .get(word)
        .is_some_and(|bits| (*bits & mask) != 0)
        || (word >= command_set.len() && default_enabled)
}

#[derive(Debug, Clone, Copy)]
pub(super) struct CommandContext<'a> {
    command_set: &'a [u32],
    default_enabled: bool,
    clipboard_available: bool,
}

impl<'a> CommandContext<'a> {
    pub(super) const fn new(
        command_set: &'a [u32],
        default_enabled: bool,
        clipboard_available: bool,
    ) -> Self {
        Self {
            command_set,
            default_enabled,
            clipboard_available,
        }
    }

    pub(super) fn contains(self, command: CommandId) -> bool {
        command_set_contains(self.command_set, self.default_enabled, command)
    }

    pub(super) const fn clipboard_available(self) -> bool {
        self.clipboard_available
    }
}

fn ensure_command_capacity(command_set: &mut Vec<u32>, command: CommandId, default_enabled: bool) {
    let (word, _) = command_set_slot(command);
    if command_set.len() <= word {
        command_set.resize(word + 1, if default_enabled { u32::MAX } else { 0 });
    }
}

pub(super) fn command_set_insert(
    command_set: &mut Vec<u32>,
    default_enabled: bool,
    command: CommandId,
) -> bool {
    ensure_command_capacity(command_set, command, default_enabled);
    let (word, mask) = command_set_slot(command);
    let slot = &mut command_set[word];
    let changed = (*slot & mask) == 0;
    *slot |= mask;
    changed
}

pub(super) fn command_set_remove(
    command_set: &mut Vec<u32>,
    default_enabled: bool,
    command: CommandId,
) -> bool {
    let (word, mask) = command_set_slot(command);
    if command_set.len() <= word {
        if !default_enabled {
            return false;
        }
        ensure_command_capacity(command_set, command, default_enabled);
    }
    let slot = &mut command_set[word];
    let changed = (*slot & mask) != 0;
    *slot &= !mask;
    changed
}

pub(super) fn default_command_set() -> Vec<u32> {
    Vec::new()
}

pub(super) const fn is_window_shell_command(command: CommandId) -> bool {
    matches!(
        command,
        CommandId::CLOSE
            | CommandId::HIDE
            | CommandId::ZOOM
            | CommandId::RESIZE
            | CommandId::NEXT
            | CommandId::PREV
    )
}

pub(super) const fn is_editor_command(command: CommandId) -> bool {
    matches!(
        command,
        CommandId::CUT | CommandId::COPY | CommandId::PASTE | CommandId::UNDO | CommandId::REDO
    )
}

pub(super) const fn is_file_editor_command(command: CommandId) -> bool {
    matches!(command, CommandId::SAVE | CommandId::SAVE_AS)
}
