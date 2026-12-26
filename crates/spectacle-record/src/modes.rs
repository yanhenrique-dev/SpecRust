//! Port of `VideoPlatform::RecordingMode` flags and
//! `RecordingModeModel::setRecordingModes/recordingModeLabel`.

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use spectacle_domain::RecordingMode;

/// Bit flags matching `VideoPlatform::RecordingModes` (Q_FLAG values).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RecordingModes(u8);

impl BitOr for RecordingModes {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

impl BitOrAssign for RecordingModes {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = self.union(rhs);
    }
}

impl BitAnd for RecordingModes {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for RecordingModes {
    fn bitand_assign(&mut self, rhs: Self) {
        *self = *self & rhs;
    }
}

impl RecordingModes {
    pub const NONE: Self = Self(0b000);
    pub const SCREEN: Self = Self(0b001);
    pub const WINDOW: Self = Self(0b010);
    pub const REGION: Self = Self(0b100);
    pub const ALL: Self = Self(0b111);

    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & Self::ALL.0)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Single recording mode for one of the `RecordingMode` bits.
pub const fn recording_mode_for_bit(bit: u8) -> Option<RecordingMode> {
    match bit {
        0b001 => Some(RecordingMode::Screen),
        0b010 => Some(RecordingMode::Window),
        0b100 => Some(RecordingMode::Region),
        _ => None,
    }
}

/// `RecordingModeModel::recordingModeLabel`.
pub const fn recording_mode_label(mode: RecordingMode) -> &'static str {
    match mode {
        RecordingMode::Region => "Rectangular Region",
        RecordingMode::Window => "Window",
        RecordingMode::Screen => "Full Screen",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingModeItem {
    pub mode: i32,
    pub label: &'static str,
}

/// `RecordingModeModel::setRecordingModes`: Region, Screen, Window order.
pub fn build_recording_items(modes: i32) -> Vec<RecordingModeItem> {
    let flags = RecordingModes::from_bits((modes as u32 & 0xFF) as u8);
    let mut items = Vec::new();
    if flags.contains(RecordingModes::REGION) {
        items.push(RecordingModeItem {
            mode: RecordingMode::Region as i32,
            label: recording_mode_label(RecordingMode::Region),
        });
    }
    if flags.contains(RecordingModes::SCREEN) {
        items.push(RecordingModeItem {
            mode: RecordingMode::Screen as i32,
            label: recording_mode_label(RecordingMode::Screen),
        });
    }
    if flags.contains(RecordingModes::WINDOW) {
        items.push(RecordingModeItem {
            mode: RecordingMode::Window as i32,
            label: recording_mode_label(RecordingMode::Window),
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_values_match_qt_flags() {
        assert_eq!(RecordingModes::NONE.bits(), 0);
        assert_eq!(RecordingModes::SCREEN.bits(), 1);
        assert_eq!(RecordingModes::WINDOW.bits(), 2);
        assert_eq!(RecordingModes::REGION.bits(), 4);
        assert_eq!(RecordingModes::ALL.bits(), 7);
    }

    #[test]
    fn flag_operations_ignore_unknown_bits() {
        let flags = RecordingModes::from_bits(0b1111_1001);
        assert_eq!(flags.bits(), 0b001);
        assert!(flags.contains(RecordingModes::SCREEN));
        assert!(!flags.contains(RecordingModes::WINDOW));
        assert!(flags.intersects(RecordingModes::SCREEN | RecordingModes::REGION));
        assert!(!flags.intersects(RecordingModes::WINDOW | RecordingModes::REGION));
        assert_eq!(
            RecordingModes::SCREEN.union(RecordingModes::WINDOW).bits(),
            3
        );
        assert!(RecordingModes::NONE.is_empty());
    }

    #[test]
    fn mode_bits_map_to_single_modes() {
        assert_eq!(recording_mode_for_bit(1), Some(RecordingMode::Screen));
        assert_eq!(recording_mode_for_bit(2), Some(RecordingMode::Window));
        assert_eq!(recording_mode_for_bit(4), Some(RecordingMode::Region));
        assert_eq!(recording_mode_for_bit(0), None);
        assert_eq!(recording_mode_for_bit(3), None);
        assert_eq!(recording_mode_for_bit(8), None);
    }

    #[test]
    fn labels_match_recording_mode_model_cpp() {
        assert_eq!(
            recording_mode_label(RecordingMode::Region),
            "Rectangular Region"
        );
        assert_eq!(recording_mode_label(RecordingMode::Screen), "Full Screen");
        assert_eq!(recording_mode_label(RecordingMode::Window), "Window");
    }

    #[test]
    fn rows_are_region_screen_window() {
        let items = build_recording_items(7);
        let modes: Vec<i32> = items.iter().map(|i| i.mode).collect();
        assert_eq!(modes, vec![4, 1, 2]);
        assert_eq!(items[0].label, "Rectangular Region");
        assert_eq!(items[1].label, "Full Screen");
        assert_eq!(items[2].label, "Window");
    }

    #[test]
    fn filters_by_bitmask() {
        assert_eq!(build_recording_items(0).len(), 0);
        assert_eq!(build_recording_items(1 | 2).len(), 2);
        assert_eq!(build_recording_items(4).len(), 1);
        assert_eq!(build_recording_items(0x10 | 2).len(), 1);
    }
}
