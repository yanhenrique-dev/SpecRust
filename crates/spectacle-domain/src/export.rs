//! `ExportManager::Action` flags (values preserved from ExportManager.h).

use std::ops::{BitAnd, BitOr, BitOrAssign};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExportAction(u8);

impl ExportAction {
    pub const NONE: Self = Self(0);
    pub const SAVE: Self = Self(0b00001);
    pub const SAVE_AS: Self = Self(0b00010);
    pub const COPY_IMAGE: Self = Self(0b00100);
    pub const COPY_PATH: Self = Self(0b01000);
    pub const USER_ACTION: Self = Self(0b10000);
    pub const ANY_SAVE: Self = Self(Self::SAVE.0 | Self::SAVE_AS.0);
    pub const ANY_ACTION: Self = Self(Self::ANY_SAVE.0 | Self::COPY_IMAGE.0 | Self::COPY_PATH.0);

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Reconstrói as flags a partir de um valor inteiro (QML/C++ int).
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }
}

impl BitOr for ExportAction {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        self.with(rhs)
    }
}

impl BitOrAssign for ExportAction {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for ExportAction {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_match_spectacle_export_manager() {
        assert_eq!(ExportAction::ANY_SAVE.bits(), 0b00011);
        assert_eq!(ExportAction::ANY_ACTION.bits(), 0b01111);
        let actions = ExportAction::SAVE | ExportAction::COPY_IMAGE | ExportAction::USER_ACTION;
        assert!(actions.contains(ExportAction::SAVE));
        assert!(actions.intersects(ExportAction::ANY_SAVE));
        assert!(!actions.contains(ExportAction::COPY_PATH));
        assert!(actions.contains(ExportAction::USER_ACTION));
        let no_save = actions.without(ExportAction::ANY_SAVE);
        assert!(!no_save.intersects(ExportAction::ANY_SAVE));
        assert!(no_save.contains(ExportAction::COPY_IMAGE));
        assert!(no_save.contains(ExportAction::USER_ACTION));
        assert_eq!(
            ExportAction::from_bits(0b10101),
            ExportAction::SAVE | ExportAction::COPY_IMAGE | ExportAction::USER_ACTION
        );
    }
}
