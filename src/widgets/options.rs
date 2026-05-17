macro_rules! define_option_flags {
    ($(#[$meta:meta])* pub struct $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name(u32);

        impl $name {
            #[must_use]
            pub const fn empty() -> Self {
                Self(0)
            }

            #[must_use]
            pub const fn from_bits_retain(bits: u32) -> Self {
                Self(bits)
            }

            #[must_use]
            pub const fn bits(self) -> u32 {
                self.0
            }

            #[must_use]
            pub const fn contains(self, flag: Self) -> bool {
                (self.0 & flag.0) == flag.0
            }

            #[must_use]
            pub const fn intersects(self, flag: Self) -> bool {
                (self.0 & flag.0) != 0
            }
        }

        impl std::ops::BitOr for $name {
            type Output = Self;

            fn bitor(self, rhs: Self) -> Self::Output {
                Self(self.0 | rhs.0)
            }
        }

        impl std::ops::BitOrAssign for $name {
            fn bitor_assign(&mut self, rhs: Self) {
                self.0 |= rhs.0;
            }
        }

        impl std::ops::BitAnd for $name {
            type Output = u32;

            fn bitand(self, rhs: Self) -> Self::Output {
                self.0 & rhs.0
            }
        }

        impl std::ops::BitAnd<u32> for $name {
            type Output = u32;

            fn bitand(self, rhs: u32) -> Self::Output {
                self.0 & rhs
            }
        }
    };
}

define_option_flags!(
    /// Standard FV status-dialog button flags.
    ///
    /// These intentionally mirror the Pascal constants so higher-level helpers
    /// can stay close to the original API shape even though the Rust runtime
    /// uses a different internal event model.
    pub struct StatusDialogFlags
);

pub const SD_CANCEL_BUTTON: StatusDialogFlags = StatusDialogFlags::from_bits_retain(0x0001);
pub const SD_PAUSE_BUTTON: StatusDialogFlags = StatusDialogFlags::from_bits_retain(0x0002);
pub const SD_RESUME_BUTTON: StatusDialogFlags = StatusDialogFlags::from_bits_retain(0x0004);
pub const SD_ALL_BUTTONS: StatusDialogFlags = StatusDialogFlags::from_bits_retain(
    SD_CANCEL_BUTTON.bits() | SD_PAUSE_BUTTON.bits() | SD_RESUME_BUTTON.bits(),
);

define_option_flags!(
    /// Standard FV message-box option flags.
    ///
    /// These mirror `MsgBox` closely enough that classic Free Vision code
    /// reads naturally in Rust as well.
    pub struct MessageBoxOptions
);

pub const MF_WARNING: MessageBoxOptions = MessageBoxOptions::from_bits_retain(0x0000);
pub const MF_ERROR: MessageBoxOptions = MessageBoxOptions::from_bits_retain(0x0001);
pub const MF_INFORMATION: MessageBoxOptions = MessageBoxOptions::from_bits_retain(0x0002);
pub const MF_CONFIRMATION: MessageBoxOptions = MessageBoxOptions::from_bits_retain(0x0003);

/// Standard FV message-box button flags.
pub const MF_YES_BUTTON: MessageBoxOptions = MessageBoxOptions::from_bits_retain(0x0100);
pub const MF_NO_BUTTON: MessageBoxOptions = MessageBoxOptions::from_bits_retain(0x0200);
pub const MF_OK_BUTTON: MessageBoxOptions = MessageBoxOptions::from_bits_retain(0x0400);
pub const MF_CANCEL_BUTTON: MessageBoxOptions = MessageBoxOptions::from_bits_retain(0x0800);
pub const MF_YES_NO_CANCEL: MessageBoxOptions = MessageBoxOptions::from_bits_retain(
    MF_YES_BUTTON.bits() | MF_NO_BUTTON.bits() | MF_CANCEL_BUTTON.bits(),
);
pub const MF_OK_CANCEL: MessageBoxOptions =
    MessageBoxOptions::from_bits_retain(MF_OK_BUTTON.bits() | MF_CANCEL_BUTTON.bits());

define_option_flags!(
    /// Standard FV list-dialog option flags.
    pub struct ListDialogOptions
);

pub const LD_NEW: ListDialogOptions = ListDialogOptions::from_bits_retain(0x0001);
pub const LD_EDIT: ListDialogOptions = ListDialogOptions::from_bits_retain(0x0002);
pub const LD_DELETE: ListDialogOptions = ListDialogOptions::from_bits_retain(0x0004);
pub const LD_NEW_EDIT_DELETE: ListDialogOptions =
    ListDialogOptions::from_bits_retain(LD_NEW.bits() | LD_EDIT.bits() | LD_DELETE.bits());
pub const LD_HELP: ListDialogOptions = ListDialogOptions::from_bits_retain(0x0008);
pub const LD_ALL_BUTTONS: ListDialogOptions = ListDialogOptions::from_bits_retain(
    LD_NEW.bits() | LD_EDIT.bits() | LD_DELETE.bits() | LD_HELP.bits(),
);
pub const LD_NO_SCROLLBAR: ListDialogOptions = ListDialogOptions::from_bits_retain(0x0100);

define_option_flags!(
    /// Standard FV file-dialog option flags.
    pub struct FileDialogOptions
);

pub const FD_OK_BUTTON: FileDialogOptions = FileDialogOptions::from_bits_retain(0x0001);
pub const FD_OPEN_BUTTON: FileDialogOptions = FileDialogOptions::from_bits_retain(0x0002);
pub const FD_REPLACE_BUTTON: FileDialogOptions = FileDialogOptions::from_bits_retain(0x0004);
pub const FD_CLEAR_BUTTON: FileDialogOptions = FileDialogOptions::from_bits_retain(0x0008);
pub const FD_HELP_BUTTON: FileDialogOptions = FileDialogOptions::from_bits_retain(0x0010);
pub const FD_NO_LOAD_DIR: FileDialogOptions = FileDialogOptions::from_bits_retain(0x0100);
