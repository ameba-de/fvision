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
    /// Standard status-dialog button flags.
    pub struct StatusDialogFlags
);

impl StatusDialogFlags {
    pub const CANCEL_BUTTON: Self = Self::from_bits_retain(0x0001);
    pub const PAUSE_BUTTON: Self = Self::from_bits_retain(0x0002);
    pub const RESUME_BUTTON: Self = Self::from_bits_retain(0x0004);
    pub const ALL_BUTTONS: Self = Self::from_bits_retain(
        Self::CANCEL_BUTTON.bits() | Self::PAUSE_BUTTON.bits() | Self::RESUME_BUTTON.bits(),
    );
}

define_option_flags!(
    /// Standard message-box option flags.
    pub struct MessageBoxOptions
);

impl MessageBoxOptions {
    pub const WARNING: Self = Self::from_bits_retain(0x0000);
    pub const ERROR: Self = Self::from_bits_retain(0x0001);
    pub const INFORMATION: Self = Self::from_bits_retain(0x0002);
    pub const CONFIRMATION: Self = Self::from_bits_retain(0x0003);
    pub const YES_BUTTON: Self = Self::from_bits_retain(0x0100);
    pub const NO_BUTTON: Self = Self::from_bits_retain(0x0200);
    pub const OK_BUTTON: Self = Self::from_bits_retain(0x0400);
    pub const CANCEL_BUTTON: Self = Self::from_bits_retain(0x0800);
    pub const YES_NO_CANCEL: Self = Self::from_bits_retain(
        Self::YES_BUTTON.bits() | Self::NO_BUTTON.bits() | Self::CANCEL_BUTTON.bits(),
    );
    pub const OK_CANCEL: Self =
        Self::from_bits_retain(Self::OK_BUTTON.bits() | Self::CANCEL_BUTTON.bits());
}

define_option_flags!(
    /// Standard FVision list-dialog option flags.
    pub struct ListDialogOptions
);

impl ListDialogOptions {
    pub const NEW: Self = Self::from_bits_retain(0x0001);
    pub const EDIT: Self = Self::from_bits_retain(0x0002);
    pub const DELETE: Self = Self::from_bits_retain(0x0004);
    pub const NEW_EDIT_DELETE: Self =
        Self::from_bits_retain(Self::NEW.bits() | Self::EDIT.bits() | Self::DELETE.bits());
    pub const HELP: Self = Self::from_bits_retain(0x0008);
    pub const ALL_BUTTONS: Self = Self::from_bits_retain(
        Self::NEW.bits() | Self::EDIT.bits() | Self::DELETE.bits() | Self::HELP.bits(),
    );
    pub const NO_SCROLLBAR: Self = Self::from_bits_retain(0x0100);
}

define_option_flags!(
    /// Standard FVision file-dialog option flags.
    pub struct FileDialogOptions
);

impl FileDialogOptions {
    pub const OK_BUTTON: Self = Self::from_bits_retain(0x0001);
    pub const OPEN_BUTTON: Self = Self::from_bits_retain(0x0002);
    pub const REPLACE_BUTTON: Self = Self::from_bits_retain(0x0004);
    pub const CLEAR_BUTTON: Self = Self::from_bits_retain(0x0008);
    pub const HELP_BUTTON: Self = Self::from_bits_retain(0x0010);
    pub const NO_LOAD_DIR: Self = Self::from_bits_retain(0x0100);
}

#[cfg(test)]
mod tests {
    use super::{FileDialogOptions, ListDialogOptions, MessageBoxOptions, StatusDialogFlags};

    #[test]
    fn associated_option_values_are_stable() {
        assert_eq!(StatusDialogFlags::CANCEL_BUTTON.bits(), 0x0001);
        assert_eq!(StatusDialogFlags::PAUSE_BUTTON.bits(), 0x0002);
        assert_eq!(StatusDialogFlags::RESUME_BUTTON.bits(), 0x0004);
        assert_eq!(StatusDialogFlags::ALL_BUTTONS.bits(), 0x0007);

        assert_eq!(MessageBoxOptions::WARNING.bits(), 0x0000);
        assert_eq!(MessageBoxOptions::ERROR.bits(), 0x0001);
        assert_eq!(MessageBoxOptions::INFORMATION.bits(), 0x0002);
        assert_eq!(MessageBoxOptions::CONFIRMATION.bits(), 0x0003);
        assert_eq!(MessageBoxOptions::YES_BUTTON.bits(), 0x0100);
        assert_eq!(MessageBoxOptions::NO_BUTTON.bits(), 0x0200);
        assert_eq!(MessageBoxOptions::OK_BUTTON.bits(), 0x0400);
        assert_eq!(MessageBoxOptions::CANCEL_BUTTON.bits(), 0x0800);
        assert_eq!(MessageBoxOptions::YES_NO_CANCEL.bits(), 0x0B00);
        assert_eq!(MessageBoxOptions::OK_CANCEL.bits(), 0x0C00);

        assert_eq!(ListDialogOptions::NEW.bits(), 0x0001);
        assert_eq!(ListDialogOptions::EDIT.bits(), 0x0002);
        assert_eq!(ListDialogOptions::DELETE.bits(), 0x0004);
        assert_eq!(ListDialogOptions::NEW_EDIT_DELETE.bits(), 0x0007);
        assert_eq!(ListDialogOptions::HELP.bits(), 0x0008);
        assert_eq!(ListDialogOptions::ALL_BUTTONS.bits(), 0x000F);
        assert_eq!(ListDialogOptions::NO_SCROLLBAR.bits(), 0x0100);

        assert_eq!(FileDialogOptions::OK_BUTTON.bits(), 0x0001);
        assert_eq!(FileDialogOptions::OPEN_BUTTON.bits(), 0x0002);
        assert_eq!(FileDialogOptions::REPLACE_BUTTON.bits(), 0x0004);
        assert_eq!(FileDialogOptions::CLEAR_BUTTON.bits(), 0x0008);
        assert_eq!(FileDialogOptions::HELP_BUTTON.bits(), 0x0010);
        assert_eq!(FileDialogOptions::NO_LOAD_DIR.bits(), 0x0100);
    }
}
